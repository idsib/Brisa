const HOST: &str = "music.youtube.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Song,
    Album,
    Playlist,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Song => "Canción",
            Self::Album => "Álbum",
            Self::Playlist => "Playlist",
        }
    }
}

fn url(input: &str) -> Option<url::Url> {
    let url = url::Url::parse(input).ok()?;
    (url.scheme() == "https"
        && url.host_str() == Some(HOST)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

fn has(url: &url::Url, key: &str) -> bool {
    url.query_pairs().any(|(k, v)| k == key && !v.is_empty())
}

pub fn parse(input: &str) -> Option<Kind> {
    let url = url(input)?;
    let path = url.path().trim_matches('/');
    if path == "watch" && has(&url, "v") {
        return Some(Kind::Song);
    }
    if path == "playlist" && has(&url, "list") {
        let list = url
            .query_pairs()
            .find(|(k, _)| k == "list")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default();
        return Some(if list.starts_with("OLAK5uy_") {
            Kind::Album
        } else {
            Kind::Playlist
        });
    }
    if path.starts_with("browse/") && url.path().trim_matches('/').starts_with("browse/MPRE") {
        return Some(Kind::Album);
    }
    None
}

pub fn is_collection(input: &str) -> bool {
    matches!(parse(input), Some(Kind::Album | Kind::Playlist))
}

pub fn description(input: &str) -> Option<String> {
    let kind = parse(input)?;
    Some(format!("YouTube Music  ·  {}", kind.label()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_songs_albums_and_playlists() {
        assert_eq!(
            parse("https://music.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some(Kind::Song)
        );
        assert_eq!(
            parse("https://music.youtube.com/playlist?list=OLAK5uy_abcdefghijk"),
            Some(Kind::Album)
        );
        assert_eq!(
            parse("https://music.youtube.com/playlist?list=PL1234567890"),
            Some(Kind::Playlist)
        );
        assert_eq!(
            parse("https://music.youtube.com/browse/MPREb_abcdef"),
            Some(Kind::Album)
        );
        assert!(parse("https://music.youtube.com/watch").is_none());
        assert!(parse("https://www.youtube.com/watch?v=dQw4w9WgXcQ").is_none());
        assert!(parse("http://music.youtube.com/watch?v=dQw4w9WgXcQ").is_none());
    }

    #[test]
    fn collection_flag_distinguishes_songs() {
        assert!(!is_collection(
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ"
        ));
        assert!(is_collection(
            "https://music.youtube.com/playlist?list=PL1234567890"
        ));
    }

    #[test]
    fn description_is_stable() {
        assert_eq!(
            description("https://music.youtube.com/playlist?list=PL1234567890").as_deref(),
            Some("YouTube Music  ·  Playlist")
        );
    }
}
