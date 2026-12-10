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

/// 피드 HTTP 요청 사이의 최소 간격. 모든 조회 경로가 이 값을 넘기 전에는 다시 받지 않는다.
pub const MIN_FETCH_INTERVAL_MS: i64 = 5 * 60 * 1000;

/// 마지막 네트워크 요청 시각. 0 이면 아직 요청한 적이 없다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FetchGate {
    pub last_fetch_ms: i64,
}

impl FetchGate {
    /// 지금 요청해도 되면 0, 아니면 기다려야 하는 시간(ms).
    pub fn remaining_ms(&self, now_ms: i64) -> i64 {
        remaining_ms(self.last_fetch_ms, now_ms, MIN_FETCH_INTERVAL_MS)
    }

    /// 허용되면 시각을 기록한다.
    /// 간격 안이면 시각을 그대로 두고 남은 시간을 돌려준다.
    /// 저장된 시각이 현재보다 미래이면 지금으로 다시 잡아, 한 간격만 기다리고 다음엔 풀리게 한다.
    pub fn try_acquire(&mut self, now_ms: i64) -> Result<(), i64> {
        let now_ms = now_ms.max(0);
        if self.last_fetch_ms <= 0 {
            self.last_fetch_ms = now_ms;
            return Ok(());
        }
        if now_ms > 0 && now_ms < self.last_fetch_ms {
            self.last_fetch_ms = now_ms;
        }
        let wait = self.remaining_ms(now_ms);
        if wait > 0 {
            Err(wait)
        } else {
            self.last_fetch_ms = now_ms;
            Ok(())
        }
    }
}

pub fn remaining_ms(last_fetch_ms: i64, now_ms: i64, min_ms: i64) -> i64 {
    if last_fetch_ms <= 0 || min_ms <= 0 {
        return 0;
    }
    if now_ms < last_fetch_ms {
        return min_ms;
    }
    let elapsed = now_ms - last_fetch_ms;
    if elapsed >= min_ms { 0 } else { min_ms - elapsed }
}

/// 남은 시간을 화면/알림에 쓸 한국어로. 1ms 라도 남으면 최소 1초로 올린다.
pub fn format_remain_ko(ms: i64) -> String {
    if ms <= 0 {
        return "0초".to_string();
    }
    let total = (ms + 999) / 1000;
    let m = total / 60;
    let s = total % 60;
    if m <= 0 {
        format!("{s}초")
    } else if s == 0 {
        format!("{m}분")
    } else {
        format!("{m}분 {s}초")
    }
}

pub fn cooldown_notice(remaining_ms: i64) -> String {
    format!(
        "아직 새로고침할 수 없습니다. {} 남았습니다. 목록은 마지막에 받은 피드입니다.",
        format_remain_ko(remaining_ms)
    )
}

/// 화면의 범위. 기본은 전체(지역 필터 없음). 국내는 사이트가 제공하는 국내 RSS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    Domestic,
}

pub const FEED_ALL: &str = "https://now-hacked.com/feed.xml";
pub const FEED_DOMESTIC: &str = "https://now-hacked.com/feed.xml?region=domestic";

impl Scope {
    pub fn parse(s: &str) -> Self {
        if s == "domestic" { Self::Domestic } else { Self::All }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Domestic => "domestic",
        }
    }

    /// `bust_ms`가 있으면 CDN(max-age=600)을 지나 원본을 다시 보게 쿼리를 붙인다.
    /// 백그라운드 폴링에는 붙이지 않는다.
    pub fn url(self, bust_ms: Option<i64>) -> String {
        let mut url = match self {
            Self::All => FEED_ALL.to_string(),
            Self::Domestic => FEED_DOMESTIC.to_string(),
        };
        if let Some(ms) = bust_ms {
            let sep = if url.contains('?') { '&' } else { '?' };
            url.push(sep);
            url.push_str("nc=");
            url.push_str(&ms.max(0).to_string());
        }
        url
    }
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

    #[test]
    fn min_interval_is_five_minutes() {
        assert_eq!(MIN_FETCH_INTERVAL_MS, 5 * 60 * 1000);
    }

    #[test]
    fn gate_blocks_until_five_minutes_elapse() {
        let mut g = FetchGate { last_fetch_ms: 0 };
        assert_eq!(g.remaining_ms(10_000), 0);
        assert!(g.try_acquire(10_000).is_ok());
        assert_eq!(g.last_fetch_ms, 10_000);

        let almost = 10_000 + MIN_FETCH_INTERVAL_MS - 1;
        assert_eq!(g.try_acquire(almost).unwrap_err(), 1);
        assert_eq!(g.last_fetch_ms, 10_000, "거절된 요청은 시각을 밀지 않는다");

        let ready = 10_000 + MIN_FETCH_INTERVAL_MS;
        assert_eq!(g.remaining_ms(ready), 0);
        assert!(g.try_acquire(ready).is_ok());
        assert_eq!(g.last_fetch_ms, ready);
    }

    #[test]
    fn future_stamp_waits_one_interval_then_allows() {
        let mut g = FetchGate { last_fetch_ms: 1_000 + 86_400_000 };
        assert_eq!(g.remaining_ms(1_000), MIN_FETCH_INTERVAL_MS);
        assert_eq!(g.try_acquire(1_000).unwrap_err(), MIN_FETCH_INTERVAL_MS);
        assert_eq!(g.last_fetch_ms, 1_000, "미래 시각은 현재로 다시 잡는다");
        // 다시 물어봐도 대기를 처음부터 재지 않는다
        assert_eq!(g.try_acquire(1_000 + 60_000).unwrap_err(), MIN_FETCH_INTERVAL_MS - 60_000);
        assert_eq!(g.last_fetch_ms, 1_000);
        assert!(g.try_acquire(1_000 + MIN_FETCH_INTERVAL_MS).is_ok());
        assert_eq!(FetchGate { last_fetch_ms: -1 }.remaining_ms(1_000), 0);
    }

    #[test]
    fn remain_korean_matches_the_notice() {
        assert_eq!(format_remain_ko(0), "0초");
        assert_eq!(format_remain_ko(-5), "0초");
        assert_eq!(format_remain_ko(1), "1초");
        assert_eq!(format_remain_ko(1000), "1초");
        assert_eq!(format_remain_ko(1001), "2초");
        assert_eq!(format_remain_ko(59_000), "59초");
        assert_eq!(format_remain_ko(60_000), "1분");
        assert_eq!(format_remain_ko(61_000), "1분 1초");
        assert_eq!(format_remain_ko(4 * 60_000 + 12_000), "4분 12초");
        assert_eq!(format_remain_ko(MIN_FETCH_INTERVAL_MS), "5분");
        assert_eq!(
            cooldown_notice(4 * 60_000 + 12_000),
            "아직 새로고침할 수 없습니다. 4분 12초 남았습니다. 목록은 마지막에 받은 피드입니다."
        );
    }

    #[test]
    fn parses_cached_live_feeds_when_present() {
        for path in ["/tmp/feed.xml", "/tmp/feed-dom.xml"] {
            let p = std::path::Path::new(path);
            if !p.exists() {
                continue;
            }
            let xml = std::fs::read_to_string(p).unwrap();
            let items = parse_feed(&xml).expect(path);
            assert!(items.len() >= 20, "{path}");
            for (i, item) in items.iter().enumerate() {
                assert!(item.id.starts_with("https://now-hacked.com/incidents/"), "{path} #{i} {}", item.id);
                assert_eq!(item.link, item.id, "{path} #{i}");
                assert!(item.pub_ts.is_some(), "{path} #{i} {}", item.title);
                assert!(!item.title.is_empty() && !item.category.is_empty() && !item.description.is_empty());
            }
        }
    }

    #[test]
    fn scope_urls_keep_all_as_default() {
        assert_eq!(Scope::parse("all"), Scope::All);
        assert_eq!(Scope::parse(""), Scope::All);
        assert_eq!(Scope::parse("nope"), Scope::All);
        assert_eq!(Scope::parse(" domestic "), Scope::All, "공백이나 다른 값은 전체");
        assert_eq!(Scope::parse("domestic"), Scope::Domestic);
        assert_eq!(Scope::All.as_str(), "all");
        assert_eq!(Scope::Domestic.as_str(), "domestic");
        assert_eq!(Scope::All.url(None), FEED_ALL);
        assert_eq!(Scope::Domestic.url(None), FEED_DOMESTIC);
        assert_eq!(Scope::All.url(Some(5)), "https://now-hacked.com/feed.xml?nc=5");
        assert_eq!(
            Scope::Domestic.url(Some(5)),
            "https://now-hacked.com/feed.xml?region=domestic&nc=5"
        );
        assert!(!Scope::All.url(None).contains("region="));
    }
}
