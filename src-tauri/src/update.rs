//! 데스크톱 자동 업데이트.
//! 서명 공개키가 비어 있으면 플러그인을 켜지 않는다. 확인 명령은 그때 안내만 돌려준다.
//! 엔드포인트는 `plugins.updater.endpoints`(GitHub Releases의 latest.json)이다.
use tauri::{AppHandle, Manager};

use crate::{AppState, UpdateView};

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

pub async fn status(app: &AppHandle) -> UpdateView {
    if !configured(app.config()) {
        return UpdateView::plain(
            false,
            "자동 업데이트는 서명 공개키가 있어야 동작합니다. plugins.updater.pubkey 를 넣은 뒤 다시 빌드해야 합니다.",
        );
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
        return Err("서명 공개키가 없어 업데이트를 설치할 수 없습니다".into());
    }
    // 받기 전에 빼 두면 실패했을 때 설치 버튼이 다시 눌리지 않는다. 끝날 때까지 남겨 둔다.
    let update = app.state::<AppState>().pending.lock().unwrap().clone();
    let Some(update) = update else {
        return Err("먼저 업데이트를 확인하세요".into());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("설치 실패: {e}"))?;
    *app.state::<AppState>().pending.lock().unwrap() = None;
    app.restart();
}
