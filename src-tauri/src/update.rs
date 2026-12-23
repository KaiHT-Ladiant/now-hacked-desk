//! 데스크톱 자동 업데이트.
//! 서명 공개키가 비어 있으면 플러그인을 켜지 않는다. 그때는 GitHub 최신 릴리스만 확인하고,
//! 새 버전이 있으면 릴리스 페이지를 열 수 있게 안내한다.
//! 엔드포인트는 `plugins.updater.endpoints`(GitHub Releases의 latest.json)이다.
use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::{AppState, UpdateView};

pub const RELEASES_PAGE: &str = "https://github.com/KaiHT-Ladiant/now-hacked-desk/releases/latest";
const RELEASES_API: &str = "https://api.github.com/repos/KaiHT-Ladiant/now-hacked-desk/releases/latest";

pub fn pubkey(config: &tauri::Config) -> &str {
    config
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
}

pub fn configured(config: &tauri::Config) -> bool {
    !pubkey(config).is_empty()
}

/// `v1.2.3` 또는 `1.2.3` 을 숫자 세 칸으로 읽는다.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let t = s.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = t.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn fetch_latest_tag() -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("now-hacked-desk/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent
        .get(RELEASES_API)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("연결 실패: {e}"))?;
    let body = resp.into_string().map_err(|e| format!("수신 실패: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| format!("응답 해석 실패: {e}"))?;
    let tag = v.get("tag_name").and_then(|x| x.as_str()).unwrap_or("").trim();
    if tag.is_empty() {
        return Err("최신 버전 정보가 없습니다".into());
    }
    Ok(tag.trim_start_matches('v').trim_start_matches('V').to_string())
}

fn unsigned_status() -> UpdateView {
    let current = env!("CARGO_PKG_VERSION");
    match fetch_latest_tag() {
        Ok(latest) if is_newer(&latest, current) => UpdateView {
            configured: false,
            available: true,
            current: current.to_string(),
            version: latest.clone(),
            notes: String::new(),
            message: format!("새 버전 {latest}이 있습니다. 릴리스 페이지에서 받을 수 있습니다."),
        },
        Ok(_) => UpdateView::plain(false, "이미 최신 버전입니다."),
        Err(e) => UpdateView::plain(false, format!("업데이트를 확인하지 못했습니다: {e}")),
    }
}

pub async fn status(app: &AppHandle) -> UpdateView {
    if !configured(app.config()) {
        return tauri::async_runtime::spawn_blocking(unsigned_status)
            .await
            .unwrap_or_else(|_| UpdateView::plain(false, "업데이트를 확인하지 못했습니다."));
    }
    use tauri_plugin_updater::UpdaterExt;
    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => return UpdateView::plain(true, format!("업데이트를 확인하지 못했습니다: {e}")),
    };
    match updater.check().await {
        Ok(Some(update)) => {
            let view = UpdateView {
                configured: true,
                available: true,
                current: update.current_version.clone(),
                version: update.version.clone(),
                notes: update.body.clone().unwrap_or_default(),
                message: format!("{} 버전을 설치할 수 있습니다.", update.version),
            };
            *app.state::<AppState>().pending.lock().unwrap() = Some(update);
            view
        }
        Ok(None) => UpdateView::plain(true, "이미 최신 버전입니다."),
        Err(e) => UpdateView::plain(true, format!("업데이트를 확인하지 못했습니다: {e}")),
    }
}

pub async fn install(app: &AppHandle) -> Result<(), String> {
    if !configured(app.config()) {
        return Err("이 설치본은 앱 안에서 바로 설치하지 않습니다. 릴리스 페이지에서 받아 주세요.".into());
    }
    let st = app.state::<AppState>();
    if st.installing.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return Err("이미 업데이트를 설치하는 중입니다".into());
    }
    // 받기 전에 빼 두면 실패했을 때 다시 누를 수 없다. 끝날 때까지 남겨 두고, 진행 중 플래그만 막는다.
    let update = st.pending.lock().unwrap().clone();
    let Some(update) = update else {
        st.installing.store(false, Ordering::SeqCst);
        return Err("먼저 업데이트를 확인하세요".into());
    };
    if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
        st.installing.store(false, Ordering::SeqCst);
        return Err(format!("설치 실패: {e}"));
    }
    *st.pending.lock().unwrap() = None;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("1.3.1", "1.3.0"));
        assert!(is_newer("v1.4.0", "1.3.0"));
        assert!(!is_newer("1.3.0", "1.3.0"));
        assert!(!is_newer("1.2.9", "1.3.0"));
        assert_eq!(parse_version("v1.3.0"), Some((1, 3, 0)));
    }
}
