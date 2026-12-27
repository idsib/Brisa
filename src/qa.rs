use super::*;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};
static RENDERS: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static QUEUE_CLIPBOARD: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub fn queue_clipboard() -> Option<String> {
    QUEUE_CLIPBOARD.take()
}

fn paste_batch(view: &mut Brisa, links: &[String], w: &mut Window, cx: &mut Context<Brisa>) {
    QUEUE_CLIPBOARD.set(Some(links.join("\n")));
    #[cfg(target_os = "macos")]
    w.dispatch_action(Box::new(menus::Paste), cx);
    #[cfg(not(target_os = "macos"))]
    view.key(
        &KeyDownEvent {
            keystroke: Keystroke::parse("ctrl-v").unwrap(),
            is_held: false,
        },
        w,
        cx,
    );
    #[cfg(target_os = "macos")]
    let _ = view;
}
pub fn count_render() {
    RENDERS.fetch_add(1, Ordering::Relaxed);
}
pub fn check(w: &mut Window, cx: &mut Context<Brisa>) {
    if std::env::var_os("BRISA_QA_QUEUE").is_some() {
        check_queue(w, cx);
        return;
    }
    if let Ok(link) = std::env::var("BRISA_QA_PREVIEW") {
        check_preview(link, w, cx);
        return;
    }
    cx.spawn_in(w, async move |view, cx| {
        cx.background_executor().timer(Duration::from_secs(2)).await;
        let mut step = 0;
        let mut last = Instant::now();
        let mut max = Duration::ZERO;
        let mut previous = String::new();
        let mut retry = true;
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let tick = last.elapsed();
            last = Instant::now();
            max = max.max(tick);
            let key = view
                .update_in(cx, |s, w, cx| {
                    if previous != s.message {
                        eprintln!("{}: {} {:?}", step, s.message, w.bounds());
                        previous = s.message.clone()
                    }
                    match step {
                        0 => {
                            s.input = "https://example.org".into();
                            step = 1;
                            Some("enter")
                        }
                        1 => {
                            assert!(s.message.starts_with("Pega"));
                            s.input = "https://www.youtube.com/watch?v=aqz-KE-bpKQ".into();
                            s.prefs.folder = std::env::current_dir().unwrap().join("qa-output");
                            step = 2;
                            Some("enter")
                        }
                        2 | 3 | 5
                            if s.job.is_none()
                                && !s.message.is_empty()
                                && s.saved.is_none()
                                && retry =>
                        {
                            retry = false;
                            Some("enter")
                        }
                        2 | 3 | 5
                            if s.job.is_none() && s.saved.is_none() && !s.message.is_empty() =>
                        {
                            eprintln!("QA bloqueada: {}", s.message);
                            cx.quit();
                            None
                        }
                        2 if s.job.is_none() => {
                            assert!(!s.title.is_empty());
                            eprintln!("{} · {}", s.title, s.info);
                            if std::env::var_os("QA_MP3").is_some() {
                                s.act(Action::Audio, w, cx);
                                s.act(Action::Quality(1), w, cx);
                            } else {
                                s.act(Action::Quality(3), w, cx);
                            }
                            step = 3;
                            Some("enter")
                        }
                        3 if s.message.contains('%') => {
                            step = 4;
                            Some("escape")
                        }
                        4 if s.job.is_none() => {
                            assert_eq!(s.message, "Cancelado.");
                            step = 5;
                            Some("enter")
                        }
                        5 if s.job.is_none() => {
                            assert!(s.saved.is_some());
                            eprintln!("QA OK: máximo intervalo {max:?}");
                            cx.quit();
                            None
                        }
                        _ => None,
                    }
                })
                .unwrap();
            if let Some(k) = key {
                view.update_in(cx, |s, w, cx| {
                    s.key(
                        &KeyDownEvent {
                            keystroke: Keystroke::parse(k).unwrap(),
                            is_held: false,
                        },
                        w,
                        cx,
                    )
                })
                .unwrap();
            }
        }
    })
    .detach();
}

fn check_preview(link: String, w: &mut Window, cx: &mut Context<Brisa>) {
    let hold = std::env::var("BRISA_QA_HOLD_MS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(500)
        .clamp(500, 30_000);
    cx.spawn_in(w, async move |view, cx| {
        view.update_in(cx, |s, w, cx| {
            assert!(s.ready);
            s.replace_input("invalid", w, cx);
            assert!(s.job.is_none() && !s.message.is_empty());
            s.replace_input(&link, w, cx);
            assert!(s.job.is_none());
            assert!(!s.draft.is_empty());
            s.act(Action::Primary, w, cx);
            assert!(s.job.is_some());
        })
        .unwrap();
        let start = Instant::now();
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            assert!(start.elapsed() < Duration::from_secs(90));
            if view.update(cx, |s, _| s.job.is_none()).unwrap() {
                break;
            }
        }
        eprintln!("Preview ready: {:?}", start.elapsed());
        view.update_in(cx, |s, w, cx| {
            assert!(!s.media.is_empty(), "{}", s.message);
            for item in s.media.iter().filter(|m| m.is_gif()) {
                assert!(item.catalog.audio(&s.prefs).is_none());
                assert!(item.catalog.video(&s.prefs, 0).unwrap().gif);
            }
            if !s.queue.is_empty() {
                let count = s.queue.len();
                s.act(Action::Queue, w, cx);
                assert!(s.queue_open);
                s.act(Action::RemoveQueued(count - 1), w, cx);
                assert_eq!(s.queue.len(), count - 1);
                if s.queue_open {
                    s.act(Action::Queue, w, cx);
                }
            }
            if s.media.len() > 1 {
                let first = s.title.clone();
                s.act(Action::Show(1), w, cx);
                assert_eq!(s.showing, 1);
                s.act(Action::Include, w, cx);
                assert!(!s.included[1]);
                s.act(Action::Show(0), w, cx);
                assert_eq!(s.title, first);
            }
            s.act(Action::Advanced, w, cx);
            assert!(s.advanced);
        })
        .unwrap();
        for (width, height) in [(MIN_WIDTH, MIN_HEIGHT), (WIDTH, HEIGHT)] {
            view.update_in(cx, |s, w, _| {
                assert!(!s.title.is_empty(), "{}", s.message);
                assert!(s.has_audio || !s.resolutions.is_empty());
                eprintln!("Preview viewport: {width} × {height}");
                w.resize(size(px(width), px(height + TITLEBAR)));
            })
            .unwrap();
            cx.background_executor()
                .timer(Duration::from_millis(hold))
                .await;
            view.update_in(cx, |s, w, cx| {
                assert!(s.scroll.bounds().size.height > px(0.));
                assert_eq!(s.scroll.max_offset().width, px(0.));
                if width == WIDTH {
                    assert_eq!(s.scroll.max_offset().height, px(0.));
                    assert_eq!(s.scroll.offset().y, px(0.));
                } else {
                    s.scroll.set_offset(point(px(0.), px(-1000.)));
                    s.act(Action::Advanced, w, cx);
                    if s.has_audio {
                        s.act(Action::Audio, w, cx);
                        assert!(s.audio);
                    }
                }
            })
            .unwrap();
        }
        eprintln!("Preview QA OK");
        view.update(cx, |_, cx| cx.quit()).unwrap();
    })
    .detach();
}

pub fn fixture_url(url: &str) -> Option<String> {
    let port: u16 = std::env::var("BRISA_QA_HTTP_PORT").ok()?.parse().ok()?;
    let id = url.strip_prefix("https://youtu.be/brisa-fixture-")?;
    let id: u32 = id.parse().ok()?;
    Some(format!("http://127.0.0.1:{port}/job-{id}.m3u8"))
}

fn qa_links(var: &str) -> Vec<String> {
    std::env::var(var)
        .unwrap_or_default()
        .split(['\n', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn check_queue(w: &mut Window, cx: &mut Context<Brisa>) {
    let batch_a = qa_links("BRISA_QA_BATCH_A");
    let batch_b = qa_links("BRISA_QA_BATCH_B");
    let concurrency = std::env::var("BRISA_QA_CONCURRENCY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3)
        .clamp(1, 6);
    let folder =
        PathBuf::from(std::env::var("BRISA_QA_FOLDER").expect("BRISA_QA_FOLDER is required"));
    let timeout = Duration::from_secs(
        std::env::var("BRISA_QA_TIMEOUT_S")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(150),
    );
    cx.spawn_in(w, async move |view, cx| {
        let startup = Instant::now();
        while !view.update_in(cx, |s, _, _| s.ready && !s.checking).unwrap() {
            assert!(startup.elapsed() < Duration::from_secs(20), "components not ready");
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
        }
        let mut t0 = Instant::now();
        view.update_in(cx, |s, w, cx| {
            cx.activate(true);
            w.activate_window();
            s.prefs.concurrency = concurrency;
            s.downloads.set_limit(concurrency);
            s.prefs.folder = folder.clone();
            s.prefs.reveal = false;
            s.prefs.remember = false;
            s.prefs.motion = false;
            t0 = Instant::now();
            eprintln!(
                "QA event=paste batch=A links={} concurrency={} t=0.000",
                batch_a.len(),
                concurrency
            );
            paste_batch(s, &batch_a, w, cx);
            s.act(Action::Primary, w, cx);
        })
        .unwrap();
        let renders0 = RENDERS.load(Ordering::Relaxed);
        let mut confirmed = false;
        let mut confirm_at = None;
        let mut first_enqueued = None;
        let mut second_enqueued = None;
        let mut b_pasted = false;
        let mut b_at = None;
        let mut max_active = 0usize;
        let mut first_active = None;
        let mut first_download = None;
        let mut first_done = None;
        let mut all_done = None;
        let mut last_print = Instant::now();
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(20))
                .await;
            let elapsed = t0.elapsed();
            let mut paste_b = false;
            let state = view
                .update_in(cx, |s, w, cx| {
                    if !confirmed
                        && s.job.is_none()
                        && !s.title.is_empty()
                        && !s.queue.is_empty()
                        && s.saved.is_none()
                    {
                        confirmed = true;
                        confirm_at = Some(elapsed);
                        eprintln!("QA event=confirm t={:.3}", elapsed.as_secs_f64());
                        s.act(Action::Primary, w, cx);
                    }
                    let jobs = s.downloads.rows(0..s.downloads.len());
                    let active = s.downloads.active();
                    if first_enqueued.is_none() && jobs.len() >= batch_a.len() {
                        first_enqueued = Some(elapsed);
                    }
                    if b_pasted && second_enqueued.is_none() && jobs.len() >= batch_a.len() + batch_b.len() {
                        second_enqueued = b_at.map(|at| elapsed.saturating_sub(at));
                    }
                    max_active = max_active.max(active);
                    let done = jobs
                        .iter()
                        .filter(|j| j.status == downloads::Status::Done)
                        .count();
                    let terminal = jobs.iter().filter(|j| j.status.terminal()).count();
                    let downloading = jobs
                        .iter()
                        .any(|j| j.status == downloads::Status::Downloading);
                    if active > 0 && first_active.is_none() {
                        first_active = Some(elapsed);
                    }
                    if downloading && first_download.is_none() {
                        first_download = Some(elapsed);
                    }
                    if done > 0 && first_done.is_none() {
                        first_done = Some(elapsed);
                    }
                    if !batch_b.is_empty()
                        && !b_pasted
                        && jobs.iter().any(|job| job.progress.percent > 0 && !job.status.terminal())
                        && jobs.len() >= batch_a.len()
                    {
                        paste_b = true;
                    }
                    let error = jobs.iter().find_map(|job| job.error.as_deref()).unwrap_or(&s.message).to_owned();
                    (jobs.len(), active, done, terminal, error, s.job.is_some(), s.title.clone())
                })
                .unwrap();
            if paste_b && !b_pasted {
                b_pasted = true;
                b_at = Some(t0.elapsed());
                confirmed = false;
                view.update_in(cx, |s, w, cx| {
                    eprintln!(
                        "QA event=paste batch=B links={} t={:.3}",
                        batch_b.len(),
                        t0.elapsed().as_secs_f64()
                    );
                    if std::env::var_os("BRISA_QA_LEGACY").is_some() {
                        s.act(Action::Back, w, cx);
                    }
                    if std::env::var_os("BRISA_QA_LEGACY").is_some() {
                        w.on_next_frame({
                            let batch = batch_b.clone();
                            let entity = cx.entity();
                            move |w, cx| {
                                entity.update(cx, |s, cx| paste_batch(s, &batch, w, cx));
                            }
                        });
                    } else {
                        paste_batch(s, &batch_b, w, cx);
                        s.act(Action::Primary, w, cx);
                    }
                })
                .unwrap();
            }
            let (n, active, done, terminal, message, busy, title) = state;
            if last_print.elapsed() >= Duration::from_millis(500) {
                last_print = Instant::now();
                eprintln!(
                    "QA tick t={:.3} jobs={} active={} done={} terminal={} renders={} busy={} title={:?} message={:?}",
                    elapsed.as_secs_f64(),
                    n,
                    active,
                    done,
                    terminal,
                    RENDERS.load(Ordering::Relaxed) - renders0,
                    busy,
                    title,
                    message
                );
            }
            let expected = batch_a.len() + batch_b.len();
            if (batch_b.is_empty() || b_pasted) && n >= expected && done == expected {
                all_done = Some(elapsed);
                break;
            }
            if terminal > done {
                eprintln!("QA event=failure t={:.3} message={message:?}", elapsed.as_secs_f64());
                break;
            }
            if elapsed > timeout {
                eprintln!(
                    "QA event=timeout t={:.3} jobs={} done={} terminal={}",
                    elapsed.as_secs_f64(),
                    n,
                    done,
                    terminal
                );
                break;
            }
        }
        let renders = RENDERS.load(Ordering::Relaxed) - renders0;
        view.update_in(cx, |_, _, cx| {
            eprintln!(
                "QA summary active={:?} downloading={:?} first_done={:?} all_done={:?} confirm={:?} b_paste={:?} enqueue_a={:?} enqueue_b={:?} max_active={} renders={} total={:.3}",
                first_active.map(|d| d.as_secs_f64()),
                first_download.map(|d| d.as_secs_f64()),
                first_done.map(|d| d.as_secs_f64()),
                all_done.map(|d| d.as_secs_f64()),
                confirm_at.map(|d| d.as_secs_f64()),
                b_at.map(|d| d.as_secs_f64()),
                first_enqueued.map(|d| d.as_secs_f64()),
                second_enqueued.map(|d| d.as_secs_f64()),
                max_active,
                renders,
                t0.elapsed().as_secs_f64()
            );
            cx.quit();
        })
        .unwrap();
    })
    .detach();
}
