use gpui::{prelude::*, *};
mod engine;
#[cfg(feature = "qa")]
mod qa;
use engine::{Event, Request};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{path::PathBuf, process::Command};
const WIDTH: f32 = 580.;

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Primary,
    Clear,
    Folder,
    Audio,
    Video,
    Quality(usize),
}

struct Brisa {
    focus: FocusHandle,
    input: String,
    selected: bool,
    folder: PathBuf,
    audio: bool,
    quality: usize,
    title: String,
    info: String,
    message: String,
    saved: Option<PathBuf>,
    job: Option<Arc<AtomicBool>>,
    closing: bool,
}

impl Brisa {
    fn clear(&mut self, w: &mut Window) {
        self.title.clear();
        self.info.clear();
        self.message.clear();
        self.saved = None;
        self.quality = 0;
        self.audio = false;
        self.selected = false;
        w.resize(size(px(WIDTH), px(120.)));
    }
    fn paste(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.clear(w);
        self.input = cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .unwrap_or_default()
            .trim()
            .into();
        if self.input.is_empty() {
            self.message = "Copia primero un enlace público.".into()
        } else {
            self.start(w, cx)
        }
    }
    fn start(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let preview = self.title.is_empty();
        match engine::validate(&self.input) {
            Ok(sound) => {
                if sound {
                    self.audio = true
                }
            }
            Err(e) => {
                self.message = e.into();
                return;
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(cancel.clone());
        self.message = if preview {
            "Leyendo el enlace…"
        } else {
            "Preparando la descarga…"
        }
        .into();
        let req = Request {
            url: self.input.clone(),
            folder: self.folder.clone(),
            preview,
            audio: self.audio,
            quality: self.quality,
            cancel,
        };
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let bin = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .join("../Resources/bin");
            let event = req.run(&bin, tx.clone()).unwrap_or_else(Event::Error);
            let _ = tx.send_blocking(event);
        });
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(e) = rx.recv().await {
                if this
                    .update_in(cx, |s, w, cx| {
                        if !matches!(e, Event::Progress(_)) {
                            s.job = None;
                        }
                        if s.closing && s.job.is_none() {
                            cx.quit();
                            return;
                        }
                        match e {
                            Event::Preview(title, info) => {
                                s.title = title;
                                s.info = info;
                                s.message.clear();
                                w.resize(size(px(WIDTH), px(295.)));
                            }
                            Event::Progress(msg) | Event::Error(msg) => s.message = msg,
                            Event::Saved(p) => {
                                s.message = format!(
                                    "Guardado: {}",
                                    p.file_name().unwrap().to_string_lossy()
                                );
                                s.saved = Some(p);
                                w.resize(size(px(WIDTH), px(120.)));
                            }
                        }
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn cancel(&self) {
        if let Some(job) = &self.job {
            job.store(true, Ordering::Release);
        }
    }
    fn act(&mut self, a: Action, w: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            if a == Action::Primary {
                self.cancel()
            }
            return;
        }
        match a {
            Action::Clear => {
                self.clear(w);
                self.input.clear()
            }
            Action::Primary => {
                if let Some(p) = &self.saved {
                    let _ = Command::new("/usr/bin/open").arg("-R").arg(p).spawn();
                } else if self.input.is_empty() {
                    self.paste(w, cx)
                } else {
                    self.start(w, cx)
                }
            }
            Action::Folder => {
                let selection = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: Some("Guardar aquí".into()),
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = selection.await
                        && let Some(p) = paths.into_iter().next()
                    {
                        let _ = this.update(cx, |s, cx| {
                            s.folder = p;
                            cx.notify()
                        });
                    }
                })
                .detach();
            }
            Action::Audio | Action::Video => {
                self.audio = a == Action::Audio;
                self.quality = 0
            }
            Action::Quality(n) => self.quality = n,
        }
        cx.notify();
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.modifiers.platform && matches!(k.key.as_str(), "q" | "w") {
            if self.job.is_some() {
                self.closing = true;
                self.cancel()
            } else {
                cx.quit()
            }
            return;
        }
        if self.job.is_some() {
            if k.key == "escape" {
                self.cancel()
            }
            return;
        }
        match (k.modifiers.platform, k.key.as_str()) {
            (true, "v") => self.paste(w, cx),
            (true, "a") => self.selected = true,
            (true, "c") => cx.write_to_clipboard(ClipboardItem::new_string(self.input.clone())),
            (false, "enter") => self.act(Action::Primary, w, cx),
            (_, "escape") => self.act(Action::Clear, w, cx),
            (cmd, "backspace") => {
                if cmd || self.selected {
                    self.input.clear()
                } else {
                    self.input.pop();
                }
                self.clear(w)
            }
            (false, _) => {
                if let Some(c) = &k.key_char
                    && !c.contains(char::is_control)
                {
                    if self.selected {
                        self.input.clear()
                    }
                    self.clear(w);
                    self.input.push_str(c)
                }
            }
            _ => {}
        }
        cx.notify()
    }
}
impl Render for Brisa {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            w.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let (bg, ink, muted, panel, edge, accent) = if dark {
            (0x16171b, 0xf3f4f8, 0xabb0c0, 0x25272e, 0x383b45, 0x425ad4)
        } else {
            (0xf7f8fa, 0x191b23, 0x656977, 0xffffff, 0xe2e4eb, 0x394eca)
        };
        let row = || div().flex().items_center().gap_2();
        let button = |a: Action, label: String, active: bool| {
            row()
                .id(SharedString::from(label.clone()))
                .justify_center()
                .h(px(36.))
                .px_3()
                .rounded_lg()
                .bg(rgb(if active { accent } else { panel }))
                .text_color(rgb(if active { 0xffffff } else { ink }))
                .font_weight(FontWeight::MEDIUM)
                .when(self.job.is_none() || a == Action::Primary, |d| {
                    d.cursor_pointer().hover(|d| d.opacity(0.8))
                })
                .when(self.job.is_some() && a != Action::Primary, |d| {
                    d.opacity(0.65)
                })
                .on_click(cx.listener(move |s, _, w, cx| s.act(a, w, cx)))
                .child(div().truncate().child(label))
        };
        let label = if self.job.is_some() {
            "Cancelar"
        } else if self.saved.is_some() {
            "Ver en Finder"
        } else if self.input.is_empty() {
            "Pegar  ⌘V"
        } else if !self.message.is_empty() {
            "Reintentar"
        } else if self.title.is_empty() {
            "Continuar  ↵"
        } else {
            "Descargar  ↓"
        };
        let preview = !self.title.is_empty() && self.saved.is_none();
        let field = row()
            .flex_1()
            .min_w_0()
            .h(px(42.))
            .bg(rgb(panel))
            .border_1()
            .border_color(rgb(if self.selected { accent } else { edge }))
            .rounded_lg()
            .px_3()
            .child(div().text_color(rgb(muted)).child("↗"))
            .child(
                div()
                    .truncate()
                    .flex_1()
                    .text_color(rgb(if self.input.is_empty() { muted } else { ink }))
                    .child(if self.input.is_empty() {
                        "Pega un enlace público".into()
                    } else {
                        self.input.clone()
                    }),
            )
            .when(!self.input.is_empty() && self.job.is_none(), |d| {
                d.child(button(Action::Clear, "×".into(), false))
            });
        let mut body = div()
            .size_full()
            .bg(rgb(bg))
            .text_color(rgb(ink))
            .font_family(".AppleSystemUIFont")
            .text_size(px(14.))
            .flex()
            .flex_col()
            .when(!preview && self.message.is_empty(), |d| d.justify_center())
            .p(px(22.))
            .gap_3()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(
                row()
                    .child(field)
                    .child(button(Action::Primary, label.into(), true)),
            );
        if preview {
            let mut modes = row();
            if engine::validate(&self.input) != Ok(true) {
                modes = modes.child(button(Action::Video, "Vídeo".into(), !self.audio))
            }
            modes = modes
                .child(button(Action::Audio, "Audio".into(), self.audio))
                .child(div().flex_1());
            let choices: &[&str] = if self.audio {
                &["Original", "MP3"]
            } else {
                &["Máxima", "1080p", "720p"]
            };
            for (n, l) in choices.iter().enumerate() {
                modes = modes.child(button(Action::Quality(n), l.to_string(), self.quality == n))
            }
            body = body
                .child(
                    div()
                        .border_t_1()
                        .border_color(rgb(edge))
                        .pt_3()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.title.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_color(rgb(muted))
                                .child(self.info.clone()),
                        ),
                )
                .child(modes)
                .child(
                    row()
                        .child(div().text_color(rgb(muted)).child("Destino"))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(self.folder.display().to_string()),
                        )
                        .child(button(Action::Folder, "Cambiar…".into(), false)),
                );
        }
        body.when(!self.message.is_empty(), |body| {
            body.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(muted))
                    .truncate()
                    .child(self.message.clone()),
            )
        })
    }
}
fn main() {
    let started = std::time::Instant::now();
    Application::new().run(move |cx| {
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Brisa".into()),
                    ..Default::default()
                }),
                is_resizable: false,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(WIDTH), px(120.)),
                    cx,
                ))),
                ..Default::default()
            },
            move |w, cx| {
                cx.new(|cx| {
                    w.on_next_frame(move |_, _| {
                        eprintln!(
                            "Brisa: primer ciclo de presentación {:?}",
                            started.elapsed()
                        )
                    });
                    #[cfg(feature = "qa")]
                    qa::check(w, cx);
                    let focus = cx.focus_handle();
                    focus.focus(w);
                    cx.on_app_quit(|s: &mut Brisa, _| {
                        s.cancel();
                        async {}
                    })
                    .detach();
                    let view = cx.weak_entity();
                    w.on_window_should_close(cx, move |_, cx| {
                        view.update(cx, |s, _| {
                            if s.job.is_some() {
                                s.closing = true;
                                s.cancel();
                                false
                            } else {
                                true
                            }
                        })
                        .unwrap_or(true)
                    });
                    Brisa {
                        focus,
                        input: String::new(),
                        selected: false,
                        folder: PathBuf::from(std::env::var_os("HOME").unwrap()).join("Downloads"),
                        audio: false,
                        quality: 0,
                        title: String::new(),
                        info: String::new(),
                        message: String::new(),
                        saved: None,
                        job: None,
                        closing: false,
                    }
                })
            },
        )
        .unwrap();
    });
}
