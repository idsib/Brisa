use super::*;
use std::time::{Duration, Instant};
pub fn check(w: &mut Window, cx: &mut Context<Brisa>) {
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
            let old = s.job.clone().unwrap();
            s.replace_input(&link, w, cx);
            assert!(old.load(Ordering::Acquire));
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
