//! 바탕화면 위젯 창 (Windows / Linux / macOS 공통).
//! 테두리 없는 작은 창을 바탕화면 쪽(항상 아래)에 띄운다. 작업 표시줄에는 나오지 않는다.
//! 위젯은 피드를 직접 받지 않는다. 본 앱이 받아 둔 목록만 읽고, 링크는 open_link 허용 목록을 거친다.
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "widget";
const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 392.0;
const MIN_WIDTH: f64 = 240.0;
const MIN_HEIGHT: f64 = 180.0;
const MARGIN: f64 = 24.0;
/// 위젯 창에 넘기는 최대 건수. 실제로 보여 줄 줄 수는 창 높이에 맞춰 화면에서 고른다.
pub const MAX_ITEMS: usize = 30;

/// 위젯이 읽을 수 있는 최대 건수. 라이트 모드여도 창 크기에 맞춘다.
pub fn item_count(_lite: bool) -> usize {
    MAX_ITEMS
}

/// 목록 영역 높이와 한 줄 높이로 보여 줄 건수를 고른다. 최소 1건, 최대 MAX_ITEMS.
#[cfg(test)]
pub fn items_for_height(list_height: f64, item_height: f64, total: usize) -> usize {
    if total == 0 {
        return 0;
    }
    if !(list_height > 0.0) || !(item_height > 0.0) {
        return 1.min(total);
    }
    let n = (list_height / item_height).floor() as usize;
    n.clamp(1, MAX_ITEMS).min(total)
}

/// 저장된 좌표가 지금 연결된 모니터 안에 있는지. 모니터를 뺐으면 기본 위치로 돌린다.
fn on_screen(app: &AppHandle, x: i32, y: i32) -> bool {
    let Ok(monitors) = app.available_monitors() else { return false };
    monitors.iter().any(|m| {
        let p = m.position();
        let s = m.size();
        x >= p.x - 40 && y >= p.y - 10 && x < p.x + s.width as i32 - 40 && y < p.y + s.height as i32 - 40
    })
}

fn default_position(app: &AppHandle) -> Option<PhysicalPosition<i32>> {
    let m = app.primary_monitor().ok().flatten()?;
    let scale = m.scale_factor();
    let p = m.position();
    let s = m.size();
    let x = p.x + s.width as i32 - ((WIDTH + MARGIN) * scale) as i32;
    let y = p.y + (MARGIN * 2.0 * scale) as i32;
    Some(PhysicalPosition::new(x, y))
}

fn clamp_size(size: Option<(f64, f64)>) -> (f64, f64) {
    match size {
        Some((w, h)) if w.is_finite() && h.is_finite() => (w.max(MIN_WIDTH), h.max(MIN_HEIGHT)),
        _ => (WIDTH, HEIGHT),
    }
}

/// 라이트 모드에서도 창 크기는 사용자가 정한 값을 유지한다. 줄 수는 화면에서 높이에 맞춘다.
pub fn fit(app: &AppHandle, _lite: bool) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.set_min_size(Some(tauri::LogicalSize::new(MIN_WIDTH, MIN_HEIGHT)));
    }
}

pub fn open(app: &AppHandle, saved: Option<(i32, i32)>, saved_size: Option<(f64, f64)>) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window(LABEL) {
        w.show()?;
        return Ok(());
    }
    let (width, height) = clamp_size(saved_size);
    let b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("widget.html".into()))
        .title("지금 털린 곳 위젯")
        .inner_size(width, height)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .resizable(true)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(false)
        .always_on_bottom(true)
        .focused(false)
        .visible(false);
    // macOS 투명 창은 비공개 API가 필요하다. 쓰지 않고 배경색만 어둡게 맞춘다.
    #[cfg(not(target_os = "macos"))]
    let b = b.transparent(true);
    #[cfg(target_os = "macos")]
    let b = b.background_color(tauri::window::Color(12, 14, 19, 255));
    let w = b.build()?;
    let pos = match saved {
        Some((x, y)) if on_screen(app, x, y) => Some(PhysicalPosition::new(x, y)),
        _ => default_position(app),
    };
    if let Some(p) = pos {
        let _ = w.set_position(p);
    }
    w.show()?;
    Ok(())
}

/// 끌 때는 창을 없앤다. 웹뷰 메모리를 돌려받는다.
pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}
