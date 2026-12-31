#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use gpui::{prelude::*, *};
mod accessibility;
mod app_icon;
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
mod youtube_music;
use std::collections::VecDeque;
mod app_update;
mod components;
mod downloads;
mod settings;
mod thumbnail;
mod tools;
mod twitter;
use components::{releases, updater};
const MANAGED: bool = true;
const APP_UPDATES: bool = true;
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
const WIDE: f32 = 860.;
const SIDEBAR: f32 = 211.;
const SIDEBAR_COMPACT: f32 = 64.;

fn icon(name: &str) -> Svg {
    svg().path(name.to_owned()).size(px(20.))
}
fn solid_icon(name: &str) -> Svg {
    svg().path(format!("nav-{name}")).size(px(21.))
}
fn logo() -> Img {
    img(ImageSource::Resource(Resource::Embedded(
        "Brisa.svg".into(),
    )))
}
fn mascot() -> Img {
    img(ImageSource::Resource(Resource::Embedded(
        "brisa-mascot.svg".into(),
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

fn glass(color: u32, alpha: u8) -> Rgba {
    rgba(((color & 0x00ff_ffff) << 8) | alpha as u32)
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
            "brisa-mascot.svg" => include_bytes!("../icons/brisa-mascot.svg"),
            "icon-original.svg" => include_bytes!("../Brisa.svg"),
            "icon-azul.svg" => include_bytes!("../icons/icon-azul.svg"),
            "icon-claro.svg" => include_bytes!("../icons/icon-claro.svg"),
            "icon-oscuro.svg" => include_bytes!("../icons/icon-oscuro.svg"),
            "icon-monocromo.svg" => include_bytes!("../icons/icon-monocromo.svg"),
            "nav-appearance.svg" => include_bytes!("../icons/solid/appearance.svg"),
            "nav-accessibility.svg" => include_bytes!("../icons/solid/accessibility.svg"),
            "nav-updates.svg" => include_bytes!("../icons/solid/updates.svg"),
            "nav-video.svg" => include_bytes!("../icons/solid/video.svg"),
            "nav-audio.svg" => include_bytes!("../icons/solid/audio.svg"),
            "nav-metadata.svg" => include_bytes!("../icons/solid/metadata.svg"),
            "nav-privacy.svg" => include_bytes!("../icons/solid/privacy.svg"),
            "nav-downloads.svg" => include_bytes!("../icons/solid/downloads.svg"),
            "nav-new-download.svg" => include_bytes!("../icons/solid/new-download.svg"),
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
    AddLinks,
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
    MoveJob(u64, i8),
    ClearQueue,
    Concurrency(i8),
    ShowQueue,
    Advanced,
    Settings,
    Back,
    Section(usize),
    EditLink(usize),
    RemoveLink(usize),
    DownloadDraft,
    BatchEdit,
    CancelEdit,
    DraftAudio(bool),
    DraftQuality(usize),
    DraftAudioFormat(usize),
    DraftApplyAll(bool),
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct DraftOptions {
    audio: bool,
    quality: usize,
    audio_format: usize,
}

impl Default for DraftOptions {
    fn default() -> Self {
        Self {
            audio: false,
            quality: 0,
            audio_format: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct DraftLink {
    url: String,
    options: DraftOptions,
}

struct Brisa {
    nav: Navigation,
    scroll: ScrollHandle,
    queue_scroll: UniformListScrollHandle,
    thumbnails: Vec<Option<Arc<RenderImage>>>,
    thumbnail_task: Option<Task<()>>,
    focus: FocusHandle,
    input: String,
    draft: Vec<DraftLink>,
    editing_link: Option<usize>,
    batch_edit: bool,
    edit_audio: bool,
    edit_quality: usize,
    edit_audio_format: usize,
    edit_apply_all: bool,
    pending_options: Option<DraftOptions>,
    selected: bool,
    queue: VecDeque<String>,
    queue_open: bool,
    downloads: downloads::Manager,
    download_rx: async_channel::Receiver<downloads::Signal>,
    download_thumbs: std::collections::HashMap<u64, Arc<RenderImage>>,
    thumb_requests: std::collections::HashMap<u64, String>,
    thumbnail_inflight: usize,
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
    pending_update: Option<String>,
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
            Action::Update(Mode::Check) | Action::Tools(false) => "Consultando GitHub…",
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
                let result = if action == Action::Startup && releases::ready() {
                    Ok("Componentes listos.".to_owned())
                } else {
                    releases::tools(install).map_err(str::to_owned)
                };
                components_ok = result.is_ok();
                results.push(result);
            }
            let mut available = None;
            if matches!(action, Action::Setup | Action::Startup) && p.auto_app && APP_UPDATES {
                let current = app_update::current_version();
                match app_update::check() {
                    Ok(Some(version)) => {
                        results.push(Ok(format!(
                            "Disponible: Brisa {version} · Instalada: {current}"
                        )));
                        available = Some(version);
                    }
                    Ok(None) => results.push(Ok(format!("Brisa {current} está al día."))),
                    Err(error) => results.push(Err(error)),
                }
            }
            let ready = releases::ready() && components_ok;
            let summary = results
                .into_iter()
                .map(|result| result.unwrap_or_else(|error| error))
                .collect::<Vec<_>>()
                .join(" · ");
            (summary, ready, available)
        });
        cx.spawn(async move |this, cx| {
            let (result, ready, available) = task.await;
            let _ = this.update(cx, |s, cx| {
                s.update = result;
                s.pending_update = available;
                s.ready = ready;
                s.downloads.set_ready(ready);
                s.checking = false;
                cx.notify();
            });
        })
        .detach();
    }
    fn check_app(&mut self, install_now: bool, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        if install_now {
            let Some(version) = self.pending_update.clone() else {
                return;
            };
            self.checking = true;
            self.update = format!("Preparando Brisa {version}…");
            let (tx, rx) = async_channel::unbounded::<String>();
            let progress = tx.clone();
            cx.spawn(async move |this, cx| {
                while let Ok(message) = rx.recv().await {
                    let _ = this.update(cx, |s, cx| {
                        if s.update != message {
                            s.update = message;
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
            let task = cx.background_executor().spawn(async move {
                app_update::install(&version, &move |message| {
                    let _ = progress.try_send(message.to_owned());
                })
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |s, cx| {
                    s.checking = false;
                    match result {
                        Ok(message) => {
                            s.update = message;
                            s.pending_update = None;
                        }
                        Err(message) => s.update = message,
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }
        self.checking = true;
        self.update = "Consultando GitHub…".into();
        let task = cx
            .background_executor()
            .spawn(async { app_update::check() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.checking = false;
                let current = app_update::current_version();
                match result {
                    Ok(Some(version)) => {
                        s.update = format!("Disponible: Brisa {version} · Instalada: {current}");
                        s.pending_update = Some(version);
                    }
                    Ok(None) => {
                        s.update = format!("Brisa {current} está al día.");
                        s.pending_update = None;
                    }
                    Err(message) => s.update = message,
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn listen_downloads(&self, w: &mut Window, cx: &mut Context<Self>) {
        let received = self.download_rx.clone();
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(signal) = received.recv().await {
                match signal {
                    downloads::Signal::Progress => {
                        let _ = this.update(cx, |s, cx| {
                            if !s.queue_hidden && s.section.is_none() {
                                cx.notify();
                            }
                        });
                    }
                    downloads::Signal::Structural => {
                        let _ = this.update_in(cx, |s, w, cx| {
                            s.refresh_download_thumbs(w, cx);
                            cx.notify();
                        });
                    }
                    downloads::Signal::Saved { title, path } => {
                        let _ = this.update_in(cx, |s, _, cx| {
                            if s.prefs.reveal {
                                cx.reveal_path(&path);
                            }
                            if s.prefs.remember {
                                s.prefs.record(&title);
                                s.persist();
                            }
                        });
                    }
                }
            }
        })
        .detach();
    }

    fn refresh_download_thumbs(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let jobs = self.downloads.rows(0..self.downloads.len());
        let alive: std::collections::HashSet<_> = jobs.iter().map(|job| job.id).collect();
        self.download_thumbs.retain(|id, image| {
            if alive.contains(id) {
                true
            } else {
                let _ = w.drop_image(image.clone());
                false
            }
        });
        self.thumb_requests.retain(|id, _| alive.contains(id));
        for job in jobs {
            if self.thumbnail_inflight == 2 {
                break;
            }
            let Some(url) = job.thumb_url else { continue };
            if self.thumb_requests.get(&job.id) == Some(&url) {
                continue;
            }
            let id = job.id;
            self.thumb_requests.insert(id, url.clone());
            self.thumbnail_inflight += 1;
            cx.spawn_in(w, async move |view, cx| {
                let (url, image) = cx
                    .background_executor()
                    .spawn(async move {
                        let image = thumbnail::fetch_cached(&url);
                        (url, image)
                    })
                    .await;
                let _ = view.update_in(cx, |s, w, cx| {
                    s.thumbnail_inflight -= 1;
                    if let Some(image) = image
                        && s.thumb_requests.get(&id) == Some(&url)
                    {
                        if let Some(old) = s.download_thumbs.insert(id, image) {
                            let _ = w.drop_image(old);
                        }
                        if !s.queue_hidden && s.section.is_none() {
                            cx.notify();
                        }
                    }
                    s.refresh_download_thumbs(w, cx);
                });
            })
            .detach();
        }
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
        self.pending_options = None;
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
                    .spawn(async move { (thumbnail::fetch_cached(&url), url) })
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
        if self.catalog.is_gif() || self.catalog.has_photo() {
            return;
        }
        self.audio = !self.video_allowed || (self.audio && self.has_audio);
        if !self.resolutions.contains(&self.quality) {
            self.quality = 0;
        }
    }
    fn paste(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        #[cfg(feature = "qa")]
        if let Some(text) = qa::queue_clipboard() {
            self.replace_input(&text, w, cx);
            return;
        }
        let clipboard = cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .unwrap_or_default();
        self.replace_input(&clipboard, w, cx)
    }
    fn default_draft_options(&self) -> DraftOptions {
        clamp_draft_options(DraftOptions {
            audio: false,
            quality: self.prefs.resolution,
            audio_format: self.prefs.audio,
        })
    }
    fn edit_options(&self) -> DraftOptions {
        clamp_draft_options(DraftOptions {
            audio: self.edit_audio,
            quality: self.edit_quality,
            audio_format: self.edit_audio_format,
        })
    }
    fn add_draft(&mut self, links: Vec<String>) -> usize {
        let options = self.default_draft_options();
        add_draft_links(&mut self.draft, links, options)
    }
    fn absorb_input(&mut self) -> usize {
        let added = self.add_draft(queue::extract(&self.input));
        if added > 0 {
            self.input.clear();
        }
        added
    }
    fn replace_input(&mut self, clipboard: &str, _w: &mut Window, cx: &mut Context<Self>) {
        self.nav.focused = self.nav.focused.map(|_| Action::Input);
        let links = queue::extract(clipboard);
        if !self.downloads.is_empty() && !self.queue_hidden && self.section.is_none() {
            if links.is_empty() {
                self.message = "Copia primero un enlace público.".into();
                cx.notify();
                return;
            }
            let plan = downloads::Plan {
                audio: false,
                audio_format: self.prefs.audio,
                quality: self.prefs.resolution,
            };
            let added = self
                .downloads
                .enqueue(VecDeque::from(links), plan, self.prefs.clone());
            self.queue_hidden = false;
            self.section = None;
            if added == 0 {
                self.message = "Esos enlaces ya están en la cola.".into();
            } else {
                self.input.clear();
            }
            cx.notify();
            return;
        }
        if self.editing_link.is_some() {
            if let Some(first) = links.first() {
                self.input = first.clone();
                self.message.clear();
            } else {
                self.input.push_str(clipboard);
            }
            cx.notify();
            return;
        }
        if links.is_empty() {
            self.message = "Copia primero un enlace público.".into();
            cx.notify();
            return;
        }
        let added = self.add_draft(links);
        self.input.clear();
        self.selected = false;
        self.message = if added == 0 {
            "Esos enlaces ya están en la lista.".into()
        } else {
            String::new()
        };
        cx.notify();
    }
    fn commit_edit(&mut self, cx: &mut Context<Self>) {
        if self.batch_edit {
            let options = self.edit_options();
            apply_draft_options(&mut self.draft, None, options);
            self.batch_edit = false;
            self.edit_apply_all = false;
            self.message.clear();
            cx.notify();
            return;
        }
        let Some(index) = self.editing_link else {
            return;
        };
        if let Err(message) = replace_draft_link(&mut self.draft, index, &self.input) {
            self.message = message;
            cx.notify();
            return;
        }
        let options = self.edit_options();
        if self.edit_apply_all {
            apply_draft_options(&mut self.draft, None, options);
        } else {
            apply_draft_options(&mut self.draft, Some(index), options);
        }
        self.editing_link = None;
        self.edit_apply_all = false;
        self.input.clear();
        self.message.clear();
        cx.notify();
    }
    fn download_draft(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.batch_edit || self.editing_link.is_some() {
            self.commit_edit(cx);
            if self.batch_edit || self.editing_link.is_some() {
                return;
            }
        }
        if !self.input.is_empty() {
            self.absorb_input();
        }
        if self.draft.is_empty() {
            self.message = "Copia primero un enlace público.".into();
            cx.notify();
            return;
        }
        let links: Vec<DraftLink> = self.draft.drain(..).collect();
        if self.title.is_empty()
            && self.saved.is_none()
            && self.downloads.is_empty()
            && links.len() == 1
        {
            let item = links.into_iter().next().unwrap_or(DraftLink {
                url: String::new(),
                options: DraftOptions::default(),
            });
            self.audio = item.options.audio;
            self.audio_format = item.options.audio_format;
            self.quality = item.options.quality;
            self.pending_options = Some(item.options);
            self.input = item.url;
            self.selected = false;
            self.message.clear();
            self.start(w, cx);
            cx.notify();
            return;
        }
        let mut added = 0;
        for item in links {
            let plan = downloads::Plan {
                audio: item.options.audio,
                audio_format: item.options.audio_format,
                quality: item.options.quality,
            };
            added += self
                .downloads
                .enqueue(std::iter::once(item.url), plan, self.prefs.clone());
        }
        self.queue_hidden = false;
        self.section = None;
        self.selected = false;
        self.message = if added == 0 {
            "Esos enlaces ya están en la cola.".into()
        } else {
            String::new()
        };
        cx.notify();
    }
    fn files_dropped(&mut self, paths: &ExternalPaths, _w: &mut Window, cx: &mut Context<Self>) {
        let mut text = String::new();
        for path in paths.paths().iter().take(20) {
            let Ok(meta) = std::fs::metadata(path) else {
                continue;
            };
            if meta.len() <= 2 * 1024 * 1024
                && let Ok(content) = std::fs::read_to_string(path)
            {
                text.push_str(&content);
                text.push('\n');
            }
        }
        let links = queue::extract(&text);
        if links.is_empty() {
            self.message = "Suelta enlaces o archivos de texto con enlaces.".into();
        } else if self.add_draft(links) == 0 {
            self.message = "Esos enlaces ya están en la lista.".into();
        } else {
            self.message.clear();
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
                } else if self.media[i].catalog.has_photo() {
                    self.media[i].catalog.photo().is_none()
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
        } else if self.catalog.has_photo() {
            self.catalog.photo()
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
                audio: self.audio && !self.catalog.is_gif() && !self.catalog.has_photo(),
                audio_format: self.audio_format,
                quality: self.quality,
            };
            let mut links = vec![self.input.clone()];
            links.extend(self.queue.drain(..));
            self.downloads.enqueue(links, plan, self.prefs.clone());
            self.queue.clear();
            self.queue_open = false;
            self.input.clear();
            self.reset_item(w);
            self.queue_hidden = false;
            cx.notify();
            return;
        }
        if !preview && !self.downloads.reserve_manual() {
            self.message = "Esperando una ranura libre".into();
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
        let key = queue::key(&self.input);
        let cached = preview.then(|| self.cache.get(&key)).flatten();
        let hit = cached.is_some();
        if let Some(items) = cached {
            let _ = tx.try_send(Event::Preview(items));
        } else {
            std::thread::spawn(move || {
                let event = req
                    .run(tx.clone(), source.as_deref())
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
                        if !matches!(e, Event::Progress(_) | Event::Stats(_)) {
                            s.job = None;
                            if !preview {
                                s.downloads.release_manual();
                            }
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
                                if let Some(options) = s.pending_options.take()
                                    && s.media.len() == 1
                                {
                                    if options.audio && s.has_audio && !s.catalog.is_gif() {
                                        s.audio = true;
                                    }
                                    s.audio_format = options.audio_format;
                                    if s.resolutions.contains(&options.quality) {
                                        s.quality = options.quality;
                                    }
                                }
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
                                s.pending_options = None;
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
                                if !cancelled
                                    && let Some(next) = s.included.iter().position(|&yes| yes)
                                {
                                    s.show_media(next, cx);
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
                } else if !self.downloads.is_empty() {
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
                self.downloads.retry(id);
            }
            Action::RemoveJob(id) => {
                self.downloads.remove(id);
                if self.downloads.is_empty() {
                    self.queue_hidden = false;
                }
            }
            Action::MoveJob(id, delta) => {
                self.downloads.move_job(id, delta);
            }
            Action::ClearQueue => {
                self.downloads.clear_finished();
                if self.downloads.is_empty() {
                    self.queue_hidden = false;
                }
            }
            Action::Concurrency(delta) => {
                let next = self.prefs.concurrency as i32 + i32::from(delta);
                self.prefs.concurrency = next.clamp(1, 6) as usize;
                self.persist();
                self.downloads.set_limit(self.prefs.concurrency);
            }
            Action::Input => self.selected = false,
            Action::AddLinks => {
                let text = if self.input.is_empty() {
                    cx.read_from_clipboard()
                        .and_then(|item| item.text())
                        .unwrap_or_default()
                } else {
                    std::mem::take(&mut self.input)
                };
                let links = queue::extract(&text);
                if links.is_empty() {
                    self.message = "Copia primero un enlace público.".into();
                } else {
                    let plan = downloads::Plan {
                        audio: false,
                        audio_format: self.prefs.audio,
                        quality: self.prefs.resolution,
                    };
                    let added =
                        self.downloads
                            .enqueue(VecDeque::from(links), plan, self.prefs.clone());
                    if added == 0 {
                        self.message = "Esos enlaces ya están en la cola.".into();
                    } else {
                        self.message.clear();
                        self.input.clear();
                    }
                }
            }
            Action::Change(key, index) => {
                #[cfg(target_os = "macos")]
                let spanish = self.prefs.spanish;
                self.change(key, index);
                if key == OptionKey::Icon {
                    app_icon::apply(self.prefs.icon);
                }
                if !self.title.is_empty() {
                    self.refresh_choices();
                }
                self.persist();
                #[cfg(target_os = "macos")]
                if spanish != self.prefs.spanish {
                    menus::refresh(cx);
                }
            }
            Action::App(install) => self.check_app(install, cx),
            Action::Update(_) | Action::Tools(_) | Action::Setup | Action::Startup => {
                self.check(a, cx)
            }
            Action::Release => {
                cx.open_url("https://github.com/idsib/Brisa/releases/latest");
            }
            Action::History => self.history = !self.history,
            Action::Erase => {
                self.prefs.history.clear();
                self.history = false;
                self.persist()
            }
            Action::EditLink(i) => {
                if let Some(link) = self.draft.get(i).cloned() {
                    self.editing_link = Some(i);
                    self.batch_edit = false;
                    self.edit_audio = link.options.audio;
                    self.edit_quality = link.options.quality;
                    self.edit_audio_format = link.options.audio_format;
                    self.edit_apply_all = false;
                    self.input = link.url;
                    self.selected = true;
                    self.message.clear();
                    self.nav.focused = Some(Action::Input);
                }
            }
            Action::RemoveLink(i) => {
                if remove_draft_link(&mut self.draft, i) {
                    if self.editing_link == Some(i) {
                        self.editing_link = None;
                        self.edit_apply_all = false;
                        self.input.clear();
                    } else if let Some(editing) = self.editing_link
                        && editing > i
                    {
                        self.editing_link = Some(editing - 1);
                    }
                    if self.draft.is_empty() {
                        self.batch_edit = false;
                    }
                    self.message.clear();
                }
            }
            Action::BatchEdit => {
                if !self.draft.is_empty() {
                    self.batch_edit = true;
                    self.editing_link = None;
                    self.edit_apply_all = true;
                    let options = self.default_draft_options();
                    self.edit_audio = options.audio;
                    self.edit_quality = options.quality;
                    self.edit_audio_format = options.audio_format;
                    self.input.clear();
                    self.selected = false;
                    self.message.clear();
                }
            }
            Action::CancelEdit => {
                self.batch_edit = false;
                self.editing_link = None;
                self.edit_apply_all = false;
                self.input.clear();
                self.message.clear();
            }
            Action::DraftAudio(audio) => self.edit_audio = audio,
            Action::DraftQuality(quality) => self.edit_quality = quality,
            Action::DraftAudioFormat(format) => self.edit_audio_format = format,
            Action::DraftApplyAll(apply) => self.edit_apply_all = apply,
            Action::DownloadDraft => self.download_draft(w, cx),
            Action::Clear => {
                if self.batch_edit || self.editing_link.is_some() {
                    self.batch_edit = false;
                    self.editing_link = None;
                    self.edit_apply_all = false;
                    self.input.clear();
                } else {
                    self.clear(w);
                    self.input.clear();
                    self.draft.clear();
                }
            }
            Action::Primary => {
                if self.batch_edit || self.editing_link.is_some() {
                    self.commit_edit(cx);
                } else if let Some(p) = &self.saved {
                    cx.reveal_path(p);
                } else if !self.title.is_empty() {
                    self.start(w, cx);
                } else if self.input.is_empty() && self.draft.is_empty() {
                    self.paste(w, cx);
                } else {
                    self.download_draft(w, cx);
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
                    Action::Section(preferences::adjacent_section(
                        self.last_section,
                        k.key == "down",
                    )),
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
        if shortcut && k.key == "v" && !self.closing {
            self.paste(w, cx);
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
        let in_queue = !self.downloads.is_empty() && !self.queue_hidden;
        match (shortcut, k.key.as_str()) {
            (true, ",") => self.act(Action::Settings, w, cx),
            (true, "a") => self.selected = true,
            (true, "c") => cx.write_to_clipboard(ClipboardItem::new_string(self.input.clone())),
            (false, "enter") => self.act(
                if in_queue {
                    Action::AddLinks
                } else {
                    Action::Primary
                },
                w,
                cx,
            ),
            (_, "escape") => self.act(Action::Clear, w, cx),
            (cmd, "backspace") => {
                self.nav.focused = Some(Action::Input);
                if cmd || self.selected {
                    self.input.clear()
                } else {
                    self.input.pop();
                }
                if !in_queue {
                    self.clear(w);
                }
            }
            (false, _) => {
                if let Some(c) = &k.key_char
                    && !c.contains(char::is_control)
                {
                    self.nav.focused = Some(Action::Input);
                    if self.selected {
                        self.input.clear()
                    }
                    if !in_queue {
                        self.clear(w);
                    }
                    self.input.push_str(c)
                }
            }
            _ => {}
        }
        cx.notify()
    }
}
mod ui;

fn add_draft_links(draft: &mut Vec<DraftLink>, links: Vec<String>, options: DraftOptions) -> usize {
    let mut added = 0;
    for url in links {
        if replace_draft_link_dedupe(draft, &url) {
            draft.push(DraftLink { url, options });
            added += 1;
        }
    }
    added
}

fn replace_draft_link_dedupe(draft: &[DraftLink], link: &str) -> bool {
    let dedupe = queue::key(link);
    draft.iter().all(|old| queue::key(&old.url) != dedupe)
}

fn replace_draft_link(draft: &mut Vec<DraftLink>, index: usize, input: &str) -> Result<(), String> {
    let Some(link) = queue::extract(input).into_iter().next() else {
        return Err(engine::validate(input)
            .err()
            .unwrap_or("Copia primero un enlace válido.")
            .to_owned());
    };
    if draft
        .iter()
        .enumerate()
        .any(|(i, old)| i != index && queue::key(&old.url) == queue::key(&link))
    {
        return Err("Ese enlace ya está en la lista.".into());
    }
    if index >= draft.len() {
        return Err("Ese enlace ya no está en la lista.".into());
    }
    draft[index].url = link;
    Ok(())
}

fn remove_draft_link(draft: &mut Vec<DraftLink>, index: usize) -> bool {
    if index < draft.len() {
        draft.remove(index);
        true
    } else {
        false
    }
}

fn apply_draft_options(draft: &mut [DraftLink], target: Option<usize>, options: DraftOptions) {
    for (i, item) in draft.iter_mut().enumerate() {
        if target.is_none_or(|index| index == i) {
            item.options = options;
        }
    }
}

fn clamp_draft_options(options: DraftOptions) -> DraftOptions {
    DraftOptions {
        audio: options.audio,
        quality: options.quality.min(LABELS.len() - 1),
        audio_format: options.audio_format.min(AUDIO.len() - 1),
    }
}

fn queue_new_links(
    multiple_links: bool,
    loaded_content: bool,
    downloading: bool,
    queue_visible: bool,
    busy_with_content: bool,
) -> bool {
    multiple_links || loaded_content || downloading || queue_visible || busy_with_content
}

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
                window_background: WindowBackgroundAppearance::Transparent,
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
                        s.downloads.shutdown();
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
                    let downloads = downloads::Manager::new(
                        stored.as_ref().map_or(3, |prefs| prefs.concurrency),
                    );
                    let download_rx = downloads.subscribe();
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
                        queue_scroll: UniformListScrollHandle::new(),
                        thumbnails: Vec::new(),
                        thumbnail_task: None,
                        writes,
                        flushed,
                        queue: VecDeque::new(),
                        queue_open: false,
                        downloads,
                        download_rx,
                        download_thumbs: std::collections::HashMap::new(),
                        thumb_requests: std::collections::HashMap::new(),
                        thumbnail_inflight: 0,
                        queue_hidden: false,
                        link_number: 1,
                        batch: None,
                        focus,
                        input: String::new(),
                        draft: Vec::new(),
                        editing_link: None,
                        batch_edit: false,
                        edit_audio: false,
                        edit_quality: 0,
                        edit_audio_format: 0,
                        edit_apply_all: false,
                        pending_options: None,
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
                        pending_update: None,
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
                    app_icon::apply(brisa.prefs.icon);
                    brisa.listen_downloads(w, cx);
                    brisa.check(Action::Startup, cx);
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
    use super::{
        DraftOptions, add_draft_links, apply_draft_options, progress, queue_new_links,
        remove_draft_link, replace_draft_link,
    };
    use crate::queue;

    #[test]
    fn only_finite_percentages_drive_progress() {
        assert_eq!(progress("12.5%  1 MiB/s"), Some(0.125));
        assert_eq!(progress("101%"), Some(1.));
        assert_eq!(progress("NaN%"), None);
        assert_eq!(progress("Convirtiendo a GIF…"), None);
    }

    #[test]
    fn additional_links_are_queued_without_resetting_loaded_content() {
        assert!(queue_new_links(false, true, false, false, false));
        assert!(queue_new_links(true, false, false, false, false));
        assert!(queue_new_links(false, false, true, false, false));
        assert!(queue_new_links(false, false, false, true, false));
        assert!(queue_new_links(false, false, false, false, true));
        assert!(!queue_new_links(false, false, false, false, false));
    }

    #[test]
    fn staged_draft_handles_paste_drop_edit_remove_and_counter() {
        let mut draft = Vec::new();
        let pasted = "Mira esto https://youtu.be/abc y también https://x.com/NASA/status/123,https://youtu.be/abc";
        let parsed = queue::extract(pasted);
        assert_eq!(parsed.len(), 2);
        let defaults = DraftOptions::default();
        assert_eq!(add_draft_links(&mut draft, parsed, defaults), 2);
        assert_eq!(draft.len(), 2);
        assert_eq!(draft[0].url, "https://youtu.be/abc");
        assert_eq!(draft[1].url, "https://x.com/NASA/status/123");

        assert_eq!(
            add_draft_links(&mut draft, queue::extract("https://youtu.be/abc"), defaults),
            0
        );
        assert_eq!(draft.len(), 2);

        assert!(
            replace_draft_link(&mut draft, 1, "https://www.instagram.com/reel/abc123/").is_ok()
        );
        assert_eq!(draft[1].url, "https://www.instagram.com/reel/abc123/");
        assert!(replace_draft_link(&mut draft, 1, "https://youtu.be/abc").is_err());
        assert!(replace_draft_link(&mut draft, 1, "texto sin enlace").is_err());
        assert_eq!(draft[1].url, "https://www.instagram.com/reel/abc123/");

        assert!(remove_draft_link(&mut draft, 0));
        assert_eq!(draft.len(), 1);
        assert_eq!(draft[0].url, "https://www.instagram.com/reel/abc123/");

        let dropped = "https://music.youtube.com/watch?v=dQw4w9WgXcQ\n";
        assert_eq!(
            add_draft_links(&mut draft, queue::extract(dropped), defaults),
            1
        );
        assert_eq!(draft.len(), 2);
        assert_eq!(queue::platform(&draft[1].url), "YouTube Music");
    }

    #[test]
    fn draft_options_apply_individually_and_in_batch() {
        let mut draft = Vec::new();
        add_draft_links(
            &mut draft,
            vec![
                "https://youtu.be/abc".into(),
                "https://x.com/NASA/status/123".into(),
                "https://music.youtube.com/watch?v=dQw4w9WgXcQ".into(),
            ],
            DraftOptions::default(),
        );
        let individual = DraftOptions {
            audio: true,
            quality: 3,
            audio_format: 2,
        };
        apply_draft_options(&mut draft, Some(1), individual);
        assert_eq!(draft[0].options, DraftOptions::default());
        assert_eq!(draft[1].options, individual);
        assert_eq!(draft[2].options, DraftOptions::default());

        let batch = DraftOptions {
            audio: false,
            quality: 5,
            audio_format: 3,
        };
        apply_draft_options(&mut draft, None, batch);
        assert!(draft.iter().all(|item| item.options == batch));
    }
}
