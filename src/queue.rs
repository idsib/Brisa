use crate::engine::Media;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CACHE_ENTRIES: usize = 16;
const CACHE_BYTES: usize = 32 << 20;
const CACHE_TTL: Duration = Duration::from_secs(900);

struct CacheEntry {
    at: Instant,
    key: String,
    items: Arc<[Media]>,
    bytes: usize,
}

pub struct Cache {
    entries: VecDeque<CacheEntry>,
    bytes: usize,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            entries: VecDeque::with_capacity(CACHE_ENTRIES),
            bytes: 0,
        }
    }
}

fn estimated_bytes(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::String(value) => value.len() + 24,
        serde_json::Value::Array(values) => values
            .iter()
            .map(estimated_bytes)
            .sum::<usize>()
            .saturating_add(values.len() * 8),
        serde_json::Value::Object(values) => values
            .iter()
            .map(|(key, value)| key.len() + 24 + estimated_bytes(value))
            .sum(),
        _ => 16,
    }
}

fn media_bytes(items: &[Media]) -> usize {
    items
        .iter()
        .map(|item| {
            item.title.len()
                + item.info.len()
                + item.thumbnail.as_ref().map_or(0, String::len)
                + item
                    .source
                    .as_ref()
                    .map_or(0, |source| estimated_bytes(source))
        })
        .sum()
}

impl Cache {
    pub fn get(&mut self, key: &str) -> Option<Arc<[Media]>> {
        let expired = self
            .entries
            .iter()
            .any(|entry| entry.at.elapsed() >= CACHE_TTL);
        if expired {
            let mut bytes = 0;
            self.entries.retain(|entry| {
                let keep = entry.at.elapsed() < CACHE_TTL;
                if keep {
                    bytes += entry.bytes;
                }
                keep
            });
            self.bytes = bytes;
        }
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.items.clone())
    }
    pub fn insert(&mut self, key: String, items: Arc<[Media]>) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) {
            self.bytes = self.bytes.saturating_sub(entry.bytes);
            entry.bytes = media_bytes(&items);
            entry.at = Instant::now();
            entry.items = items;
            self.bytes = self.bytes.saturating_add(entry.bytes);
            return;
        }
        let bytes = media_bytes(&items).saturating_add(key.len());
        if bytes > CACHE_BYTES {
            return;
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= CACHE_ENTRIES
                || self.bytes.saturating_add(bytes) > CACHE_BYTES)
        {
            if let Some(entry) = self.entries.pop_back() {
                self.bytes = self.bytes.saturating_sub(entry.bytes);
            }
        }
        self.bytes = self.bytes.saturating_add(bytes);
        self.entries.push_front(CacheEntry {
            at: Instant::now(),
            key,
            items,
            bytes,
        });
    }
}

const BARE_HOSTS: &[&str] = &[
    "youtu.be/",
    "youtube.com/",
    "www.youtube.com/",
    "x.com/",
    "twitter.com/",
    "instagram.com/",
    "www.instagram.com/",
    "tiktok.com/",
    "www.tiktok.com/",
    "soundcloud.com/",
    "music.youtube.com/",
    "facebook.com/",
    "vimeo.com/",
    "dailymotion.com/",
    "dai.ly/",
    "twitch.tv/",
    "reddit.com/",
    "redd.it/",
    "pinterest.com/",
    "pin.it/",
    "streamable.com/",
];

pub fn platform(link: &str) -> &'static str {
    let Ok(url) = url::Url::parse(link) else {
        return "Web";
    };
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let domain = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    if host == "music.youtube.com" {
        "YouTube Music"
    } else if domain("youtube.com") || host == "youtu.be" {
        "YouTube"
    } else if domain("x.com") || domain("twitter.com") {
        "X"
    } else if domain("instagram.com") {
        "Instagram"
    } else if domain("tiktok.com") {
        "TikTok"
    } else if domain("soundcloud.com") || host == "on.soundcloud.com" {
        "SoundCloud"
    } else if domain("facebook.com") {
        "Facebook"
    } else if domain("vimeo.com") {
        "Vimeo"
    } else if domain("dailymotion.com") || host == "dai.ly" {
        "Dailymotion"
    } else if domain("twitch.tv") {
        "Twitch"
    } else if domain("reddit.com") || host == "redd.it" {
        "Reddit"
    } else if domain("pinterest.com") || host == "pin.it" {
        "Pinterest"
    } else if domain("streamable.com") {
        "Streamable"
    } else {
        "Web"
    }
}

/// Extract supported links from arbitrary pasted text without requiring separators.
pub fn extract(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (i, ch) in text.char_indices() {
        let boundary = text[..i]
            .chars()
            .next_back()
            .is_none_or(|prev| !prev.is_alphanumeric());
        if !boundary || !(ch.is_ascii_alphanumeric() || ch == 'h') {
            continue;
        }
        let tail = &lower[i..];
        let bare = if tail.starts_with("https://") || tail.starts_with("http://") {
            false
        } else if BARE_HOSTS.iter().any(|host| tail.starts_with(host)) {
            true
        } else {
            continue;
        };
        let mut end = text.len();
        for (offset, next) in text[i..].char_indices().skip(1) {
            let idx = i + offset;
            if next.is_whitespace()
                || matches!(
                    next,
                    '"' | '\'' | '<' | '>' | '`' | '(' | ')' | '[' | ']' | '{' | '}'
                )
            {
                end = idx;
                break;
            }
            let rest = &lower[idx..];
            if idx > i + 8 && (rest.starts_with("http://") || rest.starts_with("https://")) {
                end = idx;
                break;
            }
        }
        let mut candidate = text[i..end].trim_end_matches(|c: char| {
            matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}')
        });
        let owned;
        if bare {
            owned = format!("https://{candidate}");
            candidate = &owned;
        }
        if crate::engine::validate(candidate).is_ok() {
            let dedupe = key(candidate);
            if seen.insert(dedupe) {
                result.push(candidate.to_owned());
            }
        }
    }
    result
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
    if let Some(normal) = crate::twitter::normalize(link) {
        return normal;
    }
    let Ok(mut url) = url::Url::parse(link) else {
        return link.to_owned();
    };
    if let Some(host) = url.host_str() {
        if host == "music.youtube.com" {
            let path = url.path().trim_matches('/');
            if path == "playlist"
                && let Some((_, list)) = url.query_pairs().find(|(k, _)| k == "list")
            {
                return format!("ytmusic:list:{list}");
            }
            if let Some(id) = path.strip_prefix("browse/") {
                return format!("ytmusic:album:{id}");
            }
        }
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
        cache.entries.front_mut().unwrap().at -= Duration::from_secs(901);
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
                crate::youtube_music::parse("https://music.youtube.com/watch?v=dQw4w9WgXcQ")
                    .is_some()
            );
        }
        let music = start.elapsed();
        println!(
            "cache_hit={}ns validate={}ns music_parse={}ns",
            hit.as_nanos() / rounds,
            validate.as_nanos() / rounds,
            music.as_nanos() / rounds
        );
    }

    #[test]
    fn extracts_links_from_mixed_text_without_separators() {
        let text = "Mira esto: https://youtu.be/abcdefghijk, también https://x.com/NASA/status/123 (y https://music.youtube.com/watch?v=dQw4w9WgXcQ)\nhttps://youtu.be/abcdefghijk y music.youtube.com/playlist?list=PL1234567890.";
        let links = extract(text);
        assert_eq!(links.len(), 4);
        assert_eq!(links[0], "https://youtu.be/abcdefghijk");
        assert_eq!(links[1], "https://x.com/NASA/status/123");
        assert_eq!(links[2], "https://music.youtube.com/watch?v=dQw4w9WgXcQ");
        assert_eq!(
            links[3],
            "https://music.youtube.com/playlist?list=PL1234567890"
        );
        assert!(extract("solo texto sin enlaces").is_empty());
        assert_eq!(platform(&links[0]), "YouTube");
        assert_eq!(platform(&links[1]), "X");
        assert_eq!(platform(&links[2]), "YouTube Music");
        assert_eq!(platform(&links[3]), "YouTube Music");
    }

    #[test]
    fn youtube_music_urls_share_one_song_cache_key() {
        assert_eq!(
            key("https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=abc"),
            key("https://music.youtube.com/watch?v=dQw4w9WgXcQ&feature=share")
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
