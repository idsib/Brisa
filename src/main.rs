#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use gpui::{prelude::*, *};
mod accessibility;
mod engine;
mod formats;
mod i18n;
mod navigation;
use navigation::Navigation;
#[cfg(target_os = "macos")]
mod menus;
mod preferences;
use i18n::tr;
mod queue;
mod queue_ui;
use std::collections::VecDeque;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod app_update;
mod components;
mod downloads;
mod settings;
mod thumbnail;
mod twitter;
use components::{releases, updater};
const MANAGED: bool = true;
const APP_UPDATES: bool = cfg!(all(target_os = "macos", target_arch = "x86_64"));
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
fn wordmark(dark: bool, width: f32) -> Img {
    let path = if dark {
        "wordmark-dark.svg"
    } else {
        "wordmark-light.svg"
    };
    img(ImageSource::Resource(Resource::Embedded(path.into())))
        .w(px(width))
        .h(px(width * 72. / 306.))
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
            "wordmark-dark.svg" => include_bytes!("../icons/wordmark-dark.svg"),
            "wordmark-light.svg" => include_bytes!("../icons/wordmark-light.svg"),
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
    Input,
    Done,
    Primary,
    Clear,
    Folder,
    Audio,
    Video,
    Quality(usize),
    Show(usize),
    Include,
    Queue,
    RemoveQueued(usize),
    CancelJob(u64),
    RetryJob(u64),
    RemoveJob(u64),
    ClearQueue,
    Concurrency(i8),
    ShowQueue,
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
    nav: Navigation,
    scroll: ScrollHandle,
    thumbnails: Vec<Option<Arc<RenderImage>>>,
    thumbnail_task: Option<Task<()>>,
    focus: FocusHandle,
    input: String,
    selected: bool,
    queue: VecDeque<String>,
    queue_open: bool,
    downloads: downloads::Queue,
    download_tx: async_channel::Sender<downloads::QueueEvent>,
    download_rx: async_channel::Receiver<downloads::QueueEvent>,
    queue_hidden: bool,
    link_number: usize,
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
        self.quality =
            if !self.catalog.is_gif() && self.resolutions.contains(&self.prefs.resolution) {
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
            let mut components_ok = true;
            let components = matches!(
                action,
                Action::Setup | Action::Tools(_) | Action::Update(_) | Action::Startup
            );
            if components {
                let install = matches!(
                    action,
                    Action::Setup | Action::Tools(true) | Action::Update(Mode::Install)
                );
                let result = releases::tools(install);
                components_ok = result.is_ok();
                results.push(result);
            }
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            if matches!(action, Action::App(_)) || (action == Action::Setup && p.auto_app) {
                let exe = std::env::current_exe().unwrap();
                if let Some(app) = exe.ancestors().nth(3) {
                    results.push(app_update::application(app, action == Action::App(true)));
                }
            }
            let ready = releases::ready() && components_ok;
            let summary = results
                .into_iter()
                .map(|result| result.unwrap_or_else(str::to_owned))
                .collect::<Vec<_>>()
                .join(" · ");
            (summary, ready)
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
    fn listen_downloads(&self, w: &mut Window, cx: &mut Context<Self>) {
        let received = self.download_rx.clone();
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(event) = received.recv().await {
                let thumbnail = this
                    .update_in(cx, |s, _, cx| s.apply_download_event(event, cx))
                    .ok()
                    .flatten();
                if let Some((id, token, url)) = thumbnail {
                    let image = cx
                        .background_executor()
                        .spawn(async move { downloads::fetch_thumbnail(&url) })
                        .await;
                    if let Some(image) = image {
                        let _ = this.update(cx, |s, cx| {
                            if let Some(job) = s.downloads.find_mut(id, token) {
                                job.thumbnail = Some(image);
                                cx.notify();
                            }
                        });
                    }
                }
            }
        })
        .detach();
    }

    fn pump_downloads(&mut self, _cx: &mut Context<Self>) {
        let limit = self.prefs.concurrency.clamp(1, 6);
        while self.downloads.active() < limit {
            let Some(start) = self.downloads.next_queued() else {
                break;
            };
            downloads::spawn(
                bin_dir(),
                start,
                self.prefs.clone(),
                self.download_tx.clone(),
            );
        }
    }

    fn apply_download_event(
        &mut self,
        event: downloads::QueueEvent,
        cx: &mut Context<Self>,
    ) -> Option<(u64, u64, String)> {
        let id = event.id;
        let token = event.token;
        let mut changed = false;
        let mut thumbnail = None;
        let mut finished = false;
        let mut reveal = None;
        let mut completed_title = None;
        if let Some(job) = self.downloads.find_mut(id, token) {
            match event.kind {
                downloads::Kind::Metadata {
                    title,
                    info,
                    thumbnail: url,
                } => {
                    changed = job.title != title || job.info != info || job.thumb_url != url;
                    job.title = title;
                    job.info = info;
                    job.thumb_url = url.clone();
                    job.status = downloads::Status::Downloading;
                    if let Some(url) = url {
                        thumbnail = Some((id, token, url));
                    }
                }
                downloads::Kind::Progress(progress) => {
                    if job.progress != progress {
                        job.progress = progress;
                        job.status = downloads::Status::Downloading;
                        changed = true;
                    }
                }
                downloads::Kind::Stage(stage) => {
                    if job.status != downloads::Status::Processing {
                        job.status = downloads::Status::Processing;
                        job.progress.fraction = 1.;
                        job.progress.percent = 100;
                        job.progress.speed = stage;
                        job.progress.eta = "—".into();
                        changed = true;
                    }
                }
                downloads::Kind::Done(path) => {
                    job.status = downloads::Status::Done;
                    job.progress.fraction = 1.;
                    job.progress.percent = 100;
                    job.progress.speed = "—".into();
                    job.progress.eta = "—".into();
                    if self.prefs.reveal {
                        reveal = Some(path.clone());
                    }
                    if self.prefs.remember {
                        completed_title = Some(job.title.clone());
                    }
                    job.path = Some(path);
                    changed = true;
                    finished = true;
                }
                downloads::Kind::Failed(error) => {
                    job.status = downloads::Status::Failed;
                    job.error = Some(error);
                    changed = true;
                    finished = true;
                }
                downloads::Kind::Cancelled => {
                    job.status = downloads::Status::Cancelled;
                    changed = true;
                    finished = true;
                }
            }
        }
        if let Some(path) = reveal {
            cx.reveal_path(&path);
        }
        if let Some(title) = completed_title {
            self.prefs.record(&title);
            self.persist();
        }
        if finished {
            self.pump_downloads(cx);
        }
        if changed {
            cx.notify();
        }
        thumbnail
    }

    fn clear(&mut self, w: &mut Window) {
        self.queue.clear();
        self.queue_open = false;
        self.link_number = 1;
        self.completed.clear();
        self.batch = None;
        self.reset_item(w);
    }
    fn advance(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.queue.pop_front() {
            self.reset_item(w);
            self.link_number += 1;
            self.queue_open = false;
            self.input = next;
            self.start(w, cx);
        } else {
            self.batch = None;
            self.scroll.set_offset(Default::default());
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
        for image in self.thumbnails.drain(..).flatten() {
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
    fn show_media(&mut self, index: usize, cx: &mut Context<Self>) {
        let item = &self.media[index];
        self.showing = index;
        self.thumbnail_task = None;
        self.title.clone_from(&item.title);
        self.info.clone_from(&item.info);
        self.catalog.clone_from(&item.catalog);
        self.message.clear();
        if self.thumbnails[index].is_none()
            && let Some(url) = item.thumbnail.clone()
        {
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
                            s.thumbnails[index] = Some(image);
                            cx.notify();
                        }
                    });
                }
            }));
        }
        self.refresh_choices();
        if self.catalog.is_gif() {
            return;
        }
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
        self.nav.focused = self.nav.focused.map(|_| Action::Input);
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
                self.message = "Selecciona al menos un archivo.".into();
                return;
            };
            if self.included.iter().enumerate().any(|(i, &yes)| {
                yes && if self.media[i].is_gif() {
                    self.media[i].catalog.video(&self.prefs, 0).is_none()
                } else if self.audio {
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
                self.show_media(first, cx);
            }
        }
        let selection = if preview {
            None
        } else if self.catalog.is_gif() {
            self.catalog.video(&self.prefs, 0)
        } else if self.audio {
            self.catalog.audio(&self.prefs)
        } else {
            self.catalog.video(&self.prefs, self.quality)
        };
        if !preview && selection.is_none() {
            self.message = "Sin pista compatible. Cambia el formato en Ajustes.".into();
            return;
        }
        if !preview && !self.queue.is_empty() {
            let plan = downloads::Plan {
                audio: self.audio && !self.catalog.is_gif(),
                audio_format: self.audio_format,
                quality: self.quality,
            };
            let mut links = vec![self.input.clone()];
            links.extend(self.queue.drain(..));
            self.downloads.enqueue(links, plan);
            self.queue.clear();
            self.queue_open = false;
            self.input.clear();
            self.reset_item(w);
            self.queue_hidden = false;
            self.pump_downloads(cx);
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.queue_open = false;
        self.scroll.set_offset(Default::default());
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
            audio: self.audio && !self.catalog.is_gif(),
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
                            s.queue_open = false;
                            s.link_number = 1;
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
                                s.thumbnails = vec![None; s.media.len()];
                                s.show_media(0, cx);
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
                            Event::Stats(stats) => {
                                let next = format!(
                                    "{}% · {} · ETA {}",
                                    stats.percent, stats.speed, stats.eta
                                );
                                if s.message != next {
                                    s.message = next;
                                } else {
                                    return;
                                }
                            }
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
            Action::Queue => {
                self.queue_open ^= true;
                self.scroll.set_offset(Default::default());
            }
            Action::RemoveQueued(i) => {
                self.queue.remove(i);
                if self.queue.is_empty() {
                    self.queue_open = false;
                }
            }
            Action::Show(index) => self.show_media(index, cx),
            Action::Include => {
                self.included[self.showing] ^= true;
                self.message.clear();
            }
            Action::Advanced => self.advanced ^= true,
            Action::Settings | Action::Section(_) => {
                self.nav.settings.set_offset(Default::default());
                if let Action::Section(i) = a {
                    self.last_section = i
                }
                self.history = false;
                self.section = Some(self.last_section);
                if self.nav.focused.is_some() {
                    self.nav
                        .focus(Action::Section(self.last_section), true, &self.scroll);
                }
            }
            Action::Back => {
                if self.section.is_some() {
                    self.section = None;
                    self.nav.focused = self.nav.focused.map(|_| Action::Input);
                } else if !self.downloads.is_empty()
                    && self.downloads.active() == 0
                    && self.downloads.queued() == 0
                {
                    self.queue_hidden = true;
                }
            }
            Action::Done => {
                self.section = None;
                self.nav.focused = self.nav.focused.map(|_| Action::Input);
            }
            Action::ShowQueue => {
                self.queue_hidden = false;
                self.section = None;
            }
            Action::CancelJob(id) => self.downloads.cancel(id),
            Action::RetryJob(id) => {
                if self.downloads.retry(id) {
                    self.pump_downloads(cx);
                }
            }
            Action::RemoveJob(id) => {
                self.downloads.remove(id);
                self.pump_downloads(cx);
            }
            Action::ClearQueue => {
                self.downloads.jobs.retain(|job| !job.status.terminal());
                if self.downloads.is_empty() {
                    self.queue_hidden = false;
                }
            }
            Action::Concurrency(delta) => {
                let next = self.prefs.concurrency as i32 + i32::from(delta);
                self.prefs.concurrency = next.clamp(1, 6) as usize;
                self.persist();
                self.pump_downloads(cx);
            }
            Action::Input => self.selected = false,
            Action::Change(key, index) => {
                #[cfg(target_os = "macos")]
                let spanish = self.prefs.spanish;
                self.change(key, index);
                if !self.title.is_empty() {
                    self.refresh_choices();
                }
                self.persist();
                #[cfg(target_os = "macos")]
                if spanish != self.prefs.spanish {
                    menus::refresh(cx);
                }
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
        #[cfg(target_os = "macos")]
        if k.modifiers.platform || k.modifiers.control {
            return;
        }
        let shortcut = k.modifiers.control;
        if !shortcut && !k.modifiers.alt {
            match k.key.as_str() {
                "tab" => {
                    self.nav
                        .advance(k.modifiers.shift, self.section.is_some(), &self.scroll);
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "enter" | "space" => {
                    if let Some(action) = self.nav.current().filter(|a| *a != Action::Input) {
                        self.act(action, w, cx);
                        cx.stop_propagation();
                        return;
                    }
                }
                _ => {}
            }
        }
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
                self.nav.focused = Some(Action::Input);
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
                    self.nav.focused = Some(Action::Input);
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
mod ui;
fn main() {
    if std::env::args().any(|argument| argument == "--self-test") {
        let outcome = components::self_test();
        if let Some(path) = std::env::var_os("BRISA_SELFTEST_RESULT") {
            let message = match &outcome {
                Ok(message) => format!("OK {message}"),
                Err(error) => format!("FAIL {error}"),
            };
            let _ = std::fs::write(path, message);
        }
        match &outcome {
            Ok(message) => println!("{message}"),
            Err(error) => eprintln!("Component self-test failed: {error}"),
        }
        std::process::exit(if outcome.is_ok() { 0 } else { 1 });
    }
    let started = std::time::Instant::now();
    let app = Application::new().with_assets(Files);
    #[cfg(target_os = "macos")]
    app.on_reopen(menus::show);
    app.run(move |cx| {
        if let Err(err) = cx.text_system().add_fonts(vec![
            std::borrow::Cow::Borrowed(include_bytes!("../fonts/Inter-400.ttf")),
            std::borrow::Cow::Borrowed(include_bytes!("../fonts/Inter-500.ttf")),
            std::borrow::Cow::Borrowed(include_bytes!("../fonts/Inter-600.ttf")),
            std::borrow::Cow::Borrowed(include_bytes!("../fonts/Inter-700.ttf")),
        ]) {
            eprintln!("Inter: {err}");
        }
        cx.on_window_closed(|cx| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT + TITLEBAR)), cx);
        cx.open_window(
            WindowOptions {
                show: cfg!(target_os = "linux"),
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
                    #[cfg(target_os = "macos")]
                    w.on_window_should_close(cx, |_, _| {
                        menus::close();
                        false
                    });
                    #[cfg(not(target_os = "macos"))]
                    {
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
                    }
                    let stored = Settings::load(&Settings::file());
                    let damaged = stored.is_err();
                    let (writes, rx) = async_channel::bounded::<Settings>(1);
                    let (download_tx, download_rx) = async_channel::unbounded();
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
                        nav: Navigation {
                            accessibility: accessibility::Bridge::new(w, cx),
                            ..Default::default()
                        },
                        scroll: ScrollHandle::new(),
                        thumbnails: Vec::new(),
                        thumbnail_task: None,
                        writes,
                        flushed,
                        queue: VecDeque::new(),
                        queue_open: false,
                        downloads: downloads::Queue::default(),
                        download_tx,
                        download_rx,
                        queue_hidden: false,
                        link_number: 1,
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
                    brisa.listen_downloads(w, cx);
                    brisa.check(Action::Setup, cx);
                    brisa
                })
            },
        )
        .unwrap();
        #[cfg(target_os = "macos")]
        menus::install(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::progress;

    #[test]
    fn only_finite_percentages_drive_progress() {
        assert_eq!(progress("12.5%  1 MiB/s"), Some(0.125));
        assert_eq!(progress("101%"), Some(1.));
        assert_eq!(progress("NaN%"), None);
        assert_eq!(progress("Convirtiendo a GIF…"), None);
    }
}
