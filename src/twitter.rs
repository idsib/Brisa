use reqwest::blocking::Client;
use serde_json::{Value, json};
use std::{
    io::Read,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use url::Url;

const EMPTY: &str = "No hay pistas disponibles.";
const RETRY: &str = "Vista previa no disponible.";

#[derive(PartialEq, Eq)]
struct Post {
    id: String,
    index: Option<usize>,
}

fn valid_id(id: &str) -> bool {
    !id.starts_with('0') && id.bytes().all(|c| c.is_ascii_digit()) && id.parse::<u64>().is_ok()
}

impl Post {
    fn parse(input: &str) -> Option<Self> {
        let u = Url::parse(input).ok()?;
        if !matches!(u.scheme(), "https" | "http")
            || u.port().is_some()
            || !u.username().is_empty()
            || u.password().is_some()
            || input.contains(char::is_whitespace)
        {
            return None;
        }
        let host = u.host_str()?;
        let parts: Vec<_> = u.path().trim_matches('/').split('/').collect();
        let id;
        let mut index = None;
        if host == "platform.twitter.com" && parts == ["embed", "Tweet.html"] {
            let mut ids = u.query_pairs().filter(|(k, _)| k == "id");
            id = ids.next()?.1.into_owned();
            if ids.next().is_some() {
                return None;
            }
        } else {
            let domain = host
                .strip_prefix("www.")
                .or_else(|| host.strip_prefix("mobile."))
                .or_else(|| host.strip_prefix("m."))
                .unwrap_or(host);
            if !matches!(domain, "x.com" | "twitter.com") {
                return None;
            }
            let tail = match parts.as_slice() {
                ["i", "web", "status", tail @ ..]
                | ["i", "videos", "tweet", tail @ ..]
                | ["i", "videos", tail @ ..]
                | ["i", "cards", "tfw", "v1", tail @ ..]
                | ["statuses", tail @ ..] => tail,
                [user, "status" | "statuses", tail @ ..]
                    if !user.is_empty()
                        && user.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'_') =>
                {
                    tail
                }
                _ => return None,
            };
            id = match tail {
                [id] => *id,
                [id, "video", n @ ("1" | "2" | "3" | "4")] => {
                    index = n.parse().ok();
                    *id
                }
                _ => return None,
            }
            .to_owned();
        }
        valid_id(&id).then_some(Self { id, index })
    }

    fn url(&self) -> String {
        let mut url = format!("https://x.com/i/status/{}", self.id);
        if let Some(n) = self.index {
            url.push_str(&format!("/video/{n}"));
        }
        url
    }
}

pub fn normalize(input: &str) -> Option<String> {
    Some(Post::parse(input)?.url())
}

fn token(id: &str) -> String {
    let value = id.parse::<f64>().unwrap_or_default() / 1e15 * std::f64::consts::PI;
    let mut error = (value.next_up() - value) / 2.;
    let mut fraction = value.fract();
    let mut digits = value as u128;
    while fraction > error {
        fraction *= 36.;
        error *= 36.;
        digits = digits * 36 + fraction as u128;
        fraction = fraction.fract();
        if fraction >= 0.5 && fraction + error > 1. {
            digits += 1;
            break;
        }
    }
    let mut result = String::new();
    while digits > 0 {
        if !digits.is_multiple_of(36) {
            result.insert(0, char::from_digit((digits % 36) as u32, 36).unwrap());
        }
        digits /= 36;
    }
    result
}

pub fn resolve(input: &str, cancel: &AtomicBool) -> Result<Vec<Value>, String> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    let deadline = Instant::now() + Duration::from_secs(6);
    walk(input, cancel, |id| {
        let client = CLIENT
            .get_or_init(|| {
                Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .connect_timeout(Duration::from_secs(2))
                    .build()
                    .ok()
            })
            .as_ref()
            .ok_or(RETRY)?;
        let timeout = deadline
            .checked_duration_since(Instant::now())
            .ok_or(RETRY)?;
        let response = client
            .get(format!(
                "https://cdn.syndication.twimg.com/tweet-result?id={id}&token={}",
                token(id)
            ))
            .timeout(timeout.min(Duration::from_secs(3)))
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| RETRY)?;
        let mut data = Vec::new();
        const LIMIT: u64 = 1 << 20;
        response
            .take(LIMIT + 1)
            .read_to_end(&mut data)
            .map_err(|_| RETRY)?;
        if data.len() as u64 > LIMIT {
            return Err(RETRY.into());
        }
        serde_json::from_slice(&data).map_err(|_| RETRY.into())
    })
}

fn graphql_post(result: &Value) -> Value {
    let tweet = result.get("tweet").unwrap_or(result);
    let mut post = tweet["legacy"].clone();
    if !post.is_object() {
        return Value::Null;
    }
    if post["id_str"].is_null() {
        post["id_str"] = tweet["rest_id"].clone();
    }
    post["text"] = post["full_text"].take();
    post["mediaDetails"] = post
        .pointer_mut("/extended_entities/media")
        .map(Value::take)
        .unwrap_or_default();
    post["user"] = tweet["core"]["user_results"]["result"]["legacy"].clone();
    if let Some(bindings) = tweet["card"]["legacy"]["binding_values"].as_array() {
        for binding in bindings {
            if let Some(key @ ("unified_card" | "player_url")) = binding["key"].as_str() {
                post["card"]["binding_values"][key] = binding["value"].clone();
            }
        }
    }
    post
}

pub fn resolve_with(
    input: &str,
    cancel: &AtomicBool,
    mut fetch: impl FnMut(&str) -> Option<Value>,
) -> Result<Vec<Value>, String> {
    let mut embedded = Vec::new();
    walk(input, cancel, |id| {
        let result = if let Some(index) = embedded
            .iter()
            .position(|v: &Value| v["rest_id"] == id || v["legacy"]["id_str"] == id)
        {
            embedded.swap_remove(index)
        } else {
            fetch(id).ok_or(RETRY)?
        };
        let tweet = result.get("tweet").unwrap_or(&result);
        let mut post = graphql_post(tweet);
        for (nested, key) in [
            (
                &tweet["quoted_status_result"]["result"],
                "quoted_status_id_str",
            ),
            (
                &tweet["legacy"]["retweeted_status_result"]["result"],
                "retweeted_status_id_str",
            ),
        ] {
            let nested = nested.get("tweet").unwrap_or(nested);
            if let Some(target) = nested["rest_id"]
                .as_str()
                .or_else(|| nested["legacy"]["id_str"].as_str())
            {
                if post[key].as_str().is_some_and(|s| s != target) {
                    return Err(EMPTY.into());
                }
                post[key] = json!(target);
                if nested["legacy"].is_object() {
                    embedded.push(nested.clone());
                }
            }
        }
        Ok(post)
    })
}

fn walk(
    input: &str,
    cancel: &AtomicBool,
    mut fetch: impl FnMut(&str) -> Result<Value, String>,
) -> Result<Vec<Value>, String> {
    let mut post = Post::parse(input).ok_or(EMPTY)?;
    let mut visited = Vec::new();
    while visited.len() < 4 && !visited.contains(&post.id) {
        visited.push(post.id.clone());
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        let response = fetch(&post.id);
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        let tweet = response?;
        match tweet["id_str"].as_str() {
            Some(id) if id == post.id => (),
            Some(_) => return Err(EMPTY.into()),
            None => return Err(RETRY.into()),
        }
        let media = tweet["mediaDetails"].as_array().filter(|m| !m.is_empty());
        let card = tweet
            .pointer("/card/binding_values/unified_card/string_value")
            .and_then(Value::as_str)
            .and_then(|s| serde_json::from_str::<Value>(s).ok());
        let primary = card.as_ref().and_then(|c| {
            let key = c.pointer("/component_objects/media_1/data/id")?.as_str()?;
            c["media_entities"].get(key)
        });
        if let Some(items) = media
            .filter(|m| post.index.is_some() || m.iter().any(|item| item["type"] != "photo"))
            .map(Vec::as_slice)
            .or_else(|| {
                primary
                    .filter(|p| p["type"] != "photo")
                    .map(std::slice::from_ref)
            })
        {
            let mut entries = Vec::new();
            let mut ids = std::collections::HashSet::new();
            let mut paths = std::collections::HashSet::new();
            for (i, item) in items.iter().take(4).enumerate() {
                if post.index.is_some_and(|n| n != i + 1) || item["type"] == "photo" {
                    continue;
                }
                if item["id_str"].as_str().is_some_and(|id| !ids.insert(id)) {
                    continue;
                }
                let entry = metadata(&tweet, item, &post.id, i + 1)?;
                if let Some(formats) = entry["formats"].as_array() {
                    let urls = formats
                        .iter()
                        .filter_map(|f| f["url"].as_str())
                        .map(media_path)
                        .collect::<Vec<_>>();
                    if urls.iter().any(|path| paths.contains(*path)) {
                        continue;
                    }
                    paths.extend(urls.into_iter().map(str::to_owned));
                }
                entries.push(entry);
            }
            return if entries.is_empty() {
                Err(EMPTY.into())
            } else {
                Ok(entries)
            };
        }
        if post.index.is_some() {
            return Err(EMPTY.into());
        }
        let mut refs = Vec::new();
        for field in [
            "retweeted_status",
            "quoted_tweet",
            "quoted_status",
            "parent",
        ] {
            if let Some(id) = tweet[field]["id_str"].as_str() {
                refs.push(Post {
                    id: id.into(),
                    index: None,
                });
            }
        }
        for field in [
            "quoted_status_id_str",
            "in_reply_to_status_id_str",
            "retweeted_status_id_str",
        ] {
            if let Some(id) = tweet[field].as_str() {
                refs.push(Post {
                    id: id.into(),
                    index: None,
                });
            }
        }
        let urls = tweet["entities"]["urls"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| &v["expanded_url"])
            .chain([
                &tweet["card"]["binding_values"]["player_url"]["string_value"],
                &tweet["quoted_status_permalink"]["expanded"],
            ]);
        refs.extend(urls.filter_map(|v| v.as_str().and_then(Post::parse)));
        let mut candidates = refs.into_iter();
        post = candidates.next().ok_or(RETRY)?;
        if !valid_id(&post.id) || candidates.any(|p| p != post) {
            return Err(EMPTY.into());
        }
    }
    Err(EMPTY.into())
}

fn cdn(raw: &str, host: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && url.host_str() == Some(host)
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none())
    .then_some(url)
}

fn media_path(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

pub fn is_gif(meta: &Value) -> bool {
    if let Some(kind) = meta["media_type"].as_str() {
        return kind == "animated_gif";
    }
    let tweet_video = |f: &Value| {
        f["url"]
            .as_str()
            .and_then(|url| cdn(url, "video.twimg.com"))
            .is_some_and(|url| {
                url.path().starts_with("/tweet_video/") && url.path().ends_with(".mp4")
            })
    };
    tweet_video(meta)
        || meta["formats"]
            .as_array()
            .is_some_and(|formats| formats.iter().any(tweet_video))
}

fn metadata(tweet: &Value, item: &Value, id: &str, n: usize) -> Result<Value, String> {
    let info = &item["video_info"];
    let mut formats = Vec::new();
    for variant in info["variants"].as_array().into_iter().flatten() {
        if variant["content_type"] != "video/mp4" {
            continue;
        }
        let Some(url) = variant["url"]
            .as_str()
            .and_then(|s| cdn(s, "video.twimg.com"))
        else {
            continue;
        };
        if !url.path().ends_with(".mp4")
            || formats.iter().any(|f: &Value| {
                f["url"].as_str().map(media_path) == Some(media_path(url.as_str()))
            })
        {
            continue;
        }
        let size = url.path().split('/').find_map(|part| {
            let (w, h) = part.split_once('x')?;
            Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
        });
        let mut format = json!({
            "url":url.as_str(), "format_id":format!("mp4-{n}-{}",formats.len()+1),
            "ext":"mp4", "protocol":"https",
            "tbr":variant["bitrate"].as_f64().map(|b| b/1000.)
        });
        if let Some((width, height)) = size {
            format["width"] = json!(width);
            format["height"] = json!(height);
        }
        if item["type"] == "animated_gif" {
            format["acodec"] = json!("none");
        }
        formats.push(format);
    }
    if formats.is_empty() {
        return Err(RETRY.into());
    }
    let ms = info["duration_millis"].as_u64();
    let duration = ms.map(|v| v / 1000).map(|s| {
        if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
        } else {
            format!("{}:{:02}", s / 60, s % 60)
        }
    });
    let title = tweet["text"]
        .as_str()
        .unwrap_or("")
        .split_whitespace()
        .take_while(|w| !w.starts_with("https://t.co/"))
        .collect::<Vec<_>>()
        .join(" ");
    let title = if title.is_empty() {
        format!("X {id}")
    } else {
        title
            .chars()
            .take(100)
            .collect::<String>()
            .trim_end()
            .to_owned()
    };
    let thumb = item["media_url_https"]
        .as_str()
        .and_then(|s| cdn(s, "pbs.twimg.com"));
    Ok(json!({
        "id":item["id_str"].as_str().filter(|s| valid_id(s)).map(str::to_owned).unwrap_or_else(|| format!("{id}-{n}")), "display_id":id, "title":title, "formats":formats,
        "extractor":"twitter","extractor_key":"Twitter","webpage_url":format!("https://x.com/i/status/{id}/video/{n}"),
        "media_type":item["type"],
        "duration":ms.map(|v| v as f64/1000.),"duration_string":duration,
        "thumbnail":thumb.as_ref().map(Url::as_str),"uploader":tweet["user"]["name"]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "https://x.com/u/status/123";

    fn video(id: &str) -> Value {
        json!({"type":"video","id_str":id,"video_info":{"duration_millis":61500,
            "variants":[{"content_type":"video/mp4","bitrate":600000,
            "url":format!("https://video.twimg.com/{id}/vid/720x1280/clip.mp4?tag=3")}]}})
    }

    fn tweet(id: &str, media: Value) -> Value {
        json!({"rest_id":id,"legacy":{"full_text":"Post","extended_entities":{"media":media}}})
    }

    #[test]
    fn canonical_links_preserve_only_valid_positions() {
        for url in [
            "https://mobile.twitter.com/i/web/status/123?x=y",
            "https://x.com/i/videos/tweet/123",
            "https://platform.twitter.com/embed/Tweet.html?id=123",
        ] {
            assert_eq!(
                normalize(url).as_deref(),
                Some("https://x.com/i/status/123")
            );
        }
        for url in [
            "https://x.com.evil/status/123",
            "https://u@x.com/u/status/123",
            "https://x.com/u/status/123/video/0",
            "https://x.com/u/status/123/photo/2",
        ] {
            assert!(normalize(url).is_none());
        }
    }

    #[test]
    fn positions_include_photos_and_never_fall_through_to_quotes() {
        let mut post = tweet("123", json!([{"type":"photo"},video("555"),video("777")]));
        post["legacy"]["quoted_status_id_str"] = json!("456");
        let run = |suffix: &str| {
            resolve_with(&format!("{ROOT}{suffix}"), &false.into(), |id| {
                assert_eq!(id, "123");
                Some(post.clone())
            })
        };
        assert_eq!(run("").unwrap().len(), 2);
        for suffix in ["/video/1", "/video/4"] {
            assert_eq!(run(suffix).unwrap_err(), EMPTY);
        }
        let meta = &run("/video/2").unwrap()[0];
        assert_eq!(meta["id"], "555");
        assert_eq!(meta["duration_string"], "1:01");
        assert_eq!(meta["formats"][0]["width"], 720);
        assert_eq!(meta["formats"][0]["tbr"], 600.);
        assert_eq!(meta["extractor_key"], "Twitter");
        assert_eq!(meta["extractor"], "twitter");
        assert_eq!(meta["webpage_url"], "https://x.com/i/status/123/video/2");
    }

    #[test]
    fn deduplicates_by_media_id_or_path_without_query() {
        let mut repeated = video("555");
        repeated["id_str"] = json!("666");
        repeated["video_info"]["variants"][0]["url"] =
            json!("https://video.twimg.com/555/vid/720x1280/clip.mp4?tag=4");
        let post = tweet(
            "123",
            json!([video("555"), video("555"), repeated, video("777")]),
        );
        let entries = resolve_with(ROOT, &false.into(), |_| Some(post.clone())).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1]["id"], "777");
    }

    #[test]
    fn photo_can_reference_embedded_quote_without_second_fetch() {
        let mut post = tweet("123", json!([{"type":"photo"}]));
        post["quoted_status_result"]["result"]["tweet"] = tweet("456", json!([video("999")]));
        let entries = resolve_with(ROOT, &false.into(), |id| {
            assert_eq!(id, "123");
            Some(post.clone())
        })
        .unwrap();
        assert_eq!(entries[0]["id"], "999");
    }

    #[test]
    fn reply_to_embedded_video_follows_only_the_requested_position() {
        let mut fetched = Vec::new();
        let clips = resolve_with(ROOT, &false.into(), |id| {
            fetched.push(id.to_string());
            let mut post = tweet(id, json!([]));
            match id {
                "123" => post["legacy"]["in_reply_to_status_id_str"] = json!("456"),
                "456" => {
                    post["legacy"]["entities"]["urls"] =
                        json!([{"expanded_url":"https://twitter.com/i/status/789/video/2"}])
                }
                "789" => post = tweet(id, json!([video("11"), video("22")])),
                _ => panic!(),
            }
            Some(post)
        })
        .unwrap();
        assert_eq!(fetched, ["123", "456", "789"]);
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0]["id"], "22");
    }

    #[test]
    fn reply_cycle_and_ambiguous_references_are_terminal() {
        let mut post = tweet("123", json!([]));
        post["legacy"]["in_reply_to_status_id_str"] = json!("456");
        let mut reply = tweet("456", json!([]));
        reply["legacy"]["in_reply_to_status_id_str"] = json!("123");
        assert_eq!(
            resolve_with(ROOT, &false.into(), |id| Some(if id == "123" {
                post.clone()
            } else {
                reply.clone()
            }))
            .unwrap_err(),
            EMPTY
        );
        post["legacy"]["entities"]["urls"] = json!([{"expanded_url":"https://x.com/u/status/789"}]);
        assert_eq!(
            resolve_with(ROOT, &false.into(), |_| Some(post.clone())).unwrap_err(),
            EMPTY
        );
        assert_eq!(
            resolve_with(ROOT, &false.into(), |_| None).unwrap_err(),
            RETRY
        );
        assert_eq!(
            resolve_with(ROOT, &true.into(), |_| unreachable!()).unwrap_err(),
            "Cancelado."
        );
    }

    #[test]
    fn card_gif_uses_only_trusted_mp4() {
        let mut gif = video("999");
        gif["type"] = json!("animated_gif");
        gif["video_info"]["variants"].as_array_mut().unwrap().push(
            json!({"content_type":"video/mp4","url":"https://video.twimg.com.evil/clip.mp4"}),
        );
        let mut post = tweet("123", json!([]));
        let card = json!({"component_objects":{"media_1":{"data":{"id":"key"}}},"media_entities":{"key":gif}});
        post["card"]["legacy"]["binding_values"] =
            json!([{"key":"unified_card","value":{"string_value":card.to_string()}}]);
        let entries = resolve_with(ROOT, &false.into(), |_| Some(post.clone())).unwrap();
        assert_eq!(entries[0]["formats"].as_array().unwrap().len(), 1);
        assert_eq!(entries[0]["formats"][0]["acodec"], "none");
        assert!(is_gif(&entries[0]));
    }

    #[test]
    fn fallback_requires_a_twitter_animation_path_not_a_silent_video() {
        let mut meta =
            json!({"formats":[{"url":"https://video.twimg.com/tweet_video/test.mp4?tag=1"}]});
        assert!(is_gif(&meta));
        meta["media_type"] = json!("video");
        assert!(!is_gif(&meta));
        for url in [
            "https://video.twimg.com/ext_tw_video/test.mp4",
            "https://video.twimg.com.evil/tweet_video/test.mp4",
        ] {
            assert!(!is_gif(&json!({"url":url,"acodec":"none"})));
        }
    }
}
