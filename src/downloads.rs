use crate::engine::{DownloadProgress, Event, Media, Request};
use crate::formats::Selection;
use crate::settings::Settings;
use crate::thumbnail;
use async_channel::Sender;
use gpui::RenderImage;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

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
    Done,
    Failed,
    Cancelled,
}

impl Status {
    pub fn terminal(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }
}

pub struct Job {
    pub id: u64,
    pub token: u64,
    pub url: String,
    pub title: String,
    pub info: String,
    pub thumbnail: Option<Arc<RenderImage>>,
    pub thumb_url: Option<String>,
    pub status: Status,
    pub progress: DownloadProgress,
    pub path: Option<PathBuf>,
    pub error: Option<String>,
    pub plan: Plan,
    cancel: Arc<AtomicBool>,
}

impl Job {
    pub fn cancelling(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
}

pub struct Queue {
    pub jobs: Vec<Job>,
    next_id: u64,
    next_token: u64,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            jobs: Vec::new(),
            next_id: 0,
            next_token: 0,
        }
    }
}

pub struct Start {
    pub id: u64,
    pub token: u64,
    pub url: String,
    pub plan: Plan,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct QueueEvent {
    pub id: u64,
    pub token: u64,
    pub kind: Kind,
}

#[derive(Clone)]
pub enum Kind {
    Metadata {
        title: String,
        info: String,
        thumbnail: Option<String>,
    },
    Progress(DownloadProgress),
    Stage(String),
    Done(PathBuf),
    Failed(String),
    Cancelled,
}

impl Queue {
    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    pub fn enqueue(&mut self, links: impl IntoIterator<Item = String>, plan: Plan) -> Vec<u64> {
        let mut ids = Vec::new();
        for url in links {
            let id = self.next_id;
            self.next_id += 1;
            self.next_token += 1;
            let token = self.next_token;
            ids.push(id);
            self.jobs.push(Job {
                id,
                token,
                url,
                title: String::new(),
                info: String::new(),
                thumbnail: None,
                thumb_url: None,
                status: Status::Queued,
                progress: DownloadProgress::default(),
                path: None,
                error: None,
                plan,
                cancel: Arc::new(AtomicBool::new(false)),
            });
        }
        ids
    }

    pub fn find_mut(&mut self, id: u64, token: u64) -> Option<&mut Job> {
        self.jobs
            .iter_mut()
            .find(|job| job.id == id && job.token == token)
    }

    pub fn next_queued(&mut self) -> Option<Start> {
        let job = self
            .jobs
            .iter_mut()
            .find(|job| job.status == Status::Queued)?;
        job.status = Status::Inspecting;
        Some(Start {
            id: job.id,
            token: job.token,
            url: job.url.clone(),
            plan: job.plan,
            cancel: job.cancel.clone(),
        })
    }

    pub fn active(&self) -> usize {
        self.jobs
            .iter()
            .filter(|job| !job.status.terminal() && job.status != Status::Queued)
            .count()
    }

    pub fn queued(&self) -> usize {
        self.jobs
            .iter()
            .filter(|job| job.status == Status::Queued)
            .count()
    }

    pub fn overall(&self) -> (f32, u8, usize, usize) {
        let total = self.jobs.len();
        if total == 0 {
            return (0., 0, 0, 0);
        }
        let completed = self
            .jobs
            .iter()
            .filter(|job| job.status == Status::Done)
            .count();
        let progress = self
            .jobs
            .iter()
            .map(|job| {
                if job.status == Status::Done {
                    1.
                } else if job.status == Status::Failed || job.status == Status::Cancelled {
                    0.
                } else {
                    job.progress.fraction
                }
            })
            .sum::<f32>()
            / total as f32;
        (progress, (progress * 100.).round() as u8, completed, total)
    }

    pub fn cancel(&mut self, id: u64) {
        if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
            job.cancel.store(true, Ordering::Release);
            if job.status == Status::Queued {
                job.status = Status::Cancelled;
            }
        }
    }

    pub fn retry(&mut self, id: u64) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else {
            return false;
        };
        if !matches!(job.status, Status::Failed | Status::Cancelled) {
            return false;
        }
        self.next_token += 1;
        job.token = self.next_token;
        job.status = Status::Queued;
        job.progress = DownloadProgress::default();
        job.error = None;
        job.path = None;
        job.cancel = Arc::new(AtomicBool::new(false));
        true
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(index) = self.jobs.iter().position(|job| job.id == id) {
            let job = self.jobs.remove(index);
            job.cancel.store(true, Ordering::Release);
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

fn emit(tx: &Sender<QueueEvent>, id: u64, token: u64, kind: Kind) {
    let _ = tx.try_send(QueueEvent { id, token, kind });
}

fn worker(bin: PathBuf, start: Start, prefs: Settings, tx: Sender<QueueEvent>) {
    let id = start.id;
    let token = start.token;
    let cancel = start.cancel;
    let preview = Request {
        url: start.url.clone(),
        prefs: prefs.clone(),
        preview: true,
        audio: false,
        selection: None,
        cancel: cancel.clone(),
    };
    let (ignored, _) = async_channel::bounded(1);
    let result = preview.run(&bin, ignored, None);
    if cancel.load(Ordering::Acquire) {
        emit(&tx, id, token, Kind::Cancelled);
        return;
    }
    let media = match result {
        Ok(Event::Preview(items)) => match items.first().cloned() {
            Some(media) => media,
            None => {
                emit(
                    &tx,
                    id,
                    token,
                    Kind::Failed("No hay pistas disponibles.".into()),
                );
                return;
            }
        },
        Ok(_) => {
            emit(
                &tx,
                id,
                token,
                Kind::Failed("Vista previa no disponible.".into()),
            );
            return;
        }
        Err(error) => {
            emit(&tx, id, token, Kind::Failed(error));
            return;
        }
    };
    emit(
        &tx,
        id,
        token,
        Kind::Metadata {
            title: media.title.clone(),
            info: media.info.clone(),
            thumbnail: media.thumbnail.clone(),
        },
    );
    let Some((selection, audio)) = select(&media, &prefs, start.plan) else {
        emit(
            &tx,
            id,
            token,
            Kind::Failed("Sin pista compatible. Cambia el formato en Ajustes.".into()),
        );
        return;
    };
    let request = Request {
        url: start.url.clone(),
        prefs: Settings {
            audio: start.plan.audio_format,
            ..prefs
        },
        preview: false,
        audio,
        selection: Some(selection),
        cancel: cancel.clone(),
    };
    let (events, received) = async_channel::unbounded::<Event>();
    let forward = tx.clone();
    let forwarder = thread::spawn(move || {
        while let Ok(event) = received.recv_blocking() {
            match event {
                Event::Stats(progress) => {
                    emit(&forward, id, token, Kind::Progress(progress));
                }
                Event::Progress(message) => {
                    if message.starts_with("Finalizando") || message.starts_with("Convirtiendo") {
                        emit(&forward, id, token, Kind::Stage(message));
                    }
                }
                _ => {}
            }
        }
    });
    let result = request.run(&bin, events, media.source.as_deref());
    let _ = forwarder.join();
    if cancel.load(Ordering::Acquire)
        || result.as_ref().err().map(String::as_str) == Some("Cancelado.")
    {
        emit(&tx, id, token, Kind::Cancelled);
        return;
    }
    match result {
        Ok(Event::Saved(path)) => emit(&tx, id, token, Kind::Done(path)),
        Ok(_) => emit(
            &tx,
            id,
            token,
            Kind::Failed("No se encontró el archivo final.".into()),
        ),
        Err(error) => emit(&tx, id, token, Kind::Failed(error)),
    }
}

pub fn spawn(bin: PathBuf, start: Start, prefs: Settings, tx: Sender<QueueEvent>) {
    thread::spawn(move || worker(bin, start, prefs, tx));
}

pub fn fetch_thumbnail(url: &str) -> Option<Arc<RenderImage>> {
    thumbnail::fetch(url)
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

    #[test]
    fn queue_preserves_order_and_reports_global_progress() {
        let mut queue = Queue::default();
        let ids = queue.enqueue(["one".into(), "two".into()], plan());
        assert_eq!(ids, [0, 1]);
        let (fraction, percent, done, total) = queue.overall();
        assert_eq!((fraction, percent, done, total), (0., 0, 0, 2));
        let first = queue.next_queued().unwrap();
        assert_eq!(first.id, 0);
        assert_eq!(queue.active(), 1);
        let job = queue.find_mut(first.id, first.token).unwrap();
        job.progress.fraction = 0.5;
        job.progress.percent = 50;
        assert_eq!(queue.overall().1, 25);
        let job = queue.find_mut(first.id, first.token).unwrap();
        job.status = Status::Failed;
        job.error = Some("network".into());
        assert_eq!(queue.active(), 0);
        assert!(queue.retry(first.id));
        assert_eq!(queue.jobs[0].status, Status::Queued);
        assert_ne!(queue.jobs[0].token, first.token);
        assert!(queue.find_mut(first.id, first.token).is_none());
    }

    #[test]
    fn cancellation_and_removal_release_the_worker_flag() {
        let mut queue = Queue::default();
        let ids = queue.enqueue(["one".into(), "two".into()], plan());
        queue.cancel(ids[0]);
        assert_eq!(queue.jobs[0].status, Status::Cancelled);
        assert!(queue.jobs[0].cancelling());
        queue.remove(ids[1]);
        assert_eq!(queue.jobs.len(), 1);
        assert!(queue.jobs[0].cancelling());
    }
}
