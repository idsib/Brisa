use crate::engine::{DownloadProgress, Event, Media, Request, Session};
use crate::formats::Selection;
use crate::settings::Settings;
use async_channel::{Receiver, Sender};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub audio: bool,
    pub audio_format: usize,
    pub quality: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Queued,
    Inspecting,
    Downloading,
    Processing,
    Verifying,
    Done,
    Failed,
    Cancelled,
}

impl Status {
    pub fn terminal(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }
}

#[derive(Clone)]
pub struct JobView {
    pub id: u64,
    pub token: u64,
    pub url: String,
    pub title: String,
    pub info: String,
    pub thumb_url: Option<String>,
    pub status: Status,
    pub progress: DownloadProgress,
    pub path: Option<PathBuf>,
    pub error: Option<String>,
    pub plan: Plan,
    pub cancelling: bool,
}

pub enum Signal {
    Structural,
    Progress,
    Saved { title: String, path: PathBuf },
}

struct Job {
    view: JobView,
    key: String,
    prefs: Arc<Settings>,
    cancel: Arc<AtomicBool>,
}

struct Inner {
    jobs: Vec<Job>,
    next_id: u64,
    next_token: u64,
    limit: usize,
    running: usize,
    manual: bool,
    ready: bool,
    shutdown: bool,
    last_progress: Instant,
}

struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
    signals: Sender<Signal>,
}

struct Start {
    id: u64,
    token: u64,
    url: String,
    plan: Plan,
    prefs: Arc<Settings>,
    cancel: Arc<AtomicBool>,
}

fn starts(inner: &mut Inner) -> Vec<Start> {
    let mut ready = Vec::new();
    if !inner.ready || inner.shutdown {
        return ready;
    }
    while inner.running + usize::from(inner.manual) < inner.limit {
        let Some(index) = inner
            .jobs
            .iter()
            .position(|job| job.view.status == Status::Queued)
        else {
            break;
        };
        let job = &mut inner.jobs[index];
        job.view.status = Status::Inspecting;
        job.view.progress = DownloadProgress::default();
        ready.push(Start {
            id: job.view.id,
            token: job.view.token,
            url: job.view.url.clone(),
            plan: job.view.plan,
            prefs: job.prefs.clone(),
            cancel: job.cancel.clone(),
        });
        inner.running += 1;
    }
    ready
}

fn scheduler(shared: Arc<Shared>) {
    let mut inner = shared.inner.lock().unwrap();
    loop {
        let ready = starts(&mut inner);
        if !ready.is_empty() {
            let _ = shared.signals.try_send(Signal::Structural);
            for start in ready {
                let (id, token) = (start.id, start.token);
                let running = shared.clone();
                let spawned = thread::Builder::new()
                    .name(format!("brisa-job-{id}"))
                    .spawn(move || worker(running, start));
                if spawned.is_err() {
                    inner.running = inner.running.saturating_sub(1);
                    if let Some(job) = inner
                        .jobs
                        .iter_mut()
                        .find(|job| job.view.id == id && job.view.token == token)
                    {
                        job.view.status = Status::Failed;
                        job.view.error = Some("No se pudo iniciar la descarga.".into());
                    }
                    let _ = shared.signals.try_send(Signal::Structural);
                }
            }
        }
        if inner.shutdown {
            break;
        }
        inner = shared.wake.wait(inner).unwrap();
    }
}

pub struct Manager {
    shared: Arc<Shared>,
    signals: Receiver<Signal>,
    scheduler: Option<thread::JoinHandle<()>>,
}

impl Manager {
    pub fn new(limit: usize) -> Self {
        let (tx, rx) = async_channel::unbounded();
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                jobs: Vec::new(),
                next_id: 0,
                next_token: 0,
                limit: limit.clamp(1, 6),
                running: 0,
                manual: false,
                ready: false,
                shutdown: false,
                last_progress: Instant::now() - PROGRESS_INTERVAL,
            }),
            wake: Condvar::new(),
            signals: tx,
        });
        let scheduler = Some({
            let shared = shared.clone();
            thread::Builder::new()
                .name("brisa-scheduler".into())
                .spawn(move || scheduler(shared))
                .expect("scheduler")
        });
        Self {
            shared,
            signals: rx,
            scheduler,
        }
    }

    #[cfg(test)]
    fn bare(limit: usize) -> Self {
        let (tx, rx) = async_channel::unbounded();
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                jobs: Vec::new(),
                next_id: 0,
                next_token: 0,
                limit,
                running: 0,
                manual: false,
                ready: true,
                shutdown: false,
                last_progress: Instant::now() - PROGRESS_INTERVAL,
            }),
            wake: Condvar::new(),
            signals: tx,
        });
        Self {
            shared,
            signals: rx,
            scheduler: None,
        }
    }

    pub fn subscribe(&self) -> Receiver<Signal> {
        self.signals.clone()
    }

    pub fn rows(&self, range: std::ops::Range<usize>) -> Vec<JobView> {
        let inner = self.shared.inner.lock().unwrap();
        inner.jobs[range.start.min(inner.jobs.len())..range.end.min(inner.jobs.len())]
            .iter()
            .map(|job| {
                let mut view = job.view.clone();
                view.cancelling = !view.status.terminal() && job.cancel.load(Ordering::Acquire);
                view
            })
            .collect()
    }

    pub fn active(&self) -> usize {
        self.shared.inner.lock().unwrap().running
    }

    pub fn reserve_manual(&self) -> bool {
        let mut inner = self.shared.inner.lock().unwrap();
        if inner.running >= inner.limit || inner.manual {
            return false;
        }
        inner.manual = true;
        true
    }

    pub fn release_manual(&self) {
        self.shared.inner.lock().unwrap().manual = false;
        self.shared.wake.notify_one();
    }

    pub fn overall(&self) -> (f32, u8, usize, usize) {
        let inner = self.shared.inner.lock().unwrap();
        let total = inner.jobs.len();
        let mut done = 0;
        let mut sum = 0.;
        for job in &inner.jobs {
            match job.view.status {
                Status::Done => {
                    done += 1;
                    sum += 1.;
                }
                Status::Failed | Status::Cancelled => {}
                _ => sum += job.view.progress.fraction,
            }
        }
        let fraction = sum / total.max(1) as f32;
        (fraction, (fraction * 100.).round() as u8, done, total)
    }

    pub fn set_ready(&self, ready: bool) {
        self.shared.inner.lock().unwrap().ready = ready;
        self.shared.wake.notify_one();
    }

    pub fn is_empty(&self) -> bool {
        self.shared.inner.lock().unwrap().jobs.is_empty()
    }

    pub fn len(&self) -> usize {
        self.shared.inner.lock().unwrap().jobs.len()
    }

    pub fn enqueue(
        &self,
        links: impl IntoIterator<Item = String>,
        plan: Plan,
        prefs: Settings,
    ) -> usize {
        let mut inner = self.shared.inner.lock().unwrap();
        let mut seen: HashSet<String> = inner
            .jobs
            .iter()
            .filter(|job| !job.view.status.terminal())
            .map(|job| job.key.clone())
            .collect();
        let prefs = Arc::new(prefs);
        let mut added = 0;
        for url in links {
            let key = crate::queue::key(&url);
            if crate::engine::validate(&url).is_err() || !seen.insert(key.clone()) {
                continue;
            }
            let id = inner.next_id;
            inner.next_id += 1;
            inner.next_token += 1;
            let token = inner.next_token;
            inner.jobs.push(Job {
                key,
                view: JobView {
                    id,
                    token,
                    url,
                    title: String::new(),
                    info: String::new(),
                    thumb_url: None,
                    status: Status::Queued,
                    progress: DownloadProgress::default(),
                    path: None,
                    error: None,
                    plan,
                    cancelling: false,
                },
                prefs: prefs.clone(),
                cancel: Arc::new(AtomicBool::new(false)),
            });
            added += 1;
        }
        drop(inner);
        if added > 0 {
            self.shared.wake.notify_all();
            let _ = self.shared.signals.try_send(Signal::Structural);
        }
        added
    }

    pub fn cancel(&self, id: u64) {
        let mut inner = self.shared.inner.lock().unwrap();
        let mut changed = false;
        if let Some(job) = inner.jobs.iter_mut().find(|job| job.view.id == id)
            && !job.view.status.terminal()
        {
            job.cancel.store(true, Ordering::Release);
            changed = true;
            if job.view.status == Status::Queued {
                job.view.status = Status::Cancelled;
            }
        }
        drop(inner);
        if changed {
            self.shared.wake.notify_all();
            let _ = self.shared.signals.try_send(Signal::Structural);
        }
    }

    pub fn retry(&self, id: u64) -> bool {
        let mut inner = self.shared.inner.lock().unwrap();
        let Some(index) = inner.jobs.iter().position(|job| job.view.id == id) else {
            return false;
        };
        if !matches!(
            inner.jobs[index].view.status,
            Status::Failed | Status::Cancelled
        ) || inner
            .jobs
            .iter()
            .any(|job| !job.view.status.terminal() && job.key == inner.jobs[index].key)
        {
            return false;
        }
        inner.next_token += 1;
        let token = inner.next_token;
        let job = &mut inner.jobs[index];
        job.view.token = token;
        job.view.status = Status::Queued;
        job.view.progress = DownloadProgress::default();
        job.view.error = None;
        job.view.path = None;
        job.cancel = Arc::new(AtomicBool::new(false));
        drop(inner);
        self.shared.wake.notify_all();
        let _ = self.shared.signals.try_send(Signal::Structural);
        true
    }

    pub fn remove(&self, id: u64) {
        let mut inner = self.shared.inner.lock().unwrap();
        if let Some(index) = inner.jobs.iter().position(|job| {
            job.view.id == id && (job.view.status.terminal() || job.view.status == Status::Queued)
        }) {
            inner.jobs.remove(index);
        }
        drop(inner);
        self.shared.wake.notify_all();
        let _ = self.shared.signals.try_send(Signal::Structural);
    }

    pub fn clear_finished(&self) {
        let mut inner = self.shared.inner.lock().unwrap();
        let before = inner.jobs.len();
        inner.jobs.retain(|job| !job.view.status.terminal());
        let changed = inner.jobs.len() != before;
        drop(inner);
        if changed {
            let _ = self.shared.signals.try_send(Signal::Structural);
        }
    }

    pub fn move_job(&self, id: u64, direction: i8) -> bool {
        if direction == 0 {
            return false;
        }
        let mut inner = self.shared.inner.lock().unwrap();
        let Some(position) = inner
            .jobs
            .iter()
            .position(|job| job.view.id == id && job.view.status == Status::Queued)
        else {
            return false;
        };
        let target = if direction < 0 {
            (0..position)
                .rev()
                .find(|&index| inner.jobs[index].view.status == Status::Queued)
        } else {
            (position + 1..inner.jobs.len())
                .find(|&index| inner.jobs[index].view.status == Status::Queued)
        };
        let Some(target) = target else {
            return false;
        };
        inner.jobs.swap(position, target);
        drop(inner);
        self.shared.wake.notify_all();
        let _ = self.shared.signals.try_send(Signal::Structural);
        true
    }

    pub fn set_limit(&self, limit: usize) {
        let mut inner = self.shared.inner.lock().unwrap();
        let limit = limit.clamp(1, 6);
        if inner.limit == limit {
            return;
        }
        inner.limit = limit;
        drop(inner);
        self.shared.wake.notify_all();
        let _ = self.shared.signals.try_send(Signal::Structural);
    }

    pub fn shutdown(&self) {
        let mut inner = self.shared.inner.lock().unwrap();
        inner.shutdown = true;
        for job in &inner.jobs {
            job.cancel.store(true, Ordering::Release);
        }
        self.shared.wake.notify_all();
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.scheduler.is_some() && inner.running > 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let (guard, _) = self.shared.wake.wait_timeout(inner, left).unwrap();
            inner = guard;
        }
        drop(inner);
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.shutdown();
        if let Some(handle) = self.scheduler.take() {
            let _ = handle.join();
        }
    }
}

fn select(media: &Media, prefs: &Settings, plan: Plan) -> Option<(Selection, bool)> {
    let video = if media.is_gif() {
        media.catalog.video(prefs, 0)
    } else {
        media.catalog.video(prefs, plan.quality)
    };
    let audio = media.catalog.audio(prefs);
    if media.is_gif() {
        video.map(|selection| (selection, false))
    } else if plan.audio {
        audio
            .map(|selection| (selection, true))
            .or_else(|| video.map(|selection| (selection, false)))
    } else {
        video
            .map(|selection| (selection, false))
            .or_else(|| audio.map(|selection| (selection, true)))
    }
}

fn update(shared: &Shared, id: u64, token: u64, f: impl FnOnce(&mut JobView)) -> bool {
    let mut inner = shared.inner.lock().unwrap();
    let Some(job) = inner
        .jobs
        .iter_mut()
        .find(|job| job.view.id == id && job.view.token == token)
    else {
        return false;
    };
    f(&mut job.view);
    true
}

fn worker(shared: Arc<Shared>, start: Start) {
    let result = execute(&shared, &start);
    let size = result
        .as_ref()
        .ok()
        .and_then(|path| path.metadata().ok())
        .map(|meta| crate::engine::format_size(meta.len() as f64));
    let mut saved = None;
    let mut inner = shared.inner.lock().unwrap();
    inner.running = inner.running.saturating_sub(1);
    if let Some(job) = inner
        .jobs
        .iter_mut()
        .find(|job| job.view.id == start.id && job.view.token == start.token)
    {
        match &result {
            Ok(path) => {
                job.view.status = Status::Done;
                job.view.path = Some(path.clone());
                job.view.error = None;
                job.view.progress.fraction = 1.;
                job.view.progress.percent = 100;
                job.view.progress.speed = "—".into();
                job.view.progress.eta = "—".into();
                if let Some(size) = size {
                    job.view.progress.size = size;
                }
                saved = Some((job.view.title.clone(), path.clone()));
            }
            Err(error) if start.cancel.load(Ordering::Acquire) || error == "Cancelado." => {
                job.view.status = Status::Cancelled;
            }
            Err(error) => {
                job.view.status = Status::Failed;
                job.view.error = Some(error.clone());
            }
        }
    }
    drop(inner);
    shared.wake.notify_all();
    let _ = shared.signals.try_send(Signal::Structural);
    if let Some((title, path)) = saved {
        let _ = shared.signals.try_send(Signal::Saved { title, path });
    }
}

fn execute(shared: &Arc<Shared>, start: &Start) -> Result<PathBuf, String> {
    if start.cancel.load(Ordering::Acquire) {
        return Err("Cancelado.".into());
    }
    let session = Session::open()?;
    let preview = Request {
        url: start.url.clone(),
        prefs: (*start.prefs).clone(),
        preview: true,
        audio: false,
        selection: None,
        cancel: start.cancel.clone(),
    };
    let (ignored, _) = async_channel::bounded(1);
    let result = preview.run_in(&session, ignored, None);
    if start.cancel.load(Ordering::Acquire) {
        return Err("Cancelado.".into());
    }
    let items = match result {
        Ok(Event::Preview(items)) if !items.is_empty() => items,
        Ok(_) => return Err("Vista previa no disponible.".into()),
        Err(error) => return Err(error),
    };
    let media = &items[0];
    if !update(shared, start.id, start.token, |view| {
        view.title.clone_from(&media.title);
        view.info.clone_from(&media.info);
        view.thumb_url.clone_from(&media.thumbnail);
        view.status = Status::Downloading;
    }) {
        return Err("Cancelado.".into());
    }
    let _ = shared.signals.try_send(Signal::Structural);
    let mut saved = None;
    for (index, media) in items.iter().enumerate() {
        saved = Some(transfer(
            shared,
            start,
            media,
            index,
            items.len(),
            &session,
        )?);
    }
    saved.ok_or_else(|| "No se encontró el archivo final.".into())
}

fn transfer(
    shared: &Arc<Shared>,
    start: &Start,
    media: &Media,
    index: usize,
    count: usize,
    session: &Session,
) -> Result<PathBuf, String> {
    let Some((selection, audio)) = select(media, &start.prefs, start.plan) else {
        return Err("Sin pista compatible. Cambia el formato en Ajustes.".into());
    };
    let request = Request {
        url: start.url.clone(),
        prefs: Settings {
            audio: start.plan.audio_format,
            ..(*start.prefs).clone()
        },
        preview: false,
        audio,
        selection: Some(selection),
        cancel: start.cancel.clone(),
    };
    let (events, received) = async_channel::bounded::<Event>(32);
    let forward = shared.clone();
    let id = start.id;
    let token = start.token;
    let forwarder = thread::spawn(move || {
        while let Ok(event) = received.recv_blocking() {
            match event {
                Event::Stats(mut progress) => {
                    progress.fraction = (index as f32 + progress.fraction) / count as f32;
                    progress.percent = (progress.fraction * 100.).round() as u8;
                    let mut inner = forward.inner.lock().unwrap();
                    if let Some(job) = inner
                        .jobs
                        .iter_mut()
                        .find(|job| job.view.id == id && job.view.token == token)
                        && job.view.progress != progress
                    {
                        job.view.progress = progress;
                        job.view.status = Status::Downloading;
                    }
                    let now = inner.last_progress.elapsed() >= PROGRESS_INTERVAL;
                    if now {
                        inner.last_progress = Instant::now();
                    }
                    drop(inner);
                    if now {
                        let _ = forward.signals.try_send(Signal::Progress);
                    }
                }
                Event::Progress(message)
                    if message.starts_with("Finalizando")
                        || message.starts_with("Convirtiendo")
                        || message.starts_with("Verificando") =>
                {
                    let status = if message.starts_with("Verificando") {
                        Status::Verifying
                    } else {
                        Status::Processing
                    };
                    let mut inner = forward.inner.lock().unwrap();
                    if let Some(job) = inner
                        .jobs
                        .iter_mut()
                        .find(|job| job.view.id == id && job.view.token == token)
                        && job.view.status != status
                    {
                        job.view.status = status;
                        job.view.progress.fraction = (index + 1) as f32 / count as f32;
                        job.view.progress.percent =
                            (job.view.progress.fraction * 100.).round() as u8;
                        job.view.progress.speed = message;
                        job.view.progress.eta = "—".into();
                    }
                    drop(inner);
                    let _ = forward.signals.try_send(Signal::Structural);
                }
                _ => {}
            }
        }
    });
    let result = request.run_in(session, events, media.source.as_deref());
    let _ = forwarder.join();
    match result {
        Ok(Event::Saved(path)) => Ok(path),
        Ok(_) => Err("No se encontró el archivo final.".into()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            audio: false,
            audio_format: 0,
            quality: 0,
        }
    }

    fn prefs() -> Settings {
        Settings::default()
    }

    fn links<const N: usize>(ids: [&str; N]) -> [String; N] {
        ids.map(|id| format!("https://youtu.be/{id}"))
    }

    #[test]
    fn enqueue_dedupes_and_overall_progress_is_stable() {
        let manager = Manager::bare(3);
        let added = manager.enqueue(links(["one", "two", "one"]), plan(), prefs());
        assert_eq!(added, 2);
        assert_eq!(manager.len(), 2);
        let (fraction, percent, done, total) = manager.overall();
        assert_eq!((fraction, percent, done, total), (0., 0, 0, 2));
        assert_eq!(manager.active(), 0);
        assert_eq!(
            manager.enqueue(
                ["https://youtube.com/watch?v=one&t=10".into()],
                plan(),
                prefs()
            ),
            0
        );
    }

    #[test]
    fn scheduler_respects_limit_and_refills_a_freed_slot() {
        let manager = Manager::bare(2);
        manager.enqueue(links(["one", "two", "three"]), plan(), prefs());
        let mut inner = manager.shared.inner.lock().unwrap();
        let first = starts(&mut inner);
        assert_eq!(first.len(), 2);
        assert_eq!(inner.running, 2);
        assert!(starts(&mut inner).is_empty());
        assert_eq!(inner.jobs[0].view.status, Status::Inspecting);
        assert_eq!(inner.jobs[2].view.status, Status::Queued);
        inner.running -= 1;
        let next = starts(&mut inner);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].id, first[0].id + 2);
        assert_eq!(inner.running, 2);
    }

    #[test]
    fn pending_jobs_reorder_without_moving_active_ones() {
        let manager = Manager::bare(1);
        manager.enqueue(links(["one", "two", "three", "four"]), plan(), prefs());
        let mut inner = manager.shared.inner.lock().unwrap();
        let first = starts(&mut inner);
        assert_eq!(first[0].id, 0);
        drop(inner);
        assert!(manager.move_job(3, -1));
        let order: Vec<u64> = manager.rows(0..4).iter().map(|job| job.id).collect();
        assert_eq!(order, [0, 1, 3, 2]);
        assert!(!manager.move_job(1, -1));
        assert!(!manager.move_job(0, 1));
        assert!(!manager.move_job(2, 1));
        assert!(manager.move_job(2, -1));
        let order: Vec<u64> = manager.rows(0..4).iter().map(|job| job.id).collect();
        assert_eq!(order, [0, 1, 2, 3]);
    }

    #[test]
    fn cancel_and_retry_rotate_tokens_and_keep_errors_isolated() {
        let manager = Manager::bare(1);
        manager.enqueue(links(["one", "two"]), plan(), prefs());
        manager.cancel(0);
        assert_eq!(manager.rows(0..1)[0].status, Status::Cancelled);
        assert!(!manager.rows(0..1)[0].cancelling);
        let old = manager.rows(0..1)[0].token;
        assert!(manager.retry(0));
        let jobs = manager.rows(0..2);
        assert_eq!(jobs[0].status, Status::Queued);
        assert_ne!(jobs[0].token, old);
        assert!(!jobs[0].cancelling);
        assert_eq!(jobs[1].status, Status::Queued);
        manager.remove(1);
        assert_eq!(manager.len(), 1);
        assert!(!manager.retry(1));
    }

    #[test]
    fn cancelling_keeps_slot_until_the_worker_stops_and_clearing_keeps_active_jobs() {
        let manager = Manager::bare(2);
        manager.enqueue(links(["one", "two"]), plan(), prefs());
        let mut inner = manager.shared.inner.lock().unwrap();
        starts(&mut inner);
        inner.jobs[0].view.status = Status::Done;
        inner.jobs[0].view.path = Some(PathBuf::from("a.mp4"));
        inner.jobs[1].view.status = Status::Downloading;
        drop(inner);
        manager.clear_finished();
        assert_eq!(manager.len(), 1);
        assert_eq!(manager.rows(0..1)[0].id, 1);
        let flag = manager.shared.inner.lock().unwrap().jobs[0].cancel.clone();
        manager.remove(1);
        assert!(!manager.is_empty());
        assert!(!manager.reserve_manual());
        manager.cancel(1);
        assert!(flag.load(Ordering::Acquire));
        assert!(manager.rows(0..1)[0].cancelling);
    }
}
