use crate::engine::Media;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Cache(VecDeque<(Instant, String, Arc<[Media]>)>);

impl Cache {
    pub fn get(&mut self, key: &str) -> Option<Arc<[Media]>> {
        self.0
            .retain(|(at, _, _)| at.elapsed() < Duration::from_secs(300));
        self.0
            .iter()
            .find(|(_, k, _)| k == key)
            .map(|(_, _, items)| items.clone())
    }
    pub fn insert(&mut self, key: String, items: Arc<[Media]>) {
        self.0.push_front((Instant::now(), key, items));
        self.0.truncate(16);
    }
}

pub fn parse(text: &str) -> Result<VecDeque<String>, ()> {
    let mut urls = VecDeque::new();
    let mut seen = std::collections::HashSet::new();
    for link in text.split_whitespace() {
        if link.len() > 8192 || crate::engine::validate(link).is_err() {
            return Err(());
        }
        if seen.insert(key(link)) {
            if urls.len() == 50 {
                return Err(());
            }
            urls.push_back(link.to_owned());
        }
    }
    Ok(urls)
}

pub fn key(link: &str) -> String {
    if let Some((kind, id)) = crate::spotify::parse(link) {
        return format!("spotify:{kind}:{id}");
    }
    if let Some(normal) = crate::twitter::normalize(link) {
        return normal;
    }
    let Ok(mut url) = url::Url::parse(link) else {
        return link.to_owned();
    };
    if let Some(host) = url.host_str() {
        let id = if host == "youtu.be" {
            Some(url.path().trim_matches('/').to_owned())
        } else if host == "youtube.com" || host.ends_with(".youtube.com") {
            if url.path() == "/watch" {
                url.query_pairs()
                    .find(|(k, _)| k == "v")
                    .map(|(_, v)| v.into_owned())
            } else {
                let (route, id) = url
                    .path()
                    .trim_matches('/')
                    .split_once('/')
                    .unwrap_or_default();
                matches!(route, "shorts" | "embed" | "live").then(|| id.to_owned())
            }
        } else {
            None
        };
        if let Some(id) = id.filter(|id| !id.is_empty()) {
            return format!("youtu.be/{id}");
        }
    }
    url.set_fragment(None);
    url.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_expires_and_evicts_oldest() {
        let mut cache = Cache::default();
        for i in 0..17 {
            cache.insert(i.to_string(), Arc::default());
        }
        assert!(cache.get("0").is_none());
        assert!(cache.get("16").is_some());
        cache.0.front_mut().unwrap().0 -= Duration::from_secs(301);
        assert!(cache.get("16").is_none());
    }

    #[test]
    #[ignore = "prints a microbenchmark; run with --ignored --nocapture"]
    fn bench_cached_lookup_and_url_validation() {
        let mut cache = Cache::default();
        cache.insert("https://youtu.be/example".into(), Arc::default());
        let rounds = 100_000;
        let start = std::time::Instant::now();
        for _ in 0..rounds {
            assert!(cache.get("https://youtu.be/example").is_some());
        }
        let hit = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..rounds {
            assert!(crate::engine::validate("https://youtu.be/abcdefghijk").is_ok());
        }
        let validate = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..rounds {
            assert!(
                crate::spotify::parse("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT")
                    .is_some()
            );
        }
        let spotify = start.elapsed();
        println!(
            "cache_hit={}ns validate={}ns spotify_parse={}ns",
            hit.as_nanos() / rounds,
            validate.as_nanos() / rounds,
            spotify.as_nanos() / rounds
        );
    }

    #[test]
    fn spotify_urls_share_one_cache_key() {
        assert_eq!(
            key("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT?si=abc"),
            key("https://open.spotify.com/intl-es/track/4cOdK2wGLETKBW3PvgPWqT")
        );
    }

    #[test]
    fn validates_whole_batch_and_keeps_order() {
        let a = "https://youtu.be/example";
        let b = "https://x.com/NASA/status/123";
        let batch = parse(&format!(" {a}\r\n\n{b}\n{a}")).unwrap();
        assert_eq!(batch, [a, b]);
        assert_eq!(
            parse(&format!(
                "{a} https://www.youtube.com/watch?v=example&si=tracking {b}"
            ))
            .unwrap(),
            [a, b]
        );
        assert_eq!(
            parse(&format!("{b}\nhttps://twitter.com/NASA/status/123?s=20")).unwrap(),
            [b]
        );
        assert!(parse(&format!("{a}\nfile:///tmp")).is_err());
        let long: String = (0..51).map(|n| format!("{a}{n}\n")).collect();
        assert!(parse(&long).is_err());
    }
}
