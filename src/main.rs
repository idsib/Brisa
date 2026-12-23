use gpui::{prelude::*, *};
mod engine;
mod formats;
mod preferences;
mod releases;
mod settings;
mod updater;
use formats::Catalog;
use preferences::OptionKey;
use settings::{AUDIO, LABELS, Settings};
use updater::Mode;
#[cfg(feature = "qa")]
mod qa;
use engine::{Event, Request};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{path::PathBuf, process::Command};
const WIDTH: f32 = 902.;
const HEIGHT: f32 = 576.;

fn bin_dir() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("../Resources/bin")
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Primary,
    Clear,
    Folder,
    Audio,
    Video,
    Quality(usize),
    Settings,
    Back,
    Section(usize),
    Change(OptionKey, usize),
    Update(Mode),
    Tools(bool),
    App(bool),
    Setup,
    Startup,
    History,
    Erase,
    Release,
}

struct Brisa {
    focus: FocusHandle,
    input: String,
    selected: bool,
    prefs: Settings,
    catalog: Catalog,
    section: Option<usize>,
    last_section: usize,
    update: String,
    checking: bool,
    ready: bool,
    storage_error: bool,
    damaged: bool,
    history: bool,
    audio_format: usize,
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
    fn resize(&self, w: &mut Window) {
        w.resize(size(px(WIDTH), px(HEIGHT)));
    }
    fn persist(&mut self) {
        self.storage_error = self.damaged || self.prefs.save(&Settings::file()).is_err();
    }
    fn defaults(&mut self) {
        self.audio_format = self.prefs.audio;
        self.quality = if self
            .catalog
            .video(&self.prefs, self.prefs.resolution)
            .is_some()
        {
            self.prefs.resolution
        } else {
            0
        };
    }
    fn check(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.update = match action {
            Action::Update(Mode::Check) | Action::Tools(false) | Action::App(false) => {
                "Consultando GitHub…"
            }
            _ => "Buscando y verificando componentes… Mantén Brisa abierta.",
        }
        .into();
        let p = self.prefs.clone();
        let task = cx.background_executor().spawn(async move {
            let mut results = Vec::new();
            let startup = action == Action::Startup;
            if let Action::Update(mode) = action {
                results.push(updater::run(&bin_dir(), mode));
            } else if action == Action::Setup || (startup && p.auto_check) {
                results.push(updater::run(
                    &bin_dir(),
                    if action == Action::Setup || p.auto_install {
                        Mode::Install
                    } else {
                        Mode::Check
                    },
                ));
            }
            if matches!(action, Action::Tools(_) | Action::Setup) || (startup && p.auto_tools) {
                results.push(releases::tools(action != Action::Tools(false)));
            }
            if matches!(action, Action::App(_)) || (startup && p.auto_app) {
                let exe = std::env::current_exe().unwrap();
                if let Some(app) = exe.ancestors().nth(3) {
                    results.push(releases::application(app, action == Action::App(true)));
                }
            }
            results
                .into_iter()
                .map(|r| r.unwrap_or_else(str::to_owned))
                .collect::<Vec<_>>()
                .join(" · ")
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.update = result;
                s.ready = releases::ready();
                s.checking = false;
                cx.notify();
            });
        })
        .detach();
    }
    fn clear(&mut self, w: &mut Window) {
        self.title.clear();
        self.info.clear();
        self.message.clear();
        self.saved = None;
        self.quality = 0;
        self.catalog = Catalog::default();
        self.audio = false;
        self.selected = false;
        self.resize(w);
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
        if !self.ready {
            self.message = "Instala los componentes para continuar.".into();
            return;
        }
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
        let selection = if preview {
            None
        } else if self.audio {
            self.catalog.audio(&self.prefs)
        } else {
            self.catalog.video(&self.prefs, self.quality)
        };
        if !preview && selection.is_none() {
            self.message = "Sin pista compatible. Cambia el formato en Ajustes.".into();
            return;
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
            prefs: Settings {
                audio: self.audio_format,
                ..self.prefs.clone()
            },
            preview,
            audio: self.audio,
            selection,
            cancel,
        };
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let bin = bin_dir();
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
                            Event::Preview(title, info, catalog) => {
                                s.title = title;
                                s.info = info;
                                s.audio |= !catalog.has_video();
                                s.catalog = catalog;
                                s.defaults();
                                s.message.clear();
                                s.resize(w);
                            }
                            Event::Progress(msg) | Event::Error(msg) => s.message = msg,
                            Event::Saved(p) => {
                                s.message = format!(
                                    "Guardado: {}",
                                    p.file_name().unwrap().to_string_lossy()
                                );
                                if s.prefs.reveal {
                                    let _ = Command::new("/usr/bin/open").arg("-R").arg(&p).spawn();
                                }
                                if s.prefs.remember {
                                    s.prefs.record(&s.title);
                                    s.persist();
                                }
                                s.saved = Some(p);
                                s.resize(w);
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
            Action::Settings | Action::Section(_) => {
                if let Action::Section(i) = a {
                    self.last_section = i
                }
                self.history = false;
                self.section = Some(self.last_section);
                self.resize(w)
            }
            Action::Back => {
                self.section = None;
                self.resize(w)
            }
            Action::Change(key, index) => {
                self.change(key, index);
                self.persist();
            }
            Action::Update(_)
            | Action::App(_)
            | Action::Tools(_)
            | Action::Setup
            | Action::Startup => self.check(a, cx),
            Action::Release => {
                let _ = Command::new("/usr/bin/open")
                    .arg("https://github.com/idsib/Brisa/releases/latest")
                    .spawn();
            }
            Action::History => self.history = !self.history,
            Action::Erase => {
                self.prefs.history.clear();
                self.history = false;
                self.persist()
            }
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
                            s.prefs.folder = p;
                            s.persist();
                            cx.notify()
                        });
                    }
                })
                .detach();
            }
            Action::Audio | Action::Video => {
                self.audio = a == Action::Audio;
                self.message.clear()
            }
            Action::Quality(n) => {
                if self.audio {
                    self.audio_format = n
                } else {
                    self.quality = n
                }
                self.message.clear()
            }
        }
        cx.notify();
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if self.section.is_some() {
            match (k.modifiers.platform, k.key.as_str()) {
                (true, "q") => cx.quit(),
                (true, "w") | (_, "escape") => self.act(Action::Back, w, cx),
                (_, "up" | "down") => self.act(
                    Action::Section((self.last_section + if k.key == "up" { 7 } else { 1 }) % 8),
                    w,
                    cx,
                ),
                _ => {}
            }
            return;
        }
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
            (true, ",") => self.act(Action::Settings, w, cx),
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
        let dark = self.prefs.theme == 2
            || self.prefs.theme == 0
                && matches!(
                    w.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                );
        let (bg, ink, muted, panel, edge, accent) = if dark {
            (0x16171b, 0xf3f4f8, 0xabb0c0, 0x25272e, 0x383b45, 0x425ad4)
        } else {
            (0xf7f8fa, 0x191b23, 0x656977, 0xffffff, 0xe2e4eb, 0x394eca)
        };
        let (muted, edge) = if self.prefs.contrast {
            (ink, ink)
        } else {
            (muted, edge)
        };
        let base = div()
            .size_full()
            .flex()
            .bg(rgb(bg))
            .text_color(rgb(ink))
            .font_family(".AppleSystemUIFont")
            .text_size(px(if self.prefs.large { 16. } else { 14. }))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.sidebar([muted, panel, edge, accent], cx));
        if let Some(section) = self.section {
            return base.child(self.preferences(section, [ink, muted, panel, edge, accent], cx));
        }
        let row = || div().flex().items_center().gap_2();
        let button = |a: Action, label: String, active: bool| {
            row()
                .id(SharedString::from(format!("{a:?}")))
                .justify_center()
                .h(px(36.))
                .px_2()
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
                    } else if self.prefs.mask {
                        "Enlace oculto".into()
                    } else {
                        self.input.clone()
                    }),
            )
            .when(!self.input.is_empty() && self.job.is_none(), |d| {
                d.child(button(Action::Clear, "×".into(), false))
            });
        let mut body = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .p(px(30.))
            .gap_3()
            .child(
                div()
                    .text_size(px(26.))
                    .font_weight(FontWeight::BOLD)
                    .child("Nueva descarga"),
            )
            .child(
                div()
                    .text_color(rgb(muted))
                    .mb_2()
                    .child("Pega un enlace para elegir la calidad de vídeo o extraer el audio."),
            )
            .child(
                row().child(field).child(
                    button(Action::Primary, label.into(), true)
                        .h(px(42.))
                        .px_4(),
                ),
            );
        if !preview {
            let (heading, detail) = if !self.ready {
                ("Prepara Brisa para descargar","Instala yt-dlp, FFmpeg, FFprobe y Deno desde sus proveedores. Brisa verificará cada descarga antes de usarla.".to_owned())
            } else if self.saved.is_some() {
                ("Descarga completada", self.title.clone())
            } else {
                (
                    "Vídeo y audio, a tu manera",
                    "YouTube, Instagram, TikTok, X, Facebook y SoundCloud".into(),
                )
            };
            body = body
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .px_5()
                        .child(img(bin_dir().with_file_name("logo.png")).size(px(88.)))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(19.))
                                .child(heading),
                        )
                        .child(div().text_center().text_color(rgb(muted)).child(detail))
                        .when(!self.ready, |d| {
                            d.child(
                                button(
                                    Action::Setup,
                                    if self.checking {
                                        "Verificando…"
                                    } else {
                                        "Instalar componentes"
                                    }
                                    .into(),
                                    true,
                                )
                                .mt_2()
                                .px_4(),
                            )
                        })
                        .when(!self.ready && !self.update.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(muted))
                                    .child(self.update.clone()),
                            )
                        }),
                )
                .child(
                    row()
                        .border_t_1()
                        .border_color(rgb(edge))
                        .pt_3()
                        .child(div().text_color(rgb(muted)).child("Destino"))
                        .child(
                            div().flex_1().min_w_0().truncate().child(
                                self.prefs
                                    .folder
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string(),
                            ),
                        )
                        .child(button(Action::Folder, "Cambiar…".into(), false)),
                );
        }
        if preview {
            let mut modes = row();
            if self.catalog.has_video() && engine::validate(&self.input) != Ok(true) {
                modes = modes.child(button(Action::Video, "Vídeo".into(), !self.audio))
            }
            if self.catalog.audio(&self.prefs).is_some() {
                modes = modes.child(button(Action::Audio, "Audio".into(), self.audio))
            }
            let mut choices = row();
            let detail = if self.audio {
                for (n, label) in AUDIO.iter().enumerate() {
                    choices = choices.child(button(
                        Action::Quality(n),
                        label.to_string(),
                        self.audio_format == n,
                    ))
                }
                if self.audio_format == 0 {
                    "Sin conversión".into()
                } else {
                    format!("{} kb/s", settings::RATES[self.prefs.bitrate])
                }
            } else {
                for n in self.catalog.choices(&self.prefs) {
                    choices = choices.child(button(
                        Action::Quality(n),
                        LABELS[n].to_string(),
                        self.quality == n,
                    ))
                }
                self.catalog
                    .video(&self.prefs, self.quality)
                    .map(|s| s.detail())
                    .unwrap_or_else(|| "Sin pistas MP4 · Cambia a Auto en Ajustes".into())
            };
            modes = modes
                .child(div().flex_1())
                .child(div().text_color(rgb(muted)).child(detail));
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
                .child(choices)
                .child(
                    row()
                        .child(div().text_color(rgb(muted)).child("Destino"))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(self.prefs.folder.display().to_string()),
                        )
                        .child(button(Action::Folder, "Cambiar…".into(), false)),
                );
        }
        base.child(
            body.when(!self.message.is_empty() || self.storage_error, |body| {
                body.child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(muted))
                        .truncate()
                        .child(if self.storage_error && self.message.is_empty() {
                            "No se guardaron los ajustes.".into()
                        } else {
                            self.message.clone()
                        }),
                )
            }),
        )
    }
}
fn main() {
    let started = std::time::Instant::now();
    Application::new().run(move |cx| {
        cx.on_window_closed(|cx| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Brisa".into()),
                    ..Default::default()
                }),
                is_resizable: false,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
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
                    w.observe_window_appearance(|w, _| w.refresh()).detach();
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
                    let stored = Settings::load(&Settings::file());
                    let damaged = stored.is_err();
                    let mut brisa = Brisa {
                        focus,
                        input: String::new(),
                        selected: false,
                        prefs: stored.unwrap_or_default(),
                        catalog: Catalog::default(),
                        section: None,
                        last_section: 0,
                        checking: false,
                        ready: releases::ready(),
                        update: String::new(),
                        storage_error: damaged,
                        damaged,
                        history: false,
                        audio_format: 0,
                        audio: false,
                        quality: 0,
                        title: String::new(),
                        info: String::new(),
                        message: String::new(),
                        saved: None,
                        job: None,
                        closing: false,
                    };
                    if brisa.prefs.auto_check || brisa.prefs.auto_tools || brisa.prefs.auto_app {
                        brisa.check(Action::Startup, cx)
                    }
                    brisa
                })
            },
        )
        .unwrap();
    });
}
