mod feed;
#[cfg(target_os = "macos")]
mod macos;

use feed::Item;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_on_top: false,
            lite: false,
            lite_user_set: false,
            opacity: 100,
            tray_hint_shown: false,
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
}

struct AppState {
    dir: PathBuf,
    settings: Mutex<Settings>,
    seen: Mutex<SeenStore>,
    latest: Mutex<Vec<Item>>,
    fetch_lock: Mutex<()>,
    wake: Mutex<mpsc::Sender<()>>,
    pin_item: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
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

/// 피드를 받아 새 항목을 판별하고 seen 저장. 직렬화됨.
fn fetch_and_apply(app: &AppHandle, allow_toast: bool) -> Payload {
    let st = app.state::<AppState>();
    let _g = st.fetch_lock.lock().unwrap();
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
            if allow_toast && !new_ids.is_empty() && !window_active(app) {
                toast(app, &items, &new_ids);
            }
            Payload { items, new_ids, fetched_at: now_ms(), error: None }
        }
        Err(e) => Payload {
            items: st.latest.lock().unwrap().clone(),
            new_ids: vec![],
            fetched_at: now_ms(),
            error: Some(e),
        },
    }
}

fn poll_secs(app: &AppHandle) -> u64 {
    if app.state::<AppState>().settings.lock().unwrap().lite { POLL_LITE } else { POLL_NORMAL }
}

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
}

fn settings_view(app: &AppHandle) -> SettingsView {
    let s = app.state::<AppState>().settings.lock().unwrap().clone();
    SettingsView {
        always_on_top: s.always_on_top,
        lite: s.lite,
        lite_user_set: s.lite_user_set,
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        version: env!("CARGO_PKG_VERSION"),
        poll_minutes: if s.lite { POLL_LITE / 60 } else { POLL_NORMAL / 60 },
        opacity: clamp_opacity(s.opacity),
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
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(on);
    }
    if let Some(item) = st.pin_item.lock().unwrap().as_ref() {
        let _ = item.set_checked(on);
    }
    emit_settings(app);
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
    let mgr = app.autolaunch();
    let r = if on { mgr.enable() } else { mgr.disable() };
    r.map_err(|e| e.to_string())?;
    emit_settings(&app);
    Ok(())
}

#[tauri::command]
async fn refresh(app: AppHandle, startup: bool) -> Payload {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || fetch_and_apply(&a, startup))
        .await
        .unwrap_or_default()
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

pub fn run() {
    let mut b = tauri::Builder::default();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        b = b.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)));
    }
    b.plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .invoke_handler(tauri::generate_handler![
            get_settings, set_pin, set_lite, set_opacity, set_autostart, refresh, open_link, win_minimize, win_hide, quit_app
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("now-hacked-desk"));
            let _ = std::fs::create_dir_all(&dir);
            let settings: Settings = load_json(&dir.join("settings.json"));
            let seen: SeenStore = load_json(&dir.join("seen.json"));
            let (tx, rx) = mpsc::channel::<()>();
            app.manage(AppState {
                dir,
                settings: Mutex::new(settings.clone()),
                seen: Mutex::new(seen),
                latest: Mutex::new(Vec::new()),
                fetch_lock: Mutex::new(()),
                wake: Mutex::new(tx),
                pin_item: Mutex::new(None),
            });

            // 트레이
            let m_toggle = MenuItem::with_id(app, "toggle", "보이기 / 숨기기", true, None::<&str>)?;
            let m_refresh = MenuItem::with_id(app, "refresh", "지금 새로고침", true, None::<&str>)?;
            let m_pin = CheckMenuItem::with_id(app, "pin", "항상 위에", true, settings.always_on_top, None::<&str>)?;
            let m_quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&m_toggle, &m_refresh, &m_pin, &m_quit])?;
            *app.state::<AppState>().pin_item.lock().unwrap() = Some(m_pin.clone());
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
                    "refresh" => {
                        let a = app.clone();
                        std::thread::spawn(move || {
                            let p = fetch_and_apply(&a, true);
                            let _ = a.emit("feed", p);
                        });
                    }
                    "pin" => {
                        let on = !app.state::<AppState>().settings.lock().unwrap().always_on_top;
                        apply_pin(app, on);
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

            // 창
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

            // 백그라운드 폴링 (창이 숨겨져 있어도 동작) — 5분(라이트 15분)
            std::thread::spawn(move || loop {
                match rx.recv_timeout(Duration::from_secs(poll_secs(&handle))) {
                    Ok(()) => continue, // 설정 변경 → 주기 다시 계산
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let p = fetch_and_apply(&handle, true);
                        let _ = handle.emit("feed", p);
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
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
        })
        .run(tauri::generate_context!())
        .expect("error while running app");
}
