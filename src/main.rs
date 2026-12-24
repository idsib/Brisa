#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use gpui::{prelude::*, *};
mod engine;
mod formats;
mod i18n;
mod preferences;
use i18n::tr;
mod queue;
use std::collections::VecDeque;
#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
mod portable;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod releases;
mod settings;
mod thumbnail;
mod twitter;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod updater;
#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
use portable::{releases, updater};
const MANAGED: bool = cfg!(all(target_os = "macos", target_arch = "x86_64"));
use formats::Catalog;
use preferences::OptionKey;
use settings::{AUDIO, LABELS, Settings};
use updater::Mode;
#[cfg(feature = "qa")]
mod qa;
use engine::{Event, Request};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
const WIDTH: f32 = 902.;
const HEIGHT: f32 = 576.;
const TITLEBAR: f32 = if cfg!(target_os = "macos") { 28. } else { 0. };
const MIN_WIDTH: f32 = 360.;
const MIN_HEIGHT: f32 = 300.;
const WIDE: f32 = 760.;
const SIDEBAR: f32 = 211.;
const SIDEBAR_COMPACT: f32 = 64.;

fn bin_dir() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("../Resources/bin")
}

fn icon(name: &str) -> Svg {
    svg().path(name.to_owned()).size(px(20.))
}
fn logo() -> Img {
    img(ImageSource::Resource(Resource::Embedded(
        "Brisa.svg".into(),
    )))
}

fn progress(message: &str) -> Option<f32> {
    let (before, _) = message.split_once('%')?;
    let value: f32 = before.split_whitespace().last()?.parse().ok()?;
    value.is_finite().then(|| value.clamp(0., 100.) / 100.)
}

struct Files;
impl AssetSource for Files {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "Brisa.svg" => {
                let logo = include_str!("../Brisa.svg").replacen("=\"1024\"", "=\"128\"", 2);
                return Ok(Some(std::borrow::Cow::Owned(logo.into_bytes())));
            }
            "accessibility.svg" => include_bytes!("../icons/accessibility.svg"),
            "appearance.svg" => include_bytes!("../icons/appearance.svg"),
            "audio.svg" => include_bytes!("../icons/audio.svg"),
            "downloads.svg" => include_bytes!("../icons/downloads.svg"),
            "link.svg" => include_bytes!("../icons/link.svg"),
            "metadata.svg" => include_bytes!("../icons/metadata.svg"),
            "new-download.svg" => include_bytes!("../icons/new-download.svg"),
            "privacy.svg" => include_bytes!("../icons/privacy.svg"),
            "updates.svg" => include_bytes!("../icons/updates.svg"),
            "video.svg" => include_bytes!("../icons/video.svg"),
            _ => return Ok(None),
        };
        Ok(Some(std::borrow::Cow::Borrowed(bytes)))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Primary,
    Clear,
    Folder,
    Audio,
    Video,
    Quality(usize),
    Show(usize),
    Include,
    Advanced,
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
    scroll: ScrollHandle,
    thumbnail: Option<Arc<RenderImage>>,
    thumbnail_task: Option<Task<()>>,
    focus: FocusHandle,
    input: String,
    selected: bool,
    queue: VecDeque<String>,
    batch: Option<(bool, usize, usize)>,
    writes: async_channel::Sender<Settings>,
    flushed: async_channel::Receiver<()>,
    prefs: Settings,
    catalog: Catalog,
    media: Arc<[engine::Media]>,
    cache: queue::Cache,
    showing: usize,
    included: Vec<bool>,
    completed: std::collections::HashMap<String, PathBuf>,
    advanced: bool,
    resolutions: Vec<usize>,
    has_audio: bool,
    video_allowed: bool,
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
    fn persist(&mut self) {
        i18n::set(self.prefs.spanish);
        self.storage_error = self.damaged || self.writes.force_send(self.prefs.clone()).is_err();
    }
    fn defaults(&mut self) {
        self.refresh_choices();
        self.audio_format = self.prefs.audio;
        self.quality = if self.resolutions.contains(&self.prefs.resolution) {
            self.prefs.resolution
        } else {
            0
        };
    }
    fn refresh_choices(&mut self) {
        self.resolutions = self.catalog.choices(&self.prefs);
        self.has_audio = self.catalog.audio(&self.prefs).is_some();
        self.video_allowed = self.catalog.has_video() && engine::validate(&self.input) != Ok(true);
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
            let summary = results
                .into_iter()
                .map(|r| r.unwrap_or_else(str::to_owned))
                .collect::<Vec<_>>()
                .join(" · ");
            (summary, releases::ready())
        });
        cx.spawn(async move |this, cx| {
            let (result, ready) = task.await;
            let _ = this.update(cx, |s, cx| {
                s.update = result;
                s.ready = ready;
                s.checking = false;
                cx.notify();
            });
        })
        .detach();
    }
    fn clear(&mut self, w: &mut Window) {
        self.queue.clear();
        self.completed.clear();
        self.batch = None;
        self.reset_item(w);
    }
    fn advance(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.queue.pop_front() {
            self.reset_item(w);
            self.input = next;
            self.start(w, cx);
        } else {
            self.batch = None;
            self.saved = Some(path);
        }
    }
    fn reset_item(&mut self, w: &mut Window) {
        self.media = Arc::default();
        self.included.clear();
        self.showing = 0;
        self.advanced = false;
        self.scroll.set_offset(Default::default());
        self.thumbnail_task = None;
        if let Some(image) = self.thumbnail.take() {
            let _ = w.drop_image(image);
        }
        self.title.clear();
        self.info.clear();
        self.message.clear();
        self.saved = None;
        self.quality = 0;
        self.catalog = Catalog::default();
        self.audio = false;
        self.selected = false;
    }
    fn show_media(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let item = &self.media[index];
        self.showing = index;
        self.thumbnail_task = None;
        if let Some(image) = self.thumbnail.take() {
            let _ = w.drop_image(image);
        }
        self.title.clone_from(&item.title);
        self.info.clone_from(&item.info);
        self.catalog.clone_from(&item.catalog);
        self.message.clear();
        if let Some(url) = item.thumbnail.clone() {
            self.thumbnail_task = Some(cx.spawn(async move |view, cx| {
                let image = cx
                    .background_executor()
                    .spawn(async move { (thumbnail::fetch(&url), url) })
                    .await;
                let (image, url) = image;
                if let Some(image) = image {
                    let _ = view.update(cx, |s, cx| {
                        if s.showing == index
                            && s.media.get(index).and_then(|m| m.thumbnail.as_ref()) == Some(&url)
                        {
                            s.thumbnail = Some(image);
                            cx.notify();
                        }
                    });
                }
            }));
        }
        self.refresh_choices();
        self.audio = !self.video_allowed || (self.audio && self.has_audio);
        if !self.resolutions.contains(&self.quality) {
            self.quality = 0;
        }
    }
    fn paste(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let clipboard = cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .unwrap_or_default();
        self.replace_input(&clipboard, w, cx)
    }
    fn replace_input(&mut self, clipboard: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.cancel();
        self.job = None;
        self.clear(w);
        self.input.clear();
        let Ok(mut links) = queue::parse(clipboard) else {
            self.message = "Pega hasta 50 enlaces válidos, uno por línea.".into();
            cx.notify();
            return;
        };
        self.input = links.pop_front().unwrap_or_default();
        self.queue = links;
        if self.input.is_empty() {
            self.message = "Copia primero un enlace público.".into()
        } else {
            self.start(w, cx)
        }
        cx.notify();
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
        if !preview {
            let Some(first) = self.included.iter().position(|&x| x) else {
                self.message = "Selecciona al menos un vídeo.".into();
                return;
            };
            if self.included.iter().enumerate().any(|(i, &yes)| {
                yes && if self.audio {
                    self.media[i].catalog.audio(&self.prefs).is_none()
                } else {
                    self.media[i]
                        .catalog
                        .video(&self.prefs, self.quality)
                        .is_none()
                }
            }) {
                self.message = "Selección incompatible. Prueba Vídeo y Máxima.".into();
                return;
            }
            if first != self.showing {
                self.show_media(first, w, cx);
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
        if !preview && !self.queue.is_empty() && self.batch.is_none() {
            self.batch = Some((self.audio, self.audio_format, self.quality));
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
            cancel: cancel.clone(),
        };
        let source = self.media.get(self.showing).and_then(|m| m.source.clone());
        let (tx, rx) = async_channel::bounded(8);
        let key = twitter::normalize(&self.input).unwrap_or_else(|| self.input.clone());
        let cached = preview.then(|| self.cache.get(&key)).flatten();
        let hit = cached.is_some();
        if let Some(items) = cached {
            let _ = tx.try_send(Event::Preview(items));
        } else {
            std::thread::spawn(move || {
                let bin = bin_dir();
                let event = req
                    .run(&bin, tx.clone(), source.as_deref())
                    .unwrap_or_else(Event::Error);
                let _ = tx.send_blocking(event);
            });
        }
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(e) = rx.recv().await {
                if this
                    .update_in(cx, |s, w, cx| {
                        if !s.job.as_ref().is_some_and(|job| Arc::ptr_eq(job, &cancel)) {
                            return;
                        }
                        let cancelled = cancel.load(Ordering::Acquire);
                        if !matches!(e, Event::Progress(_)) {
                            s.job = None;
                        }
                        if cancelled {
                            s.batch = None;
                            s.queue.clear();
                        }
                        if s.closing && s.job.is_none() {
                            cx.quit();
                            return;
                        }
                        match e {
                            Event::Preview(..) if cancelled => s.message = "Cancelado.".into(),
                            Event::Preview(items) => {
                                if !hit {
                                    s.cache.insert(key.clone(), items.clone());
                                }
                                s.scroll.set_offset(Default::default());
                                let mut items = items;
                                if !s.completed.is_empty() {
                                    let mut last = None;
                                    let remaining = items
                                        .iter()
                                        .filter(|m| {
                                            if let Some(path) =
                                                m.id().and_then(|id| s.completed.get(id))
                                            {
                                                last = Some(path.clone());
                                                false
                                            } else {
                                                true
                                            }
                                        })
                                        .cloned()
                                        .collect::<Vec<_>>();
                                    if let Some(path) = last {
                                        if remaining.is_empty() {
                                            s.title.clone_from(&items[0].title);
                                            s.message = format!(
                                                "Guardado: {}",
                                                path.file_name().unwrap().to_string_lossy()
                                            );
                                            s.advance(path, w, cx);
                                            cx.notify();
                                            return;
                                        }
                                        items = remaining.into();
                                    }
                                }
                                s.included = vec![true; items.len()];
                                s.media = items;
                                s.show_media(0, w, cx);
                                s.defaults();
                                if s.media.len() > 1 {
                                    s.batch = None;
                                } else if let Some((audio, format, quality)) = s.batch {
                                    s.audio |= audio;
                                    s.audio_format = format;
                                    s.quality = quality;
                                    s.start(w, cx);
                                }
                            }
                            Event::Progress(msg) if msg == s.message => return,
                            Event::Progress(msg) => s.message = msg,
                            Event::Error(msg) => {
                                s.batch = None;
                                s.message = msg
                            }
                            Event::Saved(p) => {
                                if let Some(id) = s.media[s.showing].id() {
                                    s.completed.insert(id.to_owned(), p.clone());
                                }
                                s.message = format!(
                                    "Guardado: {}",
                                    p.file_name().unwrap().to_string_lossy()
                                );
                                if s.prefs.reveal {
                                    cx.reveal_path(&p);
                                }
                                if s.prefs.remember {
                                    s.prefs.record(&s.title);
                                    s.persist();
                                }
                                s.included[s.showing] = false;
                                if !cancelled && s.included.iter().any(|&yes| yes) {
                                    s.start(w, cx);
                                } else {
                                    s.advance(p, w, cx);
                                }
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
            Action::Show(index) => self.show_media(index, w, cx),
            Action::Include => {
                self.included[self.showing] ^= true;
                self.message.clear();
            }
            Action::Advanced => self.advanced ^= true,
            Action::Settings | Action::Section(_) => {
                if let Action::Section(i) = a {
                    self.last_section = i
                }
                self.history = false;
                self.section = Some(self.last_section);
            }
            Action::Back => self.section = None,
            Action::Change(key, index) => {
                self.change(key, index);
                if !self.title.is_empty() {
                    self.refresh_choices();
                }
                self.persist();
            }
            Action::Update(_)
            | Action::App(_)
            | Action::Tools(_)
            | Action::Setup
            | Action::Startup => self.check(a, cx),
            Action::Release => {
                cx.open_url("https://github.com/idsib/Brisa/releases/latest");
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
                    cx.reveal_path(p);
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
                    prompt: Some(tr("Guardar aquí").into()),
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
        let shortcut = if cfg!(target_os = "macos") {
            k.modifiers.platform
        } else {
            k.modifiers.control
        };
        if self.section.is_some() {
            match (shortcut, k.key.as_str()) {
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
        if shortcut && matches!(k.key.as_str(), "q" | "w") {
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
                self.cancel();
                return;
            }
            if self.closing || !self.title.is_empty() || self.batch.is_some() {
                return;
            }
            if k.key == "backspace"
                || !shortcut
                    && k.key_char
                        .as_ref()
                        .is_some_and(|c| !c.contains(char::is_control))
            {
                self.cancel();
                self.job = None;
            } else if !shortcut || !matches!(k.key.as_str(), "v" | "a" | "c") {
                return;
            }
        }
        match (shortcut, k.key.as_str()) {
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
        let view = w.viewport_size();
        let width = f32::from(view.width);
        let inset = if w.is_fullscreen() { 0. } else { TITLEBAR };
        let height = f32::from(view.height) - inset;
        let compact = width < WIDE;
        let pad = if width < 510. {
            14.
        } else if compact || height < 520. {
            20.
        } else {
            30.
        };
        let short = height < 440.;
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
            .pt(px(inset))
            .flex()
            .bg(rgb(bg))
            .text_color(rgb(ink))
            .font_family(if cfg!(target_os = "macos") {
                ".AppleSystemUIFont"
            } else if cfg!(windows) {
                "Segoe UI"
            } else {
                "DejaVu Sans"
            })
            .text_size(px(if self.prefs.large { 16. } else { 14. }))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.sidebar([muted, panel, edge, accent], compact, cx));
        if let Some(section) = self.section {
            return base.child(self.preferences(
                section,
                [ink, muted, panel, edge, accent],
                compact,
                cx,
            ));
        }
        let row = || div().flex().items_center().gap_2();
        let button = |a: Action, label: String, active: bool| {
            row()
                .id(SharedString::from(format!("{a:?}")))
                .justify_center()
                .h(px(if short { 30. } else { 36. }))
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
                .child(div().truncate().child(tr(&label)))
        };
        let label = if self.job.is_some() {
            "Cancelar"
        } else if self.saved.is_some() {
            if cfg!(target_os = "macos") {
                "Ver en Finder"
            } else {
                "Ver en carpeta"
            }
        } else if self.input.is_empty() {
            if cfg!(target_os = "macos") {
                "Pegar  ⌘V"
            } else {
                "Pegar  Ctrl+V"
            }
        } else if !self.message.is_empty() {
            "Reintentar"
        } else if self.title.is_empty() {
            "Continuar  ↵"
        } else if !self.queue.is_empty() || self.included.iter().filter(|&&v| v).count() > 1 {
            "Descargar cola"
        } else {
            "Descargar  ↓"
        };
        let preview = !self.title.is_empty() && self.saved.is_none();
        let notice = self.ready && !preview && self.saved.is_none() && !self.message.is_empty();
        let status = if self.storage_error && self.message.is_empty() {
            Some("No se guardaron los ajustes.".to_owned())
        } else if !notice && !self.message.is_empty() {
            Some(self.message.clone())
        } else {
            None
        };
        let field = row()
            .flex_1()
            .min_w_0()
            .h(px(42.))
            .bg(rgb(panel))
            .border_1()
            .border_color(rgb(if self.selected { accent } else { edge }))
            .rounded_lg()
            .px_3()
            .child(icon("link.svg").size(px(18.)).text_color(rgb(muted)))
            .child(
                div()
                    .truncate()
                    .flex_1()
                    .text_color(rgb(if self.input.is_empty() { muted } else { ink }))
                    .child(if self.input.is_empty() {
                        tr("Pega un enlace público")
                    } else if self.prefs.mask {
                        tr("Enlace oculto")
                    } else {
                        self.input.clone()
                    }),
            )
            .when(!self.input.is_empty() && self.job.is_none(), |d| {
                d.child(button(Action::Clear, "×".into(), false))
            });
        let header = div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .px(px(pad))
            .pt(px(pad))
            .when(!short, |d| {
                d.child(
                    div()
                        .min_w_0()
                        .text_size(px(if compact { 24. } else { 26. }))
                        .font_weight(FontWeight::BOLD)
                        .child(tr("Nueva descarga")),
                )
            })
            .when(!short && (!preview || !self.queue.is_empty()), |d| {
                d.child(div().min_w_0().text_color(rgb(muted)).mb_2().child(
                    if self.queue.is_empty() {
                        tr("Pega uno o varios enlaces, uno por línea. Elige vídeo o audio.")
                    } else {
                        format!("{}: {}", tr("En cola"), self.queue.len() + 1)
                    },
                ))
            })
            .child(
                row().child(field).child(
                    button(Action::Primary, label.into(), true)
                        .flex_shrink_0()
                        .h(px(42.))
                        .when(width >= 510., |d| d.px_4()),
                ),
            );
        let mut content = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .px(px(pad))
            .py(px(if short {
                4.
            } else if preview {
                16.
            } else {
                pad
            }))
            .gap(px(if short {
                6.
            } else if self.advanced {
                8.
            } else if preview {
                12.
            } else {
                16.
            }));
        if !preview {
            let (heading, detail) = if !self.ready {
                if !MANAGED {
                    (
                        "Prepara Brisa para descargar",
                        tr(
                            "Instala yt-dlp, FFmpeg, FFprobe y Deno en el PATH del sistema. Después comprueba los componentes.",
                        ),
                    )
                } else {
                    (
                        "Prepara Brisa para descargar",
                        tr(
                            "Instala yt-dlp, FFmpeg, FFprobe y Deno desde sus proveedores. Brisa verificará cada descarga antes de usarla.",
                        ),
                    )
                }
            } else if self.saved.is_some() {
                ("Descarga completada", self.title.clone())
            } else if notice {
                (self.message.as_str(), String::new())
            } else {
                (
                    "Vídeo y audio, a tu manera",
                    tr("YouTube, Instagram, TikTok, X, Facebook y SoundCloud"),
                )
            };
            content = content
                .flex_grow()
                .child(
                    div()
                        .flex_grow()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .px_5()
                        .when(!short || !self.ready, |d| {
                            d.child(logo().size(px(if height < 520. { 64. } else { 88. })))
                        })
                        .child(
                            div()
                                .min_w_0()
                                .text_center()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(19.))
                                .child(tr(heading)),
                        )
                        .when(!detail.is_empty(), |d| {
                            d.child(
                                div()
                                    .min_w_0()
                                    .text_center()
                                    .text_color(rgb(muted))
                                    .child(detail),
                            )
                        })
                        .when(!self.ready, |d| {
                            d.child(
                                button(
                                    Action::Setup,
                                    if self.checking {
                                        "Verificando…"
                                    } else {
                                        if MANAGED {
                                            "Instalar componentes"
                                        } else {
                                            "Comprobar componentes"
                                        }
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
                                    .min_w_0()
                                    .text_center()
                                    .text_size(px(12.))
                                    .text_color(rgb(muted))
                                    .child(tr(&self.update)),
                            )
                        }),
                )
                .child(
                    row()
                        .border_t_1()
                        .border_color(rgb(edge))
                        .pt_3()
                        .child(div().text_color(rgb(muted)).child(tr("Destino")))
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
            let mut picker = div().flex().flex_wrap().items_center().gap_2();
            if self.media.len() > 1 {
                for (i, &included) in self.included.iter().enumerate() {
                    picker = picker.child(button(
                        Action::Show(i),
                        format!("{}{}", i + 1, if included { " ✓" } else { "" }),
                        self.showing == i,
                    ));
                }
                picker = picker.child(button(
                    Action::Include,
                    if self.included[self.showing] {
                        "Excluir"
                    } else {
                        "Incluir"
                    }
                    .into(),
                    false,
                ));
            }
            let mut modes = div().flex().flex_wrap().items_center().gap_2();
            if self.video_allowed {
                modes = modes.child(button(Action::Video, "Vídeo".into(), !self.audio))
            }
            if self.has_audio {
                modes = modes.child(button(Action::Audio, "Audio".into(), self.audio))
            }
            let mut choices = div().flex().flex_wrap().items_center().gap_2();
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
                for &n in &self.resolutions {
                    choices = choices.child(button(
                        Action::Quality(n),
                        LABELS[n].to_string(),
                        self.quality == n,
                    ))
                }
                self.catalog
                    .video(&self.prefs, self.quality)
                    .map(|s| {
                        let format = ["MP4 / MKV", "MP4", "MKV"][self.prefs.container];
                        let detail = s.detail();
                        if detail.is_empty() {
                            format.to_owned()
                        } else if width < 510. {
                            detail
                        } else {
                            format!("{detail}  ·  {format}")
                        }
                    })
                    .unwrap_or_else(|| "Sin pistas MP4 · Cambia a Auto en Ajustes".into())
            };
            modes = modes.child(
                div()
                    .ml_auto()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .max_w_full()
                    .overflow_hidden()
                    .text_size(px(13.))
                    .text_color(rgb(muted))
                    .child(tr(&detail)),
            );
            let thumb_w = if short || width < 510. { 80. } else { 152. };
            let technical = if self.audio {
                self.catalog.audio(&self.prefs)
            } else {
                self.catalog.video(&self.prefs, self.quality)
            }
            .map(|s| self.catalog.details(&s))
            .unwrap_or_default();
            let advanced = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(button(
                    Action::Advanced,
                    if self.advanced {
                        "Menos opciones"
                    } else {
                        "Opciones avanzadas"
                    }
                    .into(),
                    self.advanced,
                ))
                .children(technical.split(" · ").filter(|v| !v.is_empty()).map(|v| {
                    div()
                        .flex_shrink_0()
                        .max_w_full()
                        .truncate()
                        .text_color(rgb(muted))
                        .text_size(px(12.))
                        .child(v.to_owned())
                }));
            content = content
                .when(self.media.len() > 1, |d| d.child(picker))
                .child(
                    row()
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .w(px(thumb_w))
                                .h(px(thumb_w * 9. / 16.))
                                .rounded_lg()
                                .overflow_hidden()
                                .bg(rgb(panel))
                                .map(|d| match &self.thumbnail {
                                    Some(image) => d.child(
                                        img(image.clone()).size_full().object_fit(ObjectFit::Cover),
                                    ),
                                    None => d.child(
                                        icon(if self.audio { "audio.svg" } else { "video.svg" })
                                            .text_color(rgb(muted)),
                                    ),
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .w_full()
                                        .line_clamp(if short { 1 } else { 2 })
                                        .text_size(px(if short { 15. } else { 17. }))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(self.title.clone()),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .truncate()
                                        .text_color(rgb(muted))
                                        .child(tr(&self.info)),
                                ),
                        ),
                )
                .child(modes)
                .child(choices)
                .child(advanced)
                .when(self.advanced, |d| {
                    let options = |label: &str, key: OptionKey, names: &[&str], selected: usize| {
                        let mut line = div().flex().items_center().flex_wrap().gap_2().child(
                            div()
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .text_color(rgb(muted))
                                .child(tr(label)),
                        );
                        for (i, name) in names.iter().enumerate() {
                            line = line.child(button(
                                Action::Change(key, i),
                                (*name).into(),
                                selected == i,
                            ));
                        }
                        line
                    };
                    if self.audio {
                        d.child(options(
                            "Bitrate · kb/s",
                            OptionKey::Bitrate,
                            &settings::RATES,
                            self.prefs.bitrate,
                        ))
                    } else {
                        d.child(options(
                            "Contenedor",
                            OptionKey::Container,
                            &["Auto", "MP4", "MKV"],
                            self.prefs.container,
                        ))
                        .child(options(
                            "Códec preferido",
                            OptionKey::Codec,
                            &settings::CODECS,
                            self.prefs.codec,
                        ))
                    }
                })
                .child(
                    row()
                        .child(div().text_color(rgb(muted)).child(tr("Destino")))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(self.prefs.destination()),
                        )
                        .child(button(Action::Folder, "Cambiar…".into(), false)),
                );
        }
        base.child(
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .flex()
                .flex_col()
                .child(header)
                .child(
                    div()
                        .id("main-scroll")
                        .track_scroll(&self.scroll)
                        .flex()
                        .flex_col()
                        .flex_1()
                        .w_full()
                        .min_w_0()
                        .min_h_0()
                        .overflow_x_hidden()
                        .overflow_y_scroll()
                        .child(content),
                )
                .when_some(status, |d, msg| {
                    d.child(
                        div()
                            .w_full()
                            .flex_shrink_0()
                            .px(px(pad))
                            .pb(px(pad))
                            .text_size(px(13.))
                            .text_color(rgb(muted))
                            .when_some(
                                self.job.as_ref().and_then(|_| progress(&msg)),
                                |d, percent| {
                                    d.child(
                                        div()
                                            .w_full()
                                            .h(px(4.))
                                            .mb_2()
                                            .rounded_full()
                                            .bg(rgb(edge))
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(relative(percent))
                                                    .rounded_full()
                                                    .bg(rgb(accent)),
                                            ),
                                    )
                                },
                            )
                            .child(div().line_clamp(2).child(tr(&msg))),
                    )
                }),
        )
    }
}
fn main() {
    let started = std::time::Instant::now();
    Application::new().with_assets(Files).run(move |cx| {
        cx.on_window_closed(|cx| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT + TITLEBAR)), cx);
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Brisa".into()),
                    appears_transparent: cfg!(target_os = "macos"),
                    ..Default::default()
                }),
                is_resizable: true,
                window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT + TITLEBAR))),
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
                        s.writes.close();
                        let done = s.flushed.clone();
                        async move {
                            let _ = done.recv().await;
                        }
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
                    let (writes, rx) = async_channel::bounded::<Settings>(1);
                    let (done, flushed) = async_channel::bounded(1);
                    let (reports, errors) = async_channel::bounded(1);
                    cx.background_executor()
                        .spawn(async move {
                            while let Ok(prefs) = rx.recv().await {
                                let _ = reports.force_send(prefs.save(&Settings::file()).is_err());
                            }
                            let _ = done.try_send(());
                        })
                        .detach();
                    cx.spawn(async move |this, cx| {
                        while let Ok(error) = errors.recv().await {
                            let _ = this.update(cx, |s: &mut Brisa, cx| {
                                if s.storage_error != error {
                                    s.storage_error = error;
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .detach();
                    let mut brisa = Brisa {
                        scroll: ScrollHandle::new(),
                        thumbnail: None,
                        thumbnail_task: None,
                        writes,
                        flushed,
                        queue: VecDeque::new(),
                        batch: None,
                        focus,
                        input: String::new(),
                        selected: false,
                        prefs: stored.unwrap_or_default(),
                        catalog: Catalog::default(),
                        cache: queue::Cache::default(),
                        media: Arc::default(),
                        showing: 0,
                        included: Vec::new(),
                        completed: Default::default(),
                        advanced: false,
                        resolutions: Vec::new(),
                        has_audio: false,
                        video_allowed: false,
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
                    i18n::set(brisa.prefs.spanish);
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
