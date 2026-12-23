use super::*;
use std::time::{Duration, Instant};
pub fn check(w: &mut Window, cx: &mut Context<Brisa>) {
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
