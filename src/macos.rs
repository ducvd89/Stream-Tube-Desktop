use crate::ui::app::{Route, navigate_in_current_tab, restore_window};
use gpui_kit::*;
use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindow, NSWindowButton, NSWindowStyleMask};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::OsString;
use std::path::Path;

pub fn homebrew_prefix() -> &'static Path {
    Path::new(if cfg!(target_arch = "aarch64") { "/opt/homebrew" } else { "/usr/local" })
}

/// Finder launches do not inherit the shell's Homebrew paths.
pub fn path_with_homebrew() -> Option<OsString> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<_> = std::env::split_paths(&path).filter(|dir| !dir.as_os_str().is_empty()).collect();
    let bin = homebrew_prefix().join("bin");
    if paths.contains(&bin) || !bin.is_dir() {
        return None;
    }
    paths.push(bin);
    std::env::join_paths(paths).ok()
}

pub fn native_window(window: &Window) -> Option<Retained<NSWindow>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return None };
    // SAFETY: GPUI's live AppKit window handle points to its NSView on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    view.window()
}

pub fn configure_pip_window(window: &Window) {
    if let Some(window) = native_window(window) {
        // GPUI omits the resize style for titlebar-less macOS windows.
        window.setStyleMask(window.styleMask() | NSWindowStyleMask::Resizable);
        if let Some(zoom) = window.standardWindowButton(NSWindowButton::ZoomButton) {
            zoom.setHidden(true);
        }
        window.setHidesOnDeactivate(false);
    }
}

/// Whether "Swipe between pages" is set to two fingers (System Settings → Trackpad →
/// More Gestures), as browsers check before going back and forward on a sideways swipe.
pub fn swipe_between_pages() -> bool {
    unsafe { objc2::msg_send![objc2::class!(NSEvent), isSwipeTrackingFromScrollEventsEnabled] }
}

/// Whether scrolling is "natural" (the content follows the fingers), the default.
pub fn natural_scrolling() -> bool {
    use objc2::runtime::AnyObject;
    let key = objc2_foundation::NSString::from_str("com.apple.swipescrolldirection");
    unsafe {
        let defaults: Retained<AnyObject> = objc2::msg_send![objc2::class!(NSUserDefaults), standardUserDefaults];
        let set: Option<Retained<AnyObject>> = objc2::msg_send![&defaults, objectForKey: &*key];
        set.is_none() || objc2::msg_send![&defaults, boolForKey: &*key]
    }
}

actions!(streamtube, [About, Settings, Quit, HideApp, HideOthers, Minimize, Zoom, ToggleFullScreen]);

pub fn init_menu(main_window: AnyWindowHandle, cx: &mut App) {
    use gpui_kit::component::input as ed;

    cx.on_action(move |_: &About, cx| open_settings(main_window, Route::Settings, cx));
    cx.on_action(move |_: &Settings, cx| open_settings(main_window, Route::Settings, cx));
    cx.on_action(move |_: &Quit, cx| {
        let _ = main_window.update(cx, |_, window, cx| crate::save_window_bounds(window, cx));
        crate::request_quit(cx);
    });
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(move |_: &Minimize, cx| {
        let _ = main_window.update(cx, |_, window, _| window.minimize_window());
    });
    cx.on_action(move |_: &Zoom, cx| {
        let _ = main_window.update(cx, |_, window, _| window.zoom_window());
    });
    cx.on_action(move |_: &ToggleFullScreen, cx| {
        let _ = main_window.update(cx, |_, window, cx| crate::ui::app::toggle_fullscreen(window, cx));
    });
    cx.bind_keys([
        KeyBinding::new("cmd-,", Settings, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None),
    ]);
    cx.set_menus([
        Menu::new("Stream Tube").items([
            MenuItem::action("About Stream Tube", About),
            MenuItem::separator(),
            MenuItem::action("Settings…", Settings),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Stream Tube", HideApp),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::separator(),
            MenuItem::action("Quit Stream Tube", Quit),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", ed::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", ed::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", ed::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", ed::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", ed::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", ed::SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("View").items([
            MenuItem::action("Reload Page", crate::ui::app::Reload),
            MenuItem::separator(),
            MenuItem::action("Enter Full Screen", ToggleFullScreen),
        ]),
        // AppKit fills the windows menu itself (Fill, Center, Move & Resize…). The tiling
        // shortcuts and window managers such as Swish tile through those items, with the
        // system's animation; without them the window only jumps to its new frame
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
        ]),
    ]);
}

fn open_settings(main_window: AnyWindowHandle, route: Route, cx: &mut App) {
    // A menu action can be dispatched while its originating window is being updated.
    cx.defer(move |cx| {
        let _ = main_window.update(cx, |_, window, cx| {
            restore_window(window);
            window.activate_window();
            navigate_in_current_tab(route, window, cx);
        });
    });
}
