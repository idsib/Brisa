use std::collections::VecDeque;

pub fn parse(text: &str) -> Result<VecDeque<String>, ()> {
    let mut urls = VecDeque::new();
    for link in text.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if urls.len() == 50 || link.len() > 8192 || crate::engine::validate(link).is_err() {
            return Err(());
        }
        if !urls.iter().any(|url| url == link) {
            urls.push_back(link.to_owned());
        }
    }
    Ok(urls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_whole_batch_and_keeps_order() {
        let a = "https://youtu.be/example";
        let b = "https://x.com/NASA/status/123";
        let batch = parse(&format!(" {a}\r\n\n{b}\n{a}")).unwrap();
        assert_eq!(batch, [a, b]);
        assert!(parse(&format!("{a}\nfile:///tmp")).is_err());
        let long: String = (0..51).map(|n| format!("{a}{n}\n")).collect();
        assert!(parse(&long).is_err());
    }
}
