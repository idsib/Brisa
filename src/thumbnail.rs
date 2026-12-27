use gpui::RenderImage;
use image::{Frame, ImageReader, Limits};
use std::{
    collections::VecDeque,
    io::{Cursor, Read},
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

const CACHE_TTL: Duration = Duration::from_secs(600);
const CACHE_ENTRIES: usize = 64;

pub fn fetch_cached(url: &str) -> Option<Arc<RenderImage>> {
    type Entry = (Instant, String, Arc<RenderImage>);
    static CACHE: LazyLock<Mutex<VecDeque<Entry>>> = LazyLock::new(|| Mutex::new(VecDeque::new()));
    let mut cache = CACHE.lock().ok()?;
    cache.retain(|(at, _, _)| at.elapsed() < CACHE_TTL);
    if let Some((_, _, image)) = cache.iter().find(|(_, key, _)| key == url) {
        return Some(image.clone());
    }
    drop(cache);
    let image = fetch(url)?;
    let mut cache = CACHE.lock().ok()?;
    cache.push_front((Instant::now(), url.to_owned(), image.clone()));
    cache.truncate(CACHE_ENTRIES);
    Some(image)
}

pub fn fetch(url: &str) -> Option<Arc<RenderImage>> {
    let url = url::Url::parse(url).ok()?;
    let host = url.domain()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || ![
            "ytimg.com",
            "twimg.com",
            "sndcdn.com",
            "cdninstagram.com",
            "fbcdn.net",
            "tiktokcdn.com",
            "tiktokcdn-us.com",
            "tiktokcdn-eu.com",
            "tiktokv.com",
        ]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
    {
        return None;
    }
    static CLIENT: std::sync::LazyLock<Option<reqwest::blocking::Client>> =
        std::sync::LazyLock::new(|| {
            reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(6))
                .build()
                .ok()
        });
    let response = CLIENT.as_ref()?.get(url).send().ok()?;
    if !response.status().is_success() {
        return None;
    }
    const MAX: u64 = 4 * 1024 * 1024;
    let mut bytes = Vec::new();
    if response.take(MAX + 1).read_to_end(&mut bytes).ok()? as u64 > MAX {
        return None;
    }
    decode(&bytes)
}

fn decode(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let mut pixels = reader.decode().ok()?.thumbnail(320, 180).into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_is_optional_and_bounded() {
        assert!(fetch("https://notytimg.com/a.jpg").is_none());
        assert!(fetch("file:///a.jpg").is_none());
        assert!(decode(b"not an image").is_none());
        let mut bytes = Cursor::new(Vec::new());
        image::RgbImage::new(640, 360)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        assert_eq!(
            decode(bytes.get_ref()).unwrap().as_bytes(0).unwrap().len(),
            320 * 180 * 4
        );
    }
}
