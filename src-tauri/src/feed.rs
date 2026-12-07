//! RSS 파싱 · 새 항목 판별 등 순수 로직 (Tauri 비의존, 단위 테스트 가능)
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    /// guid (없으면 link)
    pub id: String,
    pub title: String,
    pub link: String,
    /// pubDate(RFC 822/GMT)를 epoch ms 로 변환한 값. 화면에서 KST 로 표시
    pub pub_ts: Option<i64>,
    pub category: String,
    pub description: String,
}

/// 태그 제거 + 최소 엔티티 디코드 + 공백 정리. (화면에서는 textContent 로만 쓰므로 이중 방어)
pub fn clean_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// http/https 링크만 허용
pub fn safe_link(s: &str) -> Option<String> {
    let t = s.trim();
    let lower = t.to_ascii_lowercase();
    if (lower.starts_with("https://") || lower.starts_with("http://")) && !t.contains(char::is_whitespace) {
        Some(t.to_string())
    } else {
        None
    }
}

/// 앱에서 열 수 있는 링크: https://now-hacked.com[/...] 만 허용
pub fn is_openable(url: &str) -> bool {
    match url.strip_prefix("https://") {
        Some(rest) => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            (host == "now-hacked.com" || host == "www.now-hacked.com") && !url.contains(char::is_whitespace)
        }
        None => false,
    }
}

pub fn parse_pub_date(s: &str) -> Option<i64> {
    let t = s.trim().replace("+0000", "GMT").replace(" UT", " GMT");
    let st = httpdate::parse_http_date(&t).ok()?;
    let d = st.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(d.as_millis() as i64)
}

pub fn parse_feed(xml: &str) -> Result<Vec<Item>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("XML 파싱 실패: {e}"))?;
    let channel = doc
        .descendants()
        .find(|n| n.has_tag_name("channel"))
        .ok_or("RSS channel 없음")?;
    let mut items = Vec::new();
    for it in channel.children().filter(|n| n.has_tag_name("item")) {
        let get = |name: &str| {
            it.children()
                .find(|n| n.has_tag_name(name))
                .and_then(|n| n.text())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let title = clean_text(&get("title"));
        let link = safe_link(&get("link")).unwrap_or_default();
        let guid = get("guid");
        let id = if !guid.is_empty() { guid } else { link.clone() };
        if id.is_empty() || title.is_empty() {
            continue;
        }
        items.push(Item {
            id,
            title,
            link,
            pub_ts: parse_pub_date(&get("pubDate")),
            category: clean_text(&get("category")),
            description: clean_text(&get("description")),
        });
    }
    if items.is_empty() {
        return Err("피드에 항목이 없습니다".into());
    }
    Ok(items)
}

/// seen 에 없는 항목의 id (피드 순서 유지)
pub fn diff_new(items: &[Item], seen: &HashSet<String>) -> Vec<String> {
    items.iter().filter(|i| !seen.contains(&i.id)).map(|i| i.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: &str = include_str!("../../tests/feed.fixture.xml");

    #[test]
    fn parses_real_feed() {
        let items = parse_feed(FIXTURE).unwrap();
        assert_eq!(items.len(), 50);
        let f = &items[0];
        assert_eq!(f.id, "https://now-hacked.com/incidents/60061");
        assert_eq!(f.link, "https://now-hacked.com/incidents/60061");
        assert_eq!(f.category, "해킹·침해");
        assert!(f.title.contains("WHI홀딩스"));
        // Mon, 07 Dec 2026 00:41:33 GMT
        assert_eq!(f.pub_ts, Some(1796604093000));
        assert!(items.iter().all(|i| i.pub_ts.is_some() && !i.category.is_empty() && !i.description.is_empty()));
    }

    #[test]
    fn diff_detects_new_items() {
        let items = parse_feed(FIXTURE).unwrap();
        let seen: HashSet<String> = items.iter().skip(3).map(|i| i.id.clone()).collect();
        let n = diff_new(&items, &seen);
        assert_eq!(n, vec![items[0].id.clone(), items[1].id.clone(), items[2].id.clone()]);
        let all: HashSet<String> = items.iter().map(|i| i.id.clone()).collect();
        assert!(diff_new(&items, &all).is_empty());
    }

    #[test]
    fn sanitizes_html_and_links() {
        let xml = r#"<rss><channel><item><title>&lt;b&gt;A&lt;/b&gt; &amp;amp; B</title><link>javascript:alert(1)</link><guid>g1</guid><description>&lt;img src=x onerror=alert(1)&gt;안녕&lt;script&gt;x&lt;/script&gt;</description></item></channel></rss>"#;
        let items = parse_feed(xml).unwrap();
        assert_eq!(items[0].id, "g1");
        assert_eq!(items[0].link, "");
        assert!(!items[0].title.contains('<'));
        assert!(!items[0].description.contains('<'));
        assert!(items[0].description.contains("안녕"));
    }

    #[test]
    fn link_policy() {
        assert!(is_openable("https://now-hacked.com/incidents/1"));
        assert!(!is_openable("https://now-hacked.com.evil.com/x"));
        assert!(!is_openable("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_openable("http://now-hacked.com/"));
    }

    #[test]
    fn rejects_garbage_and_doctype() {
        assert!(parse_feed("<html></html>").is_err());
        assert!(parse_feed("<!DOCTYPE x [<!ENTITY a \"b\">]><rss/>").is_err());
    }
}
