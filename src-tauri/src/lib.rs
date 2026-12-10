mod feed;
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

const FEED_URL: &str = "https://now-hacked.com/feed.xml";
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
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct FetchDisk {
    #[serde(default)]
    last_fetch_ms: i64,
    #[serde(default)]
    items: Vec<Item>,
}

/// 어떤 경로로 피드를 요청했는지. HTTP는 모두 fetch_and_apply 한 곳에서만 나간다.
#[derive(Clone, Copy)]
#[allow(dead_code)]
enum FetchCause {
    /// 창의 새로고침 버튼
    Manual,
    /// 트레이 / macOS 메뉴 막대 "지금 새로고침"
    Tray,
    /// 앱 시작 시 한 번
    Startup,
    /// 백그라운드 주기
    Background,
}

struct AppState {
    dir: PathBuf,
    settings: Mutex<Settings>,
    seen: Mutex<SeenStore>,
    latest: Mutex<Vec<Item>>,
    /// 마지막 피드 HTTP를 시작한 시각(epoch ms). 0이면 아직 없음. fetch_lock 안에서만 다룬다.
    last_fetch_ms: Mutex<i64>,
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

fn http_get(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("now-hacked-desk/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent.get(url).call().map_err(|e| format!("연결 실패: {e}"))?;
    let mut buf = String::new();
    resp.into_reader().take(4 * 1024 * 1024).read_to_string(&mut buf).map_err(|e| format!("수신 실패: {e}"))?;
    Ok(buf)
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

fn save_fetch(dir: &PathBuf, last_fetch_ms: i64, items: &[Item]) {
    save_json(&dir.join("fetch.json"), &FetchDisk { last_fetch_ms, items: items.to_vec() });
}

fn next_seq(st: &AppState) -> u64 {
    let mut n = st.fetch_seq.lock().unwrap();
    *n += 1;
    *n
}

fn announce_new(cause: FetchCause) -> bool {
    !matches!(cause, FetchCause::Manual)
}

/// 피드를 받아 새 항목을 판별하고 seen 저장. 직렬화됨.
/// 수동 버튼, 트레이/macOS 메뉴 막대, 시작, 백그라운드가 모두 이 함수만 호출한다.
/// 마지막 HTTP 이후 5분이 지나기 전에는 네트워크 요청을 만들지 않는다.
fn fetch_and_apply(app: &AppHandle, cause: FetchCause) -> Payload {
    let st = app.state::<AppState>();
    let _g = st.fetch_lock.lock().unwrap();
    let seq = next_seq(&st);
    let now = now_ms();
    let mut last_slot = st.last_fetch_ms.lock().unwrap();
    let mut gate = feed::FetchGate { last_fetch_ms: *last_slot };
    if let Err(remaining) = gate.try_acquire(now) {
        // 시계가 저장된 시각보다 뒤면 게이트가 기준을 지금으로 옮긴다. 그 시각을 남겨야
        // 5분을 기다려도 같은 미래 시각에 다시 막히지 않는다.
        let rebased = gate.last_fetch_ms != *last_slot;
        if rebased {
            *last_slot = gate.last_fetch_ms;
        }
        let fetched_at = *last_slot;
        drop(last_slot);
        let items = st.latest.lock().unwrap().clone();
        if rebased {
            save_fetch(&st.dir, fetched_at, &items);
        }
        // 창이 가려진 채 트레이/메뉴 막대에서 눌렀으면 알림으로 남은 시간을 보여 준다.
        if matches!(cause, FetchCause::Tray) && !window_visible(app) {
            toast_cooldown(app, remaining);
        }
        return Payload {
            items,
            new_ids: vec![],
            fetched_at,
            error: None,
            retry_after_ms: remaining,
            fetch_seq: seq,
        };
    }
    *last_slot = gate.last_fetch_ms;
    let last_ms = *last_slot;
    drop(last_slot);
    let cached = st.latest.lock().unwrap().clone();
    // 요청을 시작한 시각을 먼저 남긴다. 실패해도, 앱을 다시 켜도 5분 안에서는 다시 치지 않는다.
    save_fetch(&st.dir, last_ms, &cached);

    match http_get(FEED_URL).and_then(|x| feed::parse_feed(&x)) {
        Ok(items) => {
            let mut seen = st.seen.lock().unwrap();
            let set: HashSet<String> = seen.ids.iter().cloned().collect();
            // 최초 실행: 기준선만 잡고 알림/강조 없음
            let new_ids = if seen.initialized { feed::diff_new(&items, &set) } else { Vec::new() };
            for id in new_ids.iter().rev() {
                seen.ids.push(id.clone());
            }
            if !seen.initialized {
                seen.ids = items.iter().rev().map(|i| i.id.clone()).collect();
                seen.initialized = true;
            }
            if seen.ids.len() > SEEN_CAP {
                let cut = seen.ids.len() - SEEN_CAP;
                seen.ids.drain(0..cut);
            }
            save_json(&st.dir.join("seen.json"), &*seen);
            drop(seen);
            *st.latest.lock().unwrap() = items.clone();
            save_fetch(&st.dir, last_ms, &items);
            if announce_new(cause) && !new_ids.is_empty() && !window_active(app) {
                toast(app, &items, &new_ids);
            }
            Payload { items, new_ids, fetched_at: now_ms(), error: None, retry_after_ms: 0, fetch_seq: seq }
        }
        Err(e) => Payload {
            items: st.latest.lock().unwrap().clone(),
            new_ids: vec![],
            fetched_at: now_ms(),
            error: Some(e),
            retry_after_ms: 0,
            fetch_seq: seq,
        },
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
    let (pos, lite) = {
        let mut s = st.settings.lock().unwrap();
        s.widget = on;
        save_json(&st.dir.join("settings.json"), &*s);
        (s.widget_pos, s.lite)
    };
    let r = if on { widget::open(app, pos, lite).map_err(|e| e.to_string()) } else { widget::close(app); Ok(()) };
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

/// 위젯을 끌어 옮기면 이동 이벤트가 연달아 온다. 마지막 위치만 0.6초 뒤에 저장한다.
#[cfg(desktop)]
fn remember_widget_pos(app: &AppHandle, x: i32, y: i32) {
    use std::sync::atomic::Ordering;
    let st = app.state::<AppState>();
    st.settings.lock().unwrap().widget_pos = Some((x, y));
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
    let n = 5;
    let items = st.latest.lock().unwrap().iter().take(n).cloned().collect();
    let fetched_at = *st.last_fetch_ms.lock().unwrap();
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
async fn refresh(app: AppHandle, startup: bool) -> Payload {
    let a = app.clone();
    let cause = if startup { FetchCause::Startup } else { FetchCause::Manual };
    let p = tauri::async_runtime::spawn_blocking(move || fetch_and_apply(&a, cause))
        .await
        .unwrap_or_default();
    // 창의 버튼과 시작 시 요청은 결과를 호출한 창에만 돌려준다. 위젯에는 다시 읽으라고만 알린다.
    #[cfg(desktop)]
    let _ = app.emit_to(widget::LABEL, "widget-refresh", ());
    p
}

#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !feed::is_openable(&url) {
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
    let b = tauri::Builder::default();
    #[cfg(desktop)]
    let b = b
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])));
    b.plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            is_mobile, get_settings, set_pin, set_lite, set_opacity, set_autostart, refresh, open_link, win_minimize, win_hide, quit_app,
            widget_items, set_widget, widget_open_app
        ])
        .setup(|app| {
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
                latest: Mutex::new(disk.items),
                last_fetch_ms: Mutex::new(disk.last_fetch_ms),
                fetch_seq: Mutex::new(0),
                fetch_lock: Mutex::new(()),
                wake: Mutex::new(tx),
                #[cfg(desktop)]
                pin_item: Mutex::new(None),
                #[cfg(desktop)]
                widget_item: Mutex::new(None),
                #[cfg(desktop)]
                widget_pos_gen: std::sync::atomic::AtomicU64::new(0),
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
            let m_pin = CheckMenuItem::with_id(app, "pin", "항상 위에", true, settings.always_on_top, None::<&str>)?;
            let m_widget = CheckMenuItem::with_id(app, "widget", "바탕화면 위젯", true, settings.widget, None::<&str>)?;
            let m_quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&m_toggle, &m_refresh, &m_pin, &m_widget, &m_quit])?;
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
                            let p = fetch_and_apply(&a, FetchCause::Tray);
                            let _ = a.emit("feed", p);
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
                if let Err(e) = widget::open(&handle, settings.widget_pos, settings.lite) {
                    eprintln!("widget open failed: {e}");
                }
            }

            // 백그라운드 폴링은 데스크톱만. 모바일은 포그라운드와 당겨서 새로고침만 쓰고, 서비스는 두지 않는다.
            #[cfg(desktop)]
            std::thread::spawn(move || loop {
                match rx.recv_timeout(Duration::from_secs(poll_secs(&handle))) {
                    Ok(()) => continue, // 설정 변경 → 주기 다시 계산
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let p = fetch_and_apply(&handle, FetchCause::Background);
                        if p.retry_after_ms > 0 {
                            let extra = Duration::from_millis(p.retry_after_ms.max(0) as u64);
                            match rx.recv_timeout(extra) {
                                Ok(()) => continue,
                                Err(mpsc::RecvTimeoutError::Timeout) => {
                                    let p2 = fetch_and_apply(&handle, FetchCause::Background);
                                    if p2.retry_after_ms == 0 {
                                        let _ = handle.emit("feed", p2);
                                    }
                                }
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        } else {
                            let _ = handle.emit("feed", p);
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
        .run(tauri::generate_context!())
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
        let disk = FetchDisk { last_fetch_ms: 1_700_000_000_000, items: vec![] };
        let s = serde_json::to_string(&disk).unwrap();
        let back: FetchDisk = serde_json::from_str(&s).unwrap();
        assert_eq!(back.last_fetch_ms, disk.last_fetch_ms);
        let partial: FetchDisk = serde_json::from_str(r#"{"last_fetch_ms":42}"#).unwrap();
        assert_eq!(partial.last_fetch_ms, 42);
        assert!(partial.items.is_empty());
    }

    #[test]
    fn every_fetch_path_goes_through_the_gate() {
        let src = include_str!("lib.rs");
        // 수동/시작 명령, 트레이(macOS 메뉴 막대 포함), 백그라운드 본시도, 백그라운드 재시도.
        // 검색 문자열은 이 테스트 소스에 그대로 있으면 세니까, 조각을 이어 붙인다.
        let call = ["fetch_and_apply", "(&"].concat();
        let http = ["http_get", "(FEED_URL)"].concat();
        assert_eq!(src.matches(call.as_str()).count(), 4);
        assert_eq!(src.matches(http.as_str()).count(), 1);
        for cause in ["Manual", "Tray", "Startup", "Background"] {
            assert!(src.contains(&format!("FetchCause::{cause}")), "{cause}");
        }
        let macos = include_str!("macos.rs");
        assert!(!macos.contains("http_get"));
        assert!(!macos.contains("fetch_and_apply"));
        assert!(!macos.contains("FEED_URL"));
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
        assert_eq!(super::widget::item_count(false), 5);
        assert_eq!(super::widget::item_count(true), 3);
    }
}
