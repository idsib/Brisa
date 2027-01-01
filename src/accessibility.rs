use super::{Action, Brisa, navigation::Control, tr};
use accesskit::{
    Action as Request, ActionData, ActionRequest, Live, Node, NodeId, Rect, Role, TreeId, TreeInfo,
    TreeUpdate,
};
#[cfg(target_os = "macos")]
use accesskit_macos::SubclassingAdapter as Adapter;
#[cfg(target_os = "linux")]
use accesskit_unix::Adapter;
#[cfg(windows)]
use accesskit_windows::SubclassingAdapter as Adapter;
use gpui::{Bounds, Context, Pixels, Window};
#[cfg(not(target_os = "linux"))]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const ROOT: NodeId = NodeId(0);
const STATUS: NodeId = NodeId(1);

enum Event {
    Activate,
    Action(ActionRequest),
    #[cfg(target_os = "linux")]
    Deactivate,
}

#[derive(Clone)]
struct Handler(async_channel::Sender<Event>);

impl accesskit::ActivationHandler for Handler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let _ = self.0.try_send(Event::Activate);
        None
    }
}

impl accesskit::ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        let _ = self.0.try_send(Event::Action(request));
    }
}

#[cfg(target_os = "linux")]
impl accesskit::DeactivationHandler for Handler {
    fn deactivate_accessibility(&mut self) {
        let _ = self.0.try_send(Event::Deactivate);
    }
}

#[derive(Default)]
pub struct Bridge {
    adapter: Option<Adapter>,
    active: bool,
    ids: Vec<(NodeId, Action)>,
    next: u64,
}

impl Bridge {
    pub fn new(w: &mut Window, cx: &mut Context<Brisa>) -> Self {
        let (sender, receiver) = async_channel::unbounded();
        let handler = Handler(sender);
        #[cfg(target_os = "linux")]
        let adapter = Adapter::new(handler.clone(), handler.clone(), handler);
        #[cfg(not(target_os = "linux"))]
        let adapter = {
            let adapter = match HasWindowHandle::window_handle(w).map(|handle| handle.as_raw()) {
                #[cfg(target_os = "macos")]
                Ok(RawWindowHandle::AppKit(handle)) => unsafe {
                    Adapter::new(handle.ns_view.as_ptr(), handler.clone(), handler)
                },
                #[cfg(windows)]
                Ok(RawWindowHandle::Win32(handle)) => Adapter::new(
                    accesskit_windows::HWND(handle.hwnd.get() as *mut _),
                    handler.clone(),
                    handler,
                ),
                _ => {
                    w.activate_window();
                    return Self::default();
                }
            };
            w.activate_window();
            adapter
        };
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(event) = receiver.recv().await {
                if this
                    .update_in(cx, |app, w, cx| match event {
                        Event::Activate => {
                            app.nav.accessibility.active = true;
                            #[cfg(not(windows))]
                            app.nav.accessibility.focus(w);
                            app.publish_tree(w);
                        }
                        Event::Action(request) => app.assist(request, w, cx),
                        #[cfg(target_os = "linux")]
                        Event::Deactivate => app.nav.accessibility.active = false,
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        #[cfg(not(windows))]
        cx.observe_window_activation(w, |app, w, _| app.nav.accessibility.focus(w))
            .detach();
        Self {
            adapter: Some(adapter),
            ..Self::default()
        }
    }

    #[cfg(not(windows))]
    fn focus(&mut self, w: &Window) {
        if let Some(adapter) = &mut self.adapter {
            #[cfg(target_os = "macos")]
            if let Some(events) = adapter.update_view_focus_state(w.is_window_active()) {
                events.raise();
            }
            #[cfg(target_os = "linux")]
            adapter.update_window_focus_state(w.is_window_active());
        }
    }
}

fn rect(bounds: Bounds<Pixels>, scale: f32) -> Rect {
    let coord = |p: Pixels| f64::from(f32::from(p) * scale);
    Rect::new(
        coord(bounds.left()),
        coord(bounds.top()),
        coord(bounds.right()),
        coord(bounds.bottom()),
    )
}

fn node(control: &Control, input: Option<&str>, scale: f32) -> Node {
    let mut node = Node::new(match control.action {
        Action::Input => Role::UrlInput,
        Action::Section(_) => Role::Tab,
        Action::Change(..) => Role::RadioButton,
        Action::DraftAudio(_) | Action::DraftApplyAll(_) => Role::CheckBox,
        _ => Role::Button,
    });
    node.set_label(control.label.as_str());
    node.set_bounds(rect(control.bounds, scale));
    node.add_action(Request::Focus);
    node.add_action(Request::Click);
    match control.action {
        Action::Input => {
            node.add_action(Request::SetValue);
            if let Some(value) = input {
                node.set_value(value);
            }
        }
        Action::Advanced | Action::Section(_) => node.set_expanded(control.selected),
        Action::Audio
        | Action::Video
        | Action::Change(..)
        | Action::Queue
        | Action::Show(_)
        | Action::Quality(_)
        | Action::DraftAudio(_)
        | Action::DraftApplyAll(_)
        | Action::Include => node.set_toggled(control.selected.into()),
        _ => {}
    }
    node
}

impl Brisa {
    pub fn accessibility_tree(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.nav.accessibility.active {
            cx.on_next_frame(w, |app, w, _| app.publish_tree(w));
        }
    }

    fn publish_tree(&mut self, w: &Window) {
        let bridge = &mut self.nav.accessibility;
        let Some(adapter) = &mut bridge.adapter else {
            return;
        };
        let scale = w.scale_factor();
        #[cfg(target_os = "linux")]
        {
            let bounds = rect(w.bounds(), scale);
            adapter.set_root_window_bounds(bounds, bounds);
        }
        let controls = self.nav.controls.borrow();
        let focused = self.nav.focused.unwrap_or(if self.section.is_some() {
            Action::Done
        } else {
            Action::Input
        });
        let mut root = Node::new(Role::Window);
        root.set_label("Brisa");
        root.set_language(if self.prefs.spanish { "es-ES" } else { "en-US" });
        root.set_bounds(rect(
            Bounds::new(Default::default(), w.viewport_size()),
            scale,
        ));
        let mut tree = TreeUpdate {
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            nodes: Vec::with_capacity(controls.len() + 2),
            focus: ROOT,
        };
        let input = (!self.prefs.mask).then_some(self.input.as_str());
        let mut ids = Vec::with_capacity(controls.len());
        for (index, control) in controls.iter().enumerate() {
            let id = match bridge.ids.get(index) {
                Some((id, action)) if *action == control.action => *id,
                _ => {
                    bridge.next += 1;
                    NodeId(bridge.next + 2)
                }
            };
            ids.push((id, control.action));
            if control.action == focused {
                tree.focus = id;
            }
            root.push_child(id);
            let mut button = node(control, input, scale);
            match control.action {
                Action::History => button.set_expanded(self.history),
                Action::Queue => button.set_expanded(self.queue_open),
                _ => {}
            }
            tree.nodes.push((id, button));
        }
        bridge.ids = ids;
        let mut status = Node::new(Role::Status);
        status.set_live(Live::Polite);
        status.set_label(
            if self.section == Some(2) || (self.section.is_none() && !self.ready) {
                tr(&self.update)
            } else if self.section.is_some() {
                String::new()
            } else if !self.message.is_empty() {
                tr(&self.message)
            } else {
                [self.title.clone(), tr(&self.info)]
                    .join(" ")
                    .trim()
                    .to_owned()
            },
        );
        root.push_child(STATUS);
        tree.nodes.push((STATUS, status));
        if self.section == Some(6) && self.history {
            for (i, title) in self.prefs.history.iter().enumerate() {
                let id = NodeId(u64::MAX - i as u64);
                let mut label = Node::new(Role::Label);
                label.set_value(title.as_str());
                root.push_child(id);
                tree.nodes.push((id, label));
            }
        }
        if self.section.is_none()
            && self.job.is_some()
            && let Some(value) = super::progress(&self.message)
        {
            let mut progress = Node::new(Role::ProgressIndicator);
            progress.set_label(self.title.as_str());
            progress.set_numeric_value(f64::from(value));
            progress.set_min_numeric_value(0.);
            progress.set_max_numeric_value(1.);
            root.push_child(NodeId(2));
            tree.nodes.push((NodeId(2), progress));
        }
        tree.nodes.push((ROOT, root));
        #[cfg(target_os = "linux")]
        adapter.update_if_active(|| tree);
        #[cfg(not(target_os = "linux"))]
        if let Some(events) = adapter.update_if_active(|| tree) {
            events.raise();
        }
    }

    fn assist(&mut self, request: ActionRequest, w: &mut Window, cx: &mut Context<Self>) {
        let Some(&(_, action)) = self
            .nav
            .accessibility
            .ids
            .iter()
            .find(|(id, _)| *id == request.target_node)
        else {
            return;
        };
        if !self
            .nav
            .controls
            .borrow()
            .iter()
            .any(|c| c.action == action)
        {
            return;
        }
        self.nav.focus(action, self.section.is_some(), &self.scroll);
        match request.action {
            Request::Click => self.act(action, w, cx),
            Request::SetValue if action == Action::Input && self.job.is_none() => {
                if let Some(ActionData::Value(value)) = request.data {
                    self.clear(w);
                    self.input = value.into();
                    self.selected = false;
                }
            }
            Request::Focus => {}
            _ => return,
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    #[test]
    fn link_field_respects_privacy_and_display_scale() {
        let field = Control {
            action: Action::Input,
            label: "Link".into(),
            bounds: Bounds::new(point(px(1.), px(2.)), size(px(30.), px(20.))),
            selected: false,
        };
        let visible = node(&field, Some("example"), 2.);
        assert_eq!(visible.value(), Some("example"));
        assert_eq!(visible.bounds(), Some(Rect::new(2., 4., 62., 44.)));
        assert_eq!(node(&field, None, 1.).value(), None);
    }
}
