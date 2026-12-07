use block2::RcBlock;
use objc2_app_kit::{NSWindow, NSWindowDidMiniaturizeNotification};
use objc2_foundation::{NSBundle, NSNotificationCenter};
use objc2_user_notifications::{UNAuthorizationOptions, UNUserNotificationCenter};
use std::sync::Once;

pub fn request_notifications() {
    // A standalone cargo/tauri dev executable has no notification identity.
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    static REQUEST: Once = Once::new();
    REQUEST.call_once(|| {
        let completion = RcBlock::new(|_, error: *mut objc2_foundation::NSError| {
            if !error.is_null() {
                eprintln!("macOS 알림 권한을 요청할 수 없습니다.");
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert,
                &completion,
            );
    });
}

pub fn observe_minimize(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use tauri::Manager;

    let app = window.app_handle().clone();
    let on_minimize = RcBlock::new(move |_| super::hide_to_tray(&app));
    let ns_window = window.ns_window()?.cast::<NSWindow>();
    // Called once during setup. The center retains the observer and block for the
    // lifetime of the main window. AppKit posts this window notification on the main thread.
    unsafe {
        let _observer = NSNotificationCenter::defaultCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWindowDidMiniaturizeNotification),
                Some(&*ns_window),
                None,
                &on_minimize,
            );
    }
    Ok(())
}
