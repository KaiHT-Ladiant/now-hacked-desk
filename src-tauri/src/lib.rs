mod feed;
#[cfg(desktop)]
mod update;
#[cfg(desktop)]
mod widget;
#[cfg(target_os = "macos")]
mod macos;

use feed::Item;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::Duration;
#[cfg(desktop)]
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
#[cfg(desktop)]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
#[cfg(desktop)]
use tauri::WindowEvent;
use tauri::{AppHandle, Emitter, Manager};
#[cfg(desktop)]
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

const POLL_NORMAL: u64 = 5 * 60;
const POLL_LITE: u64 = 15 * 60;
const SEEN_CAP: usize = 1000;

fn default_opacity() -> u8 { 100 }

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    always_on_top: bool,
    lite: bool,
    /// 사용자가 라이트 모드를 직접 지정했는지 (false 이면 prefers-reduced-motion 에 따라 자동)
    lite_user_set: bool,
    /// 창 배경 투명도 (60–100). 라이트 모드에서는 화면에서 100으로 고정
    #[serde(default = "default_opacity")]
    opacity: u8,
    /// 트레이로 내려갈 때 안내 토스트를 이미 보여 줬는지
    #[serde(default)]
    tray_hint_shown: bool,
    /// 바탕화면 위젯을 켜 두었는지 (데스크톱만)
    #[serde(default)]
    widget: bool,
    /// 위젯 창의 마지막 위치 (물리 픽셀)
    #[serde(default)]
    widget_pos: Option<(i32, i32)>,
    /// 위젯 창의 마지막 크기 (논리 픽셀). 없으면 기본 크기.
    #[serde(default)]
    widget_size: Option<(f64, f64)>,
    /// "all" (기본, feed.xml) 또는 "domestic" (feed.xml?region=domestic)
    #[serde(default = "default_region")]
    region: String,
}

fn default_region() -> String {
    "all".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_on_top: false,
            lite: false,
            lite_user_set: false,
            opacity: 100,
            tray_hint_shown: false,
            widget: false,
            widget_pos: None,
            widget_size: None,
            region: default_region(),
        }
    }
}

fn clamp_opacity(v: u8) -> u8 { v.clamp(60, 100) }

#[derive(Serialize, Deserialize, Clone, Default)]
struct SeenStore {
    initialized: bool,
    ids: Vec<String>,
}

#[derive(Serialize, Clone, Default)]
struct Payload {
    items: Vec<Item>,
    new_ids: Vec<String>,
    fetched_at: i64,
    error: Option<String>,
    /// 최소 간격 때문에 요청하지 않았으면 다음 요청까지 남은 시간(ms). 0이면 제한에 걸리지 않음.
    retry_after_ms: i64,
    /// 응답 순서. 늦게 도착한 이전 결과는 화면의 간격 안내를 지우지 않는다.
    fetch_seq: u64,
    /// 이 결과가 어느 범위의 피드인지. 화면이 다른 범위를 보고 있으면 무시한다.
    scope: String,
    /// 수동 새로고침·트레이에서만 남은 시간 안내를 띄운다. 시작·범위 전환은 캐시를 그냥 보여 준다.
    show_cooldown: bool,
}

#[derive(Serialize, Clone)]
pub(crate) struct UpdateView {
    pub configured: bool,
    pub available: bool,
    pub current: String,
    pub version: String,
    pub notes: String,
    pub message: String,
}

impl UpdateView {
    pub(crate) fn plain(configured: bool, message: impl Into<String>) -> Self {
        Self {
            configured,
            available: false,
            current: env!("CARGO_PKG_VERSION").to_string(),
            version: String::new(),
            notes: String::new(),
            message: message.into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct ScopeDisk {
    #[serde(default)]
    last_fetch_ms: i64,
    #[serde(default)]
    items: Vec<Item>,
    #[serde(default)]
    etag: String,
    #[serde(default)]
    last_modified: String,
    /// 이 범위를 한 번이라도 성공적으로 받았는지. 처음에는 알림·NEW 없이 기준선만 잡는다.
    #[serde(default)]
    ready: bool,
    /// 마지막 수신 실패. 성공하면 비운다. 간격에 막힌 빈 캐시가 성공처럼 보이지 않게 한다.
    #[serde(default)]
    last_error: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct FetchDisk {
    /// 예전 한 칸 캐시. 전체 범위로 이어 받는다.
    #[serde(default)]
    last_fetch_ms: i64,
    #[serde(default)]
    items: Vec<Item>,
    #[serde(default)]
    all: Option<ScopeDisk>,
    #[serde(default)]
    domestic: Option<ScopeDisk>,
}

#[derive(Clone, Default)]
struct ScopeCache {
    last_fetch_ms: i64,
    items: Vec<Item>,
    etag: String,
    last_modified: String,
    ready: bool,
    last_error: String,
}

impl ScopeCache {
    fn from_disk(d: ScopeDisk) -> Self {
        Self {
            last_fetch_ms: d.last_fetch_ms,
            items: d.items,
            etag: d.etag,
            last_modified: d.last_modified,
            ready: d.ready,
            last_error: d.last_error,
        }
    }

    fn to_disk(&self) -> ScopeDisk {
        ScopeDisk {
            last_fetch_ms: self.last_fetch_ms,
            items: self.items.clone(),
            etag: self.etag.clone(),
            last_modified: self.last_modified.clone(),
            ready: self.ready,
            last_error: self.last_error.clone(),
        }
    }
}

struct Caches {
    all: ScopeCache,
    domestic: ScopeCache,
}

impl Caches {
    fn get(&self, scope: feed::Scope) -> &ScopeCache {
        match scope {
            feed::Scope::All => &self.all,
            feed::Scope::Domestic => &self.domestic,
        }
    }

    fn get_mut(&mut self, scope: feed::Scope) -> &mut ScopeCache {
        match scope {
            feed::Scope::All => &mut self.all,
            feed::Scope::Domestic => &mut self.domestic,
        }
    }
}

/// 예전 fetch.json(한 칸)은 전체 범위다. `all`이 있으면 그것을 쓴다.
fn caches_from_disk(disk: FetchDisk) -> Caches {
    let all = match disk.all {
        Some(scope) => ScopeCache::from_disk(scope),
        None => ScopeCache {
            last_fetch_ms: disk.last_fetch_ms,
            items: disk.items.clone(),
            etag: String::new(),
            last_modified: String::new(),
            ready: disk.last_fetch_ms > 0 || !disk.items.is_empty(),
            last_error: String::new(),
        },
    };
    let domestic = disk.domestic.map(ScopeCache::from_disk).unwrap_or_default();
    Caches { all, domestic }
}

/// 어떤 경로로 피드를 요청했는지. HTTP는 모두 fetch_and_apply 한 곳에서만 나간다.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FetchCause {
    /// 창의 새로고침 버튼. CDN 캐시를 우회한다.
    Manual,
    /// 트레이 / macOS 메뉴 막대 "지금 새로고침". CDN 캐시를 우회한다.
    Tray,
    /// 앱 시작 시 한 번
    Startup,
    /// 백그라운드 주기. CDN max-age(10분)를 그대로 둔다.
    Background,
    /// 전체/국내 전환. 그 범위의 캐시가 간격 안이면 네트워크를 치지 않는다.
    Switched,
}

pub(crate) struct AppState {
    dir: PathBuf,
    settings: Mutex<Settings>,
    seen: Mutex<SeenStore>,
    caches: Mutex<Caches>,
    fetch_seq: Mutex<u64>,
    fetch_lock: Mutex<()>,
    wake: Mutex<mpsc::Sender<()>>,
    #[cfg(desktop)]
    pin_item: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
    #[cfg(desktop)]
    widget_item: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
    /// 위젯 위치 저장 디바운스용 번호
    #[cfg(desktop)]
    widget_pos_gen: std::sync::atomic::AtomicU64,
    /// 확인만 해 둔 업데이트. 설치 버튼을 누를 때까지 받지 않는다.
    #[cfg(desktop)]
    pub(crate) pending: Mutex<Option<tauri_plugin_updater::Update>>,
    /// 설치가 진행 중이면 두 번째 받기를 거절한다. 실패하면 다시 푼다.
    #[cfg(desktop)]
    pub(crate) installing: std::sync::atomic::AtomicBool,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn load_json<T: for<'de> Deserialize<'de> + Default>(p: &PathBuf) -> T {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_json<T: Serialize>(p: &PathBuf, v: &T) {
    if let Ok(s) = serde_json::to_string(v) {
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

struct FetchedFeed {
    not_modified: bool,
    body: String,
    etag: String,
    last_modified: String,
}

fn header_string(resp: &ureq::Response, name: &str) -> String {
    resp.header(name).unwrap_or("").trim().to_string()
}

fn read_body(resp: ureq::Response) -> Result<String, String> {
    let mut buf = String::new();
    resp.into_reader()
        .take(4 * 1024 * 1024)
        .read_to_string(&mut buf)
        .map_err(|e| format!("수신 실패: {e}"))?;
    Ok(buf)
}

/// 조건부 요청(ETag, Last-Modified)을 보낸다. 저장된 값이 없으면 헤더를 빼 둔다.
/// `bust`면 Cache-Control: no-cache 도 붙인다. CDN을 실제로 빗나가게 하는 것은 호출자가 붙인 `nc` 쿼리다.
fn http_get(url: &str, etag: &str, last_modified: &str, bust: bool) -> Result<FetchedFeed, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("now-hacked-desk/", env!("CARGO_PKG_VERSION")))
        .build();
    let req = agent.get(url).set("Accept", "application/rss+xml, application/xml, text/xml, */*");
    let req = if bust {
        req.set("Cache-Control", "no-cache").set("Pragma", "no-cache")
    } else {
        req
    };
    let req = if etag.is_empty() { req } else { req.set("If-None-Match", etag) };
    let req = if last_modified.is_empty() { req } else { req.set("If-Modified-Since", last_modified) };
    match req.call() {
        Ok(resp) => {
            let etag = header_string(&resp, "etag");
            let last_modified = header_string(&resp, "last-modified");
            let body = read_body(resp)?;
            Ok(FetchedFeed { not_modified: false, body, etag, last_modified })
        }
        Err(ureq::Error::Status(304, resp)) => Ok(FetchedFeed {
            not_modified: true,
            body: String::new(),
            etag: {
                let v = header_string(&resp, "etag");
                if v.is_empty() { etag.to_string() } else { v }
            },
            last_modified: {
                let v = header_string(&resp, "last-modified");
                if v.is_empty() { last_modified.to_string() } else { v }
            },
        }),
        Err(ureq::Error::Status(code, _)) => Err(format!("응답 {code}")),
        Err(e) => Err(format!("연결 실패: {e}")),
    }
}

fn window_active(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .map(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
        .unwrap_or(false)
}

fn toast(app: &AppHandle, items: &[Item], new_ids: &[String]) {
    let news: Vec<&Item> = items.iter().filter(|i| new_ids.contains(&i.id)).collect();
    let Some(first) = news.first() else { return };
    let (title, body) = if news.len() == 1 {
        (format!("새 사건 · {}", first.category), first.title.clone())
    } else {
        (format!("새 사건 {}건", news.len()), first.title.clone())
    };
    let _ = app.notification().builder().title(title).body(body).show();
}

fn toast_cooldown(app: &AppHandle, remaining_ms: i64) {
    let _ = app
        .notification()
        .builder()
        .title("지금 털린 곳")
        .body(feed::cooldown_notice(remaining_ms))
        .show();
}

fn window_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .map(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
        .unwrap_or(false)
}

fn current_scope(app: &AppHandle) -> feed::Scope {
    feed::Scope::parse(&app.state::<AppState>().settings.lock().unwrap().region)
}

fn save_caches(dir: &PathBuf, caches: &Caches) {
    let all = caches.all.to_disk();
    save_json(
        &dir.join("fetch.json"),
        &FetchDisk {
            last_fetch_ms: all.last_fetch_ms,
            items: all.items.clone(),
            all: Some(all),
            domestic: Some(caches.domestic.to_disk()),
        },
    );
}

fn remember_ids(seen: &mut SeenStore, items: &[Item], new_ids: &[String], baseline: bool) {
    if !seen.initialized {
        seen.ids = items.iter().rev().map(|i| i.id.clone()).collect();
        seen.initialized = true;
    } else if baseline {
        let have: HashSet<String> = seen.ids.iter().cloned().collect();
        for item in items.iter().rev() {
            if !have.contains(&item.id) {
                seen.ids.push(item.id.clone());
            }
        }
    } else {
        for id in new_ids.iter().rev() {
            seen.ids.push(id.clone());
        }
    }
    if seen.ids.len() > SEEN_CAP {
        let cut = seen.ids.len() - SEEN_CAP;
        seen.ids.drain(0..cut);
    }
}

fn next_seq(st: &AppState) -> u64 {
    let mut n = st.fetch_seq.lock().unwrap();
    *n += 1;
    *n
}

fn announce_new(cause: FetchCause) -> bool {
    !matches!(cause, FetchCause::Manual | FetchCause::Switched)
}

fn show_cooldown(cause: FetchCause) -> bool {
    matches!(cause, FetchCause::Manual | FetchCause::Tray)
}

fn bust_cache(cause: FetchCause) -> bool {
    matches!(cause, FetchCause::Manual | FetchCause::Tray)
}

fn empty_payload(scope: feed::Scope, seq: u64) -> Payload {
    Payload { scope: scope.as_str().to_string(), fetch_seq: seq, ..Payload::default() }
}

/// 피드를 받아 새 항목을 판별하고 seen 저장. 직렬화됨.
/// 수동 버튼, 트레이/macOS 메뉴 막대, 시작, 범위 전환, 백그라운드가 모두 이 함수만 호출한다.
/// 범위마다 마지막 HTTP 이후 5분이 지나기 전에는 네트워크 요청을 만들지 않는다.
fn fetch_and_apply(app: &AppHandle, cause: FetchCause, scope: feed::Scope) -> Payload {
    let st = app.state::<AppState>();
    let _g = st.fetch_lock.lock().unwrap();
    let seq = next_seq(&st);
    let now = now_ms();
    let (mut gate_at, cached, etag, last_modified, ready, last_error) = {
        let caches = st.caches.lock().unwrap();
        let slot = caches.get(scope);
        (
            slot.last_fetch_ms,
            slot.items.clone(),
            slot.etag.clone(),
            slot.last_modified.clone(),
            slot.ready,
            slot.last_error.clone(),
        )
    };
    let mut gate = feed::FetchGate { last_fetch_ms: gate_at };
    if let Err(remaining) = gate.try_acquire(now) {
        // 시계가 저장된 시각보다 뒤면 게이트가 기준을 지금으로 옮긴다. 그 시각을 남겨야
        // 5분을 기다려도 같은 미래 시각에 다시 막히지 않는다.
        let rebased = gate.last_fetch_ms != gate_at;
        if rebased {
            gate_at = gate.last_fetch_ms;
            st.caches.lock().unwrap().get_mut(scope).last_fetch_ms = gate_at;
            save_caches(&st.dir, &st.caches.lock().unwrap());
        }
        if matches!(cause, FetchCause::Tray) && !window_visible(app) {
            toast_cooldown(app, remaining);
        }
        // 실패 직후 간격에 걸린 빈 범위는 성공한 빈 목록처럼 보이지 않게 오류를 남긴다.
        let blocked_empty = cached.is_empty() && !ready;
        let error = if blocked_empty {
            Some(if last_error.is_empty() {
                "이 범위를 아직 받지 못했습니다".to_string()
            } else {
                last_error
            })
        } else {
            None
        };
        return Payload {
            items: cached,
            new_ids: vec![],
            fetched_at: gate_at,
            error,
            retry_after_ms: remaining,
            fetch_seq: seq,
            scope: scope.as_str().to_string(),
            show_cooldown: show_cooldown(cause) || blocked_empty,
        };
    }
    {
        let mut caches = st.caches.lock().unwrap();
        caches.get_mut(scope).last_fetch_ms = gate.last_fetch_ms;
        save_caches(&st.dir, &caches);
    }

    let bust = bust_cache(cause);
    let url = scope.url(bust.then_some(now));
    // 수동/트레이만 `nc`로 CloudFront(max-age=600)를 빗나간다. 조건부 헤더는 원본이 ETag를 줄 때 304로 끝난다.
    let fetched = match http_get(&url, &etag, &last_modified, bust) {
        Ok(v) => v,
        Err(e) => {
            {
                let mut caches = st.caches.lock().unwrap();
                caches.get_mut(scope).last_error = e.clone();
                save_caches(&st.dir, &caches);
            }
            return Payload {
                items: cached,
                new_ids: vec![],
                fetched_at: now_ms(),
                error: Some(e),
                retry_after_ms: 0,
                fetch_seq: seq,
                scope: scope.as_str().to_string(),
                show_cooldown: false,
            };
        }
    };
    if fetched.not_modified {
        let mut caches = st.caches.lock().unwrap();
        let slot = caches.get_mut(scope);
        if !fetched.etag.is_empty() {
            slot.etag = fetched.etag;
        }
        if !fetched.last_modified.is_empty() {
            slot.last_modified = fetched.last_modified;
        }
        slot.last_error.clear();
        let items = slot.items.clone();
        save_caches(&st.dir, &caches);
        return Payload {
            items,
            new_ids: vec![],
            fetched_at: now_ms(),
            error: None,
            retry_after_ms: 0,
            fetch_seq: seq,
            scope: scope.as_str().to_string(),
            show_cooldown: false,
        };
    }

    match feed::parse_feed(&fetched.body) {
        Ok(items) => {
            let mut seen = st.seen.lock().unwrap();
            let set: HashSet<String> = seen.ids.iter().cloned().collect();
            // 앱을 처음 켜거나, 이 범위를 처음 받을 때는 기준선만 잡고 알림/NEW 를 내지 않는다.
            let baseline = !seen.initialized || !ready;
            let new_ids = if baseline { Vec::new() } else { feed::diff_new(&items, &set) };
            remember_ids(&mut seen, &items, &new_ids, baseline);
            save_json(&st.dir.join("seen.json"), &*seen);
            drop(seen);
            {
                let mut caches = st.caches.lock().unwrap();
                let slot = caches.get_mut(scope);
                slot.items = items.clone();
                slot.ready = true;
                slot.last_error.clear();
                if !fetched.etag.is_empty() {
                    slot.etag = fetched.etag;
                }
                if !fetched.last_modified.is_empty() {
                    slot.last_modified = fetched.last_modified;
                }
                save_caches(&st.dir, &caches);
            }
            if announce_new(cause) && !new_ids.is_empty() && !window_active(app) {
                toast(app, &items, &new_ids);
            }
            Payload {
                items,
                new_ids,
                fetched_at: now_ms(),
                error: None,
                retry_after_ms: 0,
                fetch_seq: seq,
                scope: scope.as_str().to_string(),
                show_cooldown: false,
            }
        }
        Err(e) => {
            {
                let mut caches = st.caches.lock().unwrap();
                caches.get_mut(scope).last_error = e.clone();
                save_caches(&st.dir, &caches);
            }
            Payload {
                items: cached,
                new_ids: vec![],
                fetched_at: now_ms(),
                error: Some(e),
                retry_after_ms: 0,
                fetch_seq: seq,
                scope: scope.as_str().to_string(),
                show_cooldown: false,
            }
        }
    }
}

fn emit_feed_if_current(app: &AppHandle, scope: feed::Scope, payload: Payload) {
    if current_scope(app) != scope {
        return;
    }
    if payload.show_cooldown || payload.retry_after_ms == 0 || payload.error.is_some() {
        let _ = app.emit("feed", payload);
    }
}

/// 백그라운드 대기 시간. 일반 5분, 라이트 15분. 둘 다 최소 간격(5분) 이상이다.
fn poll_interval_secs(lite: bool) -> u64 {
    if lite { POLL_LITE } else { POLL_NORMAL }
}

#[cfg(desktop)]
fn poll_secs(app: &AppHandle) -> u64 {
    poll_interval_secs(app.state::<AppState>().settings.lock().unwrap().lite)
}

#[cfg(desktop)]
fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        #[cfg(target_os = "macos")]
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        #[cfg(not(target_os = "macos"))]
        let _ = w.set_skip_taskbar(false);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        #[cfg(target_os = "macos")]
        macos::request_notifications();
    }
}

/// 트레이로 숨기고 작업 표시줄에서 뺀다. 처음 한 번만 안내 토스트를 띄운다.
#[cfg(desktop)]
fn hide_to_tray(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let visible = w.is_visible().unwrap_or(false);
    let minimized = w.is_minimized().unwrap_or(false);
    let hint = {
        let st = app.state::<AppState>();
        let mut s = st.settings.lock().unwrap();
        if !s.tray_hint_shown && (visible || minimized) {
            s.tray_hint_shown = true;
            save_json(&st.dir.join("settings.json"), &*s);
            true
        } else {
            false
        }
    };
    #[cfg(target_os = "macos")]
    if minimized {
        let _ = w.unminimize();
    }
    let _ = w.hide();
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = w.set_skip_taskbar(true);
        let _ = w.unminimize();
    }
    if hint {
        let _ = app
            .notification()
            .builder()
            .title("지금 털린 곳")
            .body("트레이에서 계속 실행 중입니다")
            .show();
    }
}

#[cfg(mobile)]
fn hide_to_tray(_app: &AppHandle) {}

#[cfg(desktop)]
fn toggle_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
            hide_to_tray(app);
        } else {
            show_window(app);
        }
    }
}

#[derive(Serialize, Clone)]
struct SettingsView {
    always_on_top: bool,
    lite: bool,
    lite_user_set: bool,
    autostart: bool,
    version: &'static str,
    poll_minutes: u64,
    opacity: u8,
    widget: bool,
    region: String,
    updater: bool,
}

fn settings_view(app: &AppHandle) -> SettingsView {
    let s = app.state::<AppState>().settings.lock().unwrap().clone();
    SettingsView {
        always_on_top: s.always_on_top,
        lite: s.lite,
        lite_user_set: s.lite_user_set,
        #[cfg(desktop)]
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        #[cfg(mobile)]
        autostart: false,
        version: env!("CARGO_PKG_VERSION"),
        poll_minutes: poll_interval_secs(s.lite) / 60,
        opacity: clamp_opacity(s.opacity),
        widget: cfg!(desktop) && s.widget,
        region: feed::Scope::parse(&s.region).as_str().to_string(),
        #[cfg(desktop)]
        updater: update::configured(app.config()),
        #[cfg(not(desktop))]
        updater: false,
    }
}

fn emit_settings(app: &AppHandle) {
    let _ = app.emit("settings", settings_view(app));
}

fn apply_pin(app: &AppHandle, on: bool) {
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock().unwrap();
        s.always_on_top = on;
        save_json(&st.dir.join("settings.json"), &*s);
    }
    #[cfg(desktop)]
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(on);
    }
    #[cfg(desktop)]
    if let Some(item) = st.pin_item.lock().unwrap().as_ref() {
        let _ = item.set_checked(on);
    }
    emit_settings(app);
}

/// 위젯을 켜고 끈다. 설정에 남기고, 트레이 체크 표시와 설정 화면을 맞춘다.
#[cfg(desktop)]
fn apply_widget(app: &AppHandle, on: bool) -> Result<(), String> {
    let st = app.state::<AppState>();
    let (pos, size) = {
        let mut s = st.settings.lock().unwrap();
        s.widget = on;
        save_json(&st.dir.join("settings.json"), &*s);
        (s.widget_pos, s.widget_size)
    };
    let r = if on { widget::open(app, pos, size).map_err(|e| e.to_string()) } else { widget::close(app); Ok(()) };
    if r.is_err() {
        let mut s = st.settings.lock().unwrap();
        s.widget = false;
        save_json(&st.dir.join("settings.json"), &*s);
    }
    let checked = st.settings.lock().unwrap().widget;
    if let Some(item) = st.widget_item.lock().unwrap().as_ref() {
        let _ = item.set_checked(checked);
    }
    emit_settings(app);
    r
}

/// 위젯을 끌어 옮기거나 크기를 바꾸면 이벤트가 연달아 온다. 마지막 값만 0.6초 뒤에 저장한다.
#[cfg(desktop)]
fn remember_widget_geom(app: &AppHandle) {
    use std::sync::atomic::Ordering;
    let st = app.state::<AppState>();
    let gen = st.widget_pos_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(600));
        let st = a.state::<AppState>();
        if st.widget_pos_gen.load(Ordering::SeqCst) == gen {
            let s = st.settings.lock().unwrap();
            save_json(&st.dir.join("settings.json"), &*s);
        }
    });
}

#[cfg(desktop)]
fn remember_widget_pos(app: &AppHandle, x: i32, y: i32) {
    app.state::<AppState>().settings.lock().unwrap().widget_pos = Some((x, y));
    remember_widget_geom(app);
}

#[cfg(desktop)]
fn remember_widget_size(app: &AppHandle, width: f64, height: f64) {
    if width.is_finite() && height.is_finite() && width >= 1.0 && height >= 1.0 {
        app.state::<AppState>().settings.lock().unwrap().widget_size = Some((width, height));
        remember_widget_geom(app);
    }
}

#[derive(Serialize, Clone)]
struct WidgetView {
    items: Vec<Item>,
    lite: bool,
    fetched_at: i64,
}

/// 위젯 창이 읽는 목록. 본 앱이 받아 둔 것만 돌려준다. 여기서는 네트워크 요청을 하지 않는다.
#[tauri::command]
fn widget_items(app: AppHandle) -> WidgetView {
    let st = app.state::<AppState>();
    let lite = st.settings.lock().unwrap().lite;
    #[cfg(desktop)]
    let n = widget::item_count(lite);
    #[cfg(mobile)]
    let n = 30;
    let scope = feed::Scope::parse(&st.settings.lock().unwrap().region);
    let caches = st.caches.lock().unwrap();
    let slot = caches.get(scope);
    let items = slot.items.iter().take(n).cloned().collect();
    let fetched_at = slot.last_fetch_ms;
    WidgetView { items, lite, fetched_at }
}

#[tauri::command]
fn set_widget(app: AppHandle, on: bool) -> Result<(), String> {
    #[cfg(desktop)]
    return apply_widget(&app, on);
    #[cfg(mobile)]
    {
        let _ = (app, on);
        Ok(())
    }
}

#[tauri::command]
fn widget_open_app(app: AppHandle) {
    #[cfg(desktop)]
    show_window(&app);
    #[cfg(mobile)]
    let _ = app;
}

#[tauri::command]
fn is_mobile() -> bool {
    cfg!(mobile)
}

#[tauri::command]
fn get_settings(app: AppHandle) -> SettingsView {
    settings_view(&app)
}

#[tauri::command]
fn set_pin(app: AppHandle, on: bool) {
    apply_pin(&app, on);
}

/// user=false: prefers-reduced-motion 에 따른 자동 설정, user=true: 사용자가 직접 토글
#[tauri::command]
fn set_lite(app: AppHandle, on: bool, user: bool) {
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock().unwrap();
        s.lite = on;
        if user {
            s.lite_user_set = true;
        }
        save_json(&st.dir.join("settings.json"), &*s);
    }
    let _ = st.wake.lock().unwrap().send(());
    #[cfg(desktop)]
    widget::fit(&app, on);
    emit_settings(&app);
}

#[tauri::command]
fn set_opacity(app: AppHandle, value: u8) {
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock().unwrap();
        s.opacity = clamp_opacity(value);
        save_json(&st.dir.join("settings.json"), &*s);
    }
    emit_settings(&app);
}

#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let mgr = app.autolaunch();
        let r = if on { mgr.enable() } else { mgr.disable() };
        r.map_err(|e| e.to_string())?;
        emit_settings(&app);
    }
    #[cfg(mobile)]
    {
        let _ = (app, on);
    }
    Ok(())
}

#[tauri::command]
fn set_region(app: AppHandle, region: String) {
    let scope = feed::Scope::parse(&region);
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock().unwrap();
        s.region = scope.as_str().to_string();
        save_json(&st.dir.join("settings.json"), &*s);
    }
    emit_settings(&app);
}

#[tauri::command]
async fn refresh(app: AppHandle, startup: bool, switched: bool) -> Payload {
    let a = app.clone();
    let cause = if switched {
        FetchCause::Switched
    } else if startup {
        FetchCause::Startup
    } else {
        FetchCause::Manual
    };
    let p = tauri::async_runtime::spawn_blocking(move || {
        let scope = current_scope(&a);
        fetch_and_apply(&a, cause, scope)
    })
    .await
    .unwrap_or_else(|_| empty_payload(feed::Scope::All, 0));
    // 창의 버튼과 시작 시 요청은 결과를 호출한 창에만 돌려준다. 위젯에는 다시 읽으라고만 알린다.
    #[cfg(desktop)]
    let _ = app.emit_to(widget::LABEL, "widget-refresh", ());
    p
}

#[tauri::command]
async fn update_status(app: AppHandle) -> UpdateView {
    #[cfg(desktop)]
    {
        update::status(&app).await
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        UpdateView::plain(false, "모바일 설치본은 자동 업데이트를 쓰지 않습니다.")
    }
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        update::install(&app).await
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("모바일 설치본은 자동 업데이트를 쓰지 않습니다".into())
    }
}

#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    let allowed = feed::is_openable(&url)
        || {
            #[cfg(desktop)]
            {
                url == update::RELEASES_PAGE
            }
            #[cfg(not(desktop))]
            {
                false
            }
        };
    if !allowed {
        return Err("허용되지 않는 링크".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn win_minimize(app: AppHandle) {
    hide_to_tray(&app);
}

#[tauri::command]
fn win_hide(app: AppHandle) {
    hide_to_tray(&app);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg(target_os = "ios")]
fn ios_debug_line(line: &str) {
    eprintln!("{line}");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("now-hacked-ios-debug.log"))
    {
        use std::io::Write;
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(target_os = "ios")]
fn reveal_ios_windows() {
    use objc2::MainThreadMarker;
    use objc2_ui_kit::{UIApplication, UIColor, UIScreen, UIWindowScene};
    let Some(mtm) = MainThreadMarker::new() else {
        ios_debug_line("mobile-window reveal skipped: not the main thread");
        return;
    };
    let application = UIApplication::sharedApplication(mtm);
    let bounds = UIScreen::mainScreen(mtm).bounds();
    ios_debug_line(&format!(
        "mobile-window applicationState={:?} screen={}x{}",
        application.applicationState(),
        bounds.size.width,
        bounds.size.height
    ));
    let scenes = application.connectedScenes();
    ios_debug_line(&format!("mobile-window scenes={}", scenes.count()));
    for scene in scenes.iter() {
        let Some(window_scene) = scene.downcast_ref::<UIWindowScene>() else {
            continue;
        };
        ios_debug_line(&format!(
            "mobile-window activation={:?}",
            window_scene.activationState()
        ));
        let windows = window_scene.windows();
        ios_debug_line(&format!("mobile-window scene-windows={}", windows.count()));
        for window in windows.iter() {
            let color = UIColor::colorWithRed_green_blue_alpha(12.0 / 255.0, 14.0 / 255.0, 19.0 / 255.0, 1.0);
            window.setBackgroundColor(Some(&color));
            window.setFrame(bounds);
            if let Some(vc) = window.rootViewController() {
                let Some(view) = vc.view() else { continue };
                view.setBackgroundColor(Some(&color));
                view.setFrame(bounds);
                view.setHidden(false);
                for sub in view.subviews().iter() {
                    let f = sub.frame();
                    ios_debug_line(&format!(
                        "mobile-window subview {}x{} hidden={}",
                        f.size.width,
                        f.size.height,
                        sub.isHidden()
                    ));
                    sub.setFrame(bounds);
                    sub.setHidden(false);
                }
            }
            window.setHidden(false);
            window.makeKeyAndVisible();
        }
    }
}

#[cfg(target_os = "ios")]
fn open_ios_window(app: &tauri::AppHandle) {
    ios_debug_line("open_ios_window");
    if app.get_webview_window("main").is_none() {
        if let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() {
            match tauri::WebviewWindowBuilder::from_config(app, &cfg) {
                Ok(builder) => match builder.build() {
                    Ok(_) => ios_debug_line("window built"),
                    Err(e) => ios_debug_line(&format!("window build error: {e}")),
                },
                Err(e) => ios_debug_line(&format!("window config error: {e}")),
            }
        }
    }
    reveal_ios_windows();
}

#[cfg(target_os = "ios")]
fn schedule_ios_reveal(app: tauri::AppHandle) {
    use block2::RcBlock;
    if let Ok(dir) = app.path().app_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("now-hacked-ios-debug.log"), "scheduled\n");
    }
    // dispatch_get_main_queue() 는 SDK 매크로라 심볼이 없다. 실제 큐는 _dispatch_main_q 이다.
    unsafe extern "C" {
        static _dispatch_main_q: u8;
        fn dispatch_async(queue: *const u8, block: &block2::Block<dyn Fn()>);
    }
    let queue = std::ptr::addr_of!(_dispatch_main_q) as usize;
    let block = RcBlock::new(move || {
        let queue = queue as *const u8;
        open_ios_window(&app);
        let app2 = app.clone();
        let again = RcBlock::new(move || open_ios_window(&app2));
        unsafe {
            dispatch_async(queue, &again);
        }
        std::mem::forget(again);
    });
    unsafe {
        dispatch_async(queue as *const u8, &block);
    }
    std::mem::forget(block);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let ctx = tauri::generate_context!();
    #[cfg(desktop)]
    let updater_on = update::configured(ctx.config());
    let b = tauri::Builder::default();
    #[cfg(desktop)]
    let b = b
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])));
    // 공개키가 없으면 플러그인을 올리지 않는다. 빈 키로 초기화하면 앱이 뜨지 않는다.
    #[cfg(desktop)]
    let b = if updater_on {
        b.plugin(tauri_plugin_updater::Builder::new().build())
    } else {
        b
    };
    b.plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            is_mobile, get_settings, set_pin, set_lite, set_opacity, set_autostart, refresh, set_region, update_status, install_update, open_link, win_minimize, win_hide, quit_app,
            widget_items, set_widget, widget_open_app
        ])
        .setup(move |app| {
            #[cfg(desktop)]
            let handle = app.handle().clone();
            let dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("now-hacked-desk"));
            let _ = std::fs::create_dir_all(&dir);
            let settings: Settings = load_json(&dir.join("settings.json"));
            let seen: SeenStore = load_json(&dir.join("seen.json"));
            let disk: FetchDisk = load_json(&dir.join("fetch.json"));
            let (tx, rx) = mpsc::channel::<()>();
            #[cfg(mobile)]
            drop(rx);
            app.manage(AppState {
                dir,
                settings: Mutex::new(settings.clone()),
                seen: Mutex::new(seen),
                caches: Mutex::new(caches_from_disk(disk)),
                fetch_seq: Mutex::new(0),
                fetch_lock: Mutex::new(()),
                wake: Mutex::new(tx),
                #[cfg(desktop)]
                pin_item: Mutex::new(None),
                #[cfg(desktop)]
                widget_item: Mutex::new(None),
                #[cfg(desktop)]
                widget_pos_gen: std::sync::atomic::AtomicU64::new(0),
                #[cfg(desktop)]
                pending: Mutex::new(None),
                #[cfg(desktop)]
                installing: std::sync::atomic::AtomicBool::new(false),
            });

            #[cfg(mobile)]
            {
                // 앱이 떠 있는 동안만 알림을 쓴다. 백그라운드 서비스는 두지 않는다.
                let _ = app.notification().request_permission();
                for win in &app.config().app.windows {
                    eprintln!(
                        "mobile-window label={} transparent={} visible={} fullscreen={}",
                        win.label, win.transparent, win.visible, win.fullscreen
                    );
                }
                // 데스크톱은 창을 숨긴 채 만들고 나중에 show() 한다. iOS는 그 호출이 없으면 웹뷰가 빈 채로 남는다.
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                }
                // 장면이 연결된 뒤에야 makeKeyAndVisible 이 먹는다. setup 은 그 전이라 다음 런루프에서 다시 연다.
                #[cfg(target_os = "ios")]
                schedule_ios_reveal(app.handle().clone());
            }

            // 트레이 (데스크톱만. macOS 메뉴 막대도 같은 경로)
            #[cfg(desktop)]
            {
            let m_toggle = MenuItem::with_id(app, "toggle", "보이기 / 숨기기", true, None::<&str>)?;
            let m_refresh = MenuItem::with_id(app, "refresh", "지금 새로고침", true, None::<&str>)?;
            let m_update = MenuItem::with_id(app, "update", "업데이트 확인", true, None::<&str>)?;
            let m_pin = CheckMenuItem::with_id(app, "pin", "항상 위에", true, settings.always_on_top, None::<&str>)?;
            let m_widget = CheckMenuItem::with_id(app, "widget", "바탕화면 위젯", true, settings.widget, None::<&str>)?;
            let m_quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&m_toggle, &m_refresh, &m_update, &m_pin, &m_widget, &m_quit])?;
            *app.state::<AppState>().pin_item.lock().unwrap() = Some(m_pin.clone());
            *app.state::<AppState>().widget_item.lock().unwrap() = Some(m_widget.clone());
            let tray = TrayIconBuilder::with_id("main");
            #[cfg(target_os = "macos")]
            let tray = tray.icon_templated(tauri::include_image!("icons/menu-template.png"));
            #[cfg(not(target_os = "macos"))]
            let tray = tray.icon(app.default_window_icon().cloned().ok_or("no icon")?);
            tray
                .tooltip("지금 털린 곳")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "toggle" => toggle_window(app),
                    // Windows/Linux 트레이와 macOS 메뉴 막대가 같은 "지금 새로고침" 항목을 쓴다.
                    "refresh" => {
                        let a = app.clone();
                        std::thread::spawn(move || {
                            let scope = current_scope(&a);
                            let p = fetch_and_apply(&a, FetchCause::Tray, scope);
                            emit_feed_if_current(&a, scope, p);
                            let _ = a.emit_to(widget::LABEL, "widget-refresh", ());
                        });
                    }
                    "update" => {
                        let a = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let view = update::status(&a).await;
                            let hidden = !window_visible(&a);
                            if hidden {
                                let _ = a.notification().builder().title("지금 털린 곳").body(view.message.clone()).show();
                            }
                            let _ = a.emit("update", view);
                        });
                    }
                    "pin" => {
                        let on = !app.state::<AppState>().settings.lock().unwrap().always_on_top;
                        apply_pin(app, on);
                    }
                    "widget" => {
                        let on = !app.state::<AppState>().settings.lock().unwrap().widget;
                        let _ = apply_widget(app, on);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        toggle_window(tray.app_handle());
                    }
                })
                .build(app)?;
            }

            // 창
            #[cfg(desktop)]
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_always_on_top(settings.always_on_top);
                #[cfg(target_os = "macos")]
                macos::observe_minimize(&w)?;
                let hidden = std::env::args().any(|a| a == "--hidden");
                #[cfg(target_os = "macos")]
                if hidden {
                    handle.set_activation_policy(tauri::ActivationPolicy::Accessory)?;
                }
                if !hidden {
                    w.show()?;
                    #[cfg(target_os = "macos")]
                    macos::request_notifications();
                }
            }

            // 바탕화면 위젯. 자동 실행(--hidden)으로 켜져도 위젯은 바로 보인다.
            #[cfg(desktop)]
            if settings.widget {
                if let Err(e) = widget::open(&handle, settings.widget_pos, settings.widget_size) {
                    eprintln!("widget open failed: {e}");
                }
            }

            // 백그라운드 폴링은 데스크톱만. 모바일은 포그라운드와 당겨서 새로고침만 쓰고, 서비스는 두지 않는다.
            #[cfg(desktop)]
            {
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let view = update::status(&h).await;
                    if view.available {
                        let _ = h.emit("update", view);
                    }
                });
            }
            // 백그라운드 폴링은 데스크톱만. 지금 보고 있는 범위만 받는다.
            // 모바일은 포그라운드와 당겨서 새로고침만 쓰고, 서비스는 두지 않는다.
            #[cfg(desktop)]
            std::thread::spawn(move || loop {
                match rx.recv_timeout(Duration::from_secs(poll_secs(&handle))) {
                    Ok(()) => continue, // 설정 변경 → 주기 다시 계산
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let scope = current_scope(&handle);
                        let p = fetch_and_apply(&handle, FetchCause::Background, scope);
                        if p.retry_after_ms > 0 {
                            let extra = Duration::from_millis(p.retry_after_ms.max(0) as u64);
                            match rx.recv_timeout(extra) {
                                Ok(()) => continue,
                                Err(mpsc::RecvTimeoutError::Timeout) => {
                                    let scope = current_scope(&handle);
                                    let p2 = fetch_and_apply(&handle, FetchCause::Background, scope);
                                    if p2.retry_after_ms == 0 {
                                        emit_feed_if_current(&handle, scope, p2);
                                    }
                                }
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        } else {
                            emit_feed_if_current(&handle, scope, p);
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(desktop)]
            if window.label() == widget::LABEL {
                match event {
                    WindowEvent::Moved(p) => remember_widget_pos(window.app_handle(), p.x, p.y),
                    WindowEvent::Resized(s) => {
                        let scale = window.scale_factor().unwrap_or(1.0);
                        remember_widget_size(
                            window.app_handle(),
                            s.width as f64 / scale,
                            s.height as f64 / scale,
                        );
                    }
                    // Alt+F4 등으로 닫으면 위젯을 끈 것으로 본다
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = apply_widget(window.app_handle(), false);
                    }
                    _ => {}
                }
                return;
            }
            #[cfg(desktop)]
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    hide_to_tray(window.app_handle());
                }
                // Win+Down, 작업 표시줄 최소화 등 OS 최소화 → 트레이
                WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                    if window.is_minimized().unwrap_or(false) {
                        hide_to_tray(window.app_handle());
                    }
                }
                _ => {}
            }
            #[cfg(mobile)]
            let _ = (window, event);
        })
        .run(ctx)
        .expect("error while running app");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_poll_is_five_or_fifteen_minutes() {
        assert_eq!(POLL_NORMAL, 5 * 60);
        assert_eq!(POLL_LITE, 15 * 60);
        assert_eq!(poll_interval_secs(false), POLL_NORMAL);
        assert_eq!(poll_interval_secs(true), POLL_LITE);
        let min_secs = (feed::MIN_FETCH_INTERVAL_MS / 1000) as u64;
        assert_eq!(min_secs, 5 * 60);
        assert!(poll_interval_secs(false) >= min_secs);
        assert!(poll_interval_secs(true) >= min_secs);
        assert_eq!(poll_interval_secs(false) / 60, 5);
        assert_eq!(poll_interval_secs(true) / 60, 15);
    }

    #[test]
    fn fetch_disk_roundtrip_keeps_the_stamp() {
        let disk = FetchDisk { last_fetch_ms: 1_700_000_000_000, items: vec![], ..FetchDisk::default() };
        let s = serde_json::to_string(&disk).unwrap();
        let back: FetchDisk = serde_json::from_str(&s).unwrap();
        assert_eq!(back.last_fetch_ms, disk.last_fetch_ms);
        let partial: FetchDisk = serde_json::from_str(r#"{"last_fetch_ms":42}"#).unwrap();
        assert_eq!(partial.last_fetch_ms, 42);
        assert!(partial.items.is_empty());
        assert!(partial.all.is_none() && partial.domestic.is_none());
    }

    #[test]
    fn legacy_fetch_disk_becomes_the_all_scope() {
        let legacy: FetchDisk = serde_json::from_str(r#"{"last_fetch_ms":42,"items":[]}"#).unwrap();
        let caches = caches_from_disk(legacy);
        assert_eq!(caches.all.last_fetch_ms, 42);
        assert!(caches.all.ready, "예전 캐시는 이미 받아 본 전체 범위다");
        assert!(!caches.domestic.ready);
        assert_eq!(caches.domestic.last_fetch_ms, 0);
        let fresh = caches_from_disk(FetchDisk::default());
        assert!(!fresh.all.ready);
        assert_eq!(feed::Scope::parse("domestic").as_str(), "domestic");
        assert_eq!(feed::Scope::parse("").as_str(), "all");
    }

    #[test]
    fn every_fetch_path_goes_through_the_gate() {
        let src = include_str!("lib.rs");
        // 수동/시작 명령, 트레이(macOS 메뉴 막대 포함), 백그라운드 본시도, 백그라운드 재시도.
        // 검색 문자열은 이 테스트 소스에 그대로 있으면 세니까, 조각을 이어 붙인다.
        let call = ["fetch_and_apply", "(&"].concat();
        let http_fn = ["fn http", "_get("].concat();
        let http_call = ["http", "_get("].concat();
        assert_eq!(src.matches(call.as_str()).count(), 4);
        assert_eq!(src.matches(http_call.as_str()).count(), src.matches(http_fn.as_str()).count() + 1);
        for cause in ["Manual", "Tray", "Startup", "Background", "Switched"] {
            assert!(src.contains(&format!("FetchCause::{cause}")), "{cause}");
        }
        let macos = include_str!("macos.rs");
        assert!(!macos.contains("http_get"));
        assert!(!macos.contains("fetch_and_apply"));
        assert!(!macos.contains("FEED_URL"));
        assert!(src.contains("region=domestic"));
        assert!(src.contains("show_cooldown"));
    }
}

#[cfg(all(test, desktop))]
mod widget_tests {
    #[test]
    fn widget_never_fetches_and_respects_lite() {
        let src = include_str!("widget.rs");
        assert!(!src.contains("http_get"));
        assert!(!src.contains("fetch_and_apply"));
        assert!(!src.contains("FEED_URL"));
        assert_eq!(super::widget::item_count(false), super::widget::MAX_ITEMS);
        assert_eq!(super::widget::item_count(true), super::widget::MAX_ITEMS);
        assert_eq!(super::widget::items_for_height(180.0, 60.0, 30), 3);
        assert_eq!(super::widget::items_for_height(360.0, 60.0, 30), 6);
        assert_eq!(super::widget::items_for_height(50.0, 60.0, 30), 1);
        assert_eq!(super::widget::items_for_height(360.0, 60.0, 4), 4);
    }
}
