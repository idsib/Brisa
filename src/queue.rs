use crate::engine::Media;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Cache(VecDeque<(Instant, String, Arc<[Media]>)>);

impl Cache {
    pub fn get(&mut self, key: &str) -> Option<Arc<[Media]>> {
        self.0
            .retain(|(at, _, _)| at.elapsed() < Duration::from_secs(90));
        self.0
            .iter()
            .find(|(_, k, _)| k == key)
            .map(|(_, _, items)| items.clone())
    }
    pub fn insert(&mut self, key: String, items: Arc<[Media]>) {
        self.0.push_front((Instant::now(), key, items));
        self.0.truncate(8);
    }
}

pub fn parse(text: &str) -> Result<VecDeque<String>, ()> {
    let mut urls = VecDeque::new();
    let mut seen = std::collections::HashSet::new();
    for link in text.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if urls.len() == 50 || link.len() > 8192 || crate::engine::validate(link).is_err() {
            return Err(());
        }
        if seen.insert(crate::twitter::normalize(link).unwrap_or_else(|| link.to_owned())) {
            urls.push_back(link.to_owned());
        }
    }
    Ok(urls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_expires_and_evicts_oldest() {
        let mut cache = Cache::default();
        for i in 0..9 {
            cache.insert(i.to_string(), Arc::default());
        }
        assert!(cache.get("0").is_none());
        assert!(cache.get("8").is_some());
        cache.0.front_mut().unwrap().0 -= Duration::from_secs(91);
        assert!(cache.get("8").is_none());
    }

    #[test]
    fn validates_whole_batch_and_keeps_order() {
        let a = "https://youtu.be/example";
        let b = "https://x.com/NASA/status/123";
        let batch = parse(&format!(" {a}\r\n\n{b}\n{a}")).unwrap();
        assert_eq!(batch, [a, b]);
        assert_eq!(
            parse(&format!("{b}\nhttps://twitter.com/NASA/status/123?s=20")).unwrap(),
            [b]
        );
        assert!(parse(&format!("{a}\nfile:///tmp")).is_err());
        let long: String = (0..51).map(|n| format!("{a}{n}\n")).collect();
        assert!(parse(&long).is_err());
    }
}
