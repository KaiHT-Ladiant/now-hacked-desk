// 앱 명령도 창마다 허용 목록으로 묶는다. 위젯 창은 위젯 명령과 open_link 만 부를 수 있다.
const COMMANDS: &[&str] = &[
    "is_mobile",
    "get_settings",
    "set_pin",
    "set_lite",
    "set_opacity",
    "set_autostart",
    "refresh",
    "set_region",
    "update_status",
    "install_update",
    "open_link",
    "win_minimize",
    "win_hide",
    "quit_app",
    "widget_items",
    "set_widget",
    "widget_open_app",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
