use super::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub struct Control {
    pub action: Action,
    pub label: String,
    pub selected: bool,
    pub bounds: Bounds<Pixels>,
}

#[derive(Default)]
pub struct Navigation {
    pub accessibility: accessibility::Bridge,
    pub focused: Option<Action>,
    pub controls: Rc<RefCell<Vec<Control>>>,
    pub sidebar: ScrollHandle,
    pub settings: ScrollHandle,
}

impl Navigation {
    pub fn current(&self) -> Option<Action> {
        self.focused
            .filter(|a| self.controls.borrow().iter().any(|c| c.action == *a))
    }

    pub fn advance(&mut self, reverse: bool, settings: bool, main: &ScrollHandle) {
        let controls = self.controls.borrow();
        let len = controls.len();
        if len == 0 {
            return;
        }
        let start = self.focused.unwrap_or(if settings {
            Action::Done
        } else {
            Action::Input
        });
        let index = controls.iter().position(|c| c.action == start);
        let next = match (index, reverse) {
            (Some(i), true) => (i + len - 1) % len,
            (Some(i), false) => (i + 1) % len,
            (None, true) => len - 1,
            (None, false) => 0,
        };
        let action = controls[next].action;
        drop(controls);
        self.focus(action, settings, main);
    }

    pub fn focus(&mut self, action: Action, settings: bool, main: &ScrollHandle) {
        self.focused = Some(action);
        let controls = self.controls.borrow();
        let Some(control) = controls.iter().find(|c| c.action == action) else {
            return;
        };
        let scroll = match control.action {
            Action::Back | Action::Section(_) => &self.sidebar,
            Action::Done => return,
            _ if settings => &self.settings,
            Action::Folder | Action::Queue => return,
            _ => main,
        };
        let viewport = scroll.bounds();
        let mut offset = scroll.offset();
        if control.bounds.top() < viewport.top() {
            offset.y += viewport.top() - control.bounds.top();
        } else if control.bounds.bottom() > viewport.bottom() {
            offset.y -= control.bounds.bottom() - viewport.bottom();
        }
        scroll.set_offset(offset);
    }

    pub fn control(
        &self,
        action: Action,
        label: String,
        selected: bool,
    ) -> impl IntoElement + use<> {
        let controls = self.controls.clone();
        let focused = self.focused == Some(action);
        canvas(
            move |bounds, _, _| {
                controls.borrow_mut().push(Control {
                    action,
                    label,
                    selected,
                    bounds,
                });
            },
            move |bounds, _, window, _| {
                if focused {
                    for (inset, color) in [(0., 0x091730), (2., 0xffffff)] {
                        window.paint_quad(
                            outline(bounds.inset(px(inset)), rgb(color), BorderStyle::Solid)
                                .border_widths(px(2.))
                                .corner_radii(px(7. - inset)),
                        );
                    }
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

impl Brisa {
    pub fn click(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.nav.focused = (action == Action::Input).then_some(action);
        self.act(action, w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Bounds, Control, Navigation, ScrollHandle};

    #[test]
    fn tab_wraps_and_skips_controls_that_disappear() {
        let mut nav = Navigation::default();
        let scroll = ScrollHandle::new();
        for action in [Action::Back, Action::Input, Action::Primary, Action::Folder] {
            nav.controls.borrow_mut().push(Control {
                action,
                label: String::new(),
                selected: false,
                bounds: Bounds::default(),
            });
        }
        for expected in [Action::Primary, Action::Folder, Action::Back] {
            nav.advance(false, false, &scroll);
            assert_eq!(nav.current(), Some(expected));
        }
        nav.advance(true, false, &scroll);
        assert_eq!(nav.current(), Some(Action::Folder));
        nav.controls.borrow_mut().pop();
        assert_eq!(nav.current(), None);
        nav.advance(true, false, &scroll);
        assert_eq!(nav.current(), Some(Action::Primary));
        nav.controls.borrow_mut().clear();
        nav.advance(false, false, &scroll);
        assert_eq!(nav.current(), None);
    }
}
