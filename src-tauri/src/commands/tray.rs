//! Tauri's side of close to tray: the tray icon, its menu, the window's close handler, and the two
//! commands the frontend calls.
//!
//! The decision this file serves is [`crate::tray`], which is pure and tested. Everything here is
//! adapter: it turns a click, a menu selection or an `invoke` into a call on that decision, exactly
//! as the rest of this module turns an `invoke` into a call on a resource operator. Nothing here
//! can be reached without a running event loop, which is why the decision does not live here.
//!
//! # Two trays, because Linux's is a protocol rather than a widget
//!
//! Windows and macOS get the tray Tauri builds, and its [`tauri::tray::TrayIconEvent`] reports the
//! click. Linux gets an icon Arlesh puts on the bar itself, over D-Bus, and that is not a
//! preference — it is the only way a left click can reach the app at all.
//!
//! A Linux tray is the [StatusNotifierItem] protocol: the app exports an object on the session bus
//! and the panel calls `Activate` on it when the icon is clicked. Tauri does not export that object
//! itself. It goes through `tray-icon`, which on Linux is a thin wrapper over libappindicator, and
//! **libappindicator's item has no `Activate` method** — its interface is `Scroll`,
//! `SecondaryActivate` and `XAyatanaSecondaryActivate`, and nothing else. There is no callback to
//! subscribe to and no flag to set: a panel that wants to tell Arlesh about a left click has
//! nothing to call, so `TrayIconEvent` cannot fire, and every panel falls back to opening the menu.
//!
//! Checked 2026-09-22 against `tauri` 2.11.3, `tray-icon` 0.24.1 (whose GTK backend is byte for
//! byte the same in 0.25.1, the newest release) and `libappindicator` 12.10.1 — and confirmed on
//! the bus against a running Arlesh, whose item answered `No such method "Activate"`. The upstream
//! issue is [tauri-apps/tray-icon#104]. `libayatana-appindicator` 0.6.0 does implement `Activate`,
//! but only forwards it when a GObject signal handler is attached, and neither `tray-icon` nor
//! Tauri exposes the indicator far enough to attach one.
//!
//! So on Linux [`ksni`] exports the item instead, with `ItemIsMenu` false, a real `Activate` that
//! toggles the window, and the same two-item menu. The right button still opens that menu; the
//! left button no longer has to.
//!
//! # The Windows tray
//!
//! On Windows Tauri's tray is a notification-area icon (`Shell_NotifyIcon`, through `tray-icon`'s
//! Win32 backend), and its events reach [`on_tray_icon_event`] directly — none of Linux's detour
//! is needed. What each gesture does there:
//!
//! - **Left click** arrives as `TrayIconEvent::Click { button: Left, button_state: Up }` on
//!   `WM_LBUTTONUP`, and toggles the windows exactly as Linux's `Activate` does. The press
//!   (`Down`) is ignored, so a click is acted on once. A double click is two releases and so two
//!   toggles, which leaves the windows as they were — the single click is the gesture.
//! - **Right click** opens the menu: `show_menu_on_left_click(false)` keeps the left button for
//!   the toggle, and `tray-icon` pops the menu itself on `WM_RBUTTONUP`. The menu is Tauri's
//!   ([`window_menu`]), its selections arrive through [`on_menu_event`], and it is rebuilt by
//!   [`refresh_menu`] wherever the window set changes.
//! - **Close to tray** is the same window event on every platform ([`on_window_event`]): the last
//!   window's close is turned into a hide, and a hidden window leaves the taskbar.
//! - **Quit** in the menu, or Ctrl+Q, is [`quit`], which ends the process through `app.exit`; the
//!   icon is removed with it.
//! - **A minimised window** counts as off screen. Windows reports a minimised window as visible,
//!   so without that a click on the icon would "hide" a window that is already out of sight, and
//!   showing one would leave it minimised on the taskbar. See [`on_screen`] and [`show_window`].
//! - **The mark's ink.** The taskbar follows the system's light or dark mode, and Windows 11
//!   ships light, where the white silhouette Linux uses would not show. So the mark is black on a
//!   light taskbar, read from the registry's `SystemUsesLightTheme` when the tray is built and
//!   again whenever a window reports the theme changed. See [`crate::icon::TrayBackground`].
//!
//! [StatusNotifierItem]: https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/
//! [tauri-apps/tray-icon#104]: https://github.com/tauri-apps/tray-icon/issues/104

#[cfg(not(target_os = "linux"))]
use tauri::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri::{AppHandle, Manager, Runtime, State, Window, WindowEvent};

use crate::{
    commands::windows,
    icon,
    tray::{activate_action, ActivateAction, CloseAction, ClosePreference, TrayAvailability},
};

/// The tray icon's own id, which is a different namespace from the window's label.
///
/// Internal to Tauri's tray. It is **not** the StatusNotifierItem `Id` on Linux, because bars show
/// that one: DankMaterialShell heads the item's menu with it, so an id there has to read as the
/// app's name — see `SystemTray`'s `id`.
#[cfg(not(target_os = "linux"))]
const TRAY_ID: &str = "arlesh-tray";

/// The id a per-window entry carries, with the window's label after this prefix.
///
/// Only Tauri's menu needs it; Linux's carries a callback per item. It is declared here anyway
/// because it is part of the menu's shape, which both trays share.
#[cfg(not(target_os = "linux"))]
const WINDOW_ITEM_PREFIX: &str = "window:";

/// What the two fixed menu items read on the bar. Both trays build the same menu from these.
const SHOW_LABEL: &str = "Show";
/// See [`SHOW_LABEL`].
const QUIT_LABEL: &str = "Quit";

/// Menu item ids. They are matched as strings when Tauri's menu fires, so they are named once here.
/// Linux's menu carries a callback per item instead and needs no ids.
#[cfg(not(target_os = "linux"))]
const SHOW_ITEM: &str = "show";
/// See [`SHOW_ITEM`].
#[cfg(not(target_os = "linux"))]
const QUIT_ITEM: &str = "quit";

/// Builds the tray icon and, if it went up, lets the close button start meaning "hide".
///
/// Called once from the setup hook. It also manages the [`ClosePreference`], so that the decision
/// and the surfaces that consult it are installed together — a tray whose Quit could not reach the
/// preference would leave the close handler hiding a window the user asked to be rid of.
///
/// Infallible on purpose, the same bargain [`crate::mcp::endpoint::McpEndpoint::restart`] makes
/// with an occupied port: a desktop with no tray host is an ordinary condition, and it must not take the window down with
/// it. What it costs is the feature, not the app — a preference that never hears the tray went up
/// reads as off, so closing goes on meaning quit, which is where Arlesh started.
pub fn install(app: &AppHandle) {
    let preference = ClosePreference::default();
    let availability = preference.tray_availability();

    // The tray reports its own availability from here on: Linux's host can arrive late or restart.
    if let Err(error) = build_tray(app, &availability) {
        availability.offline();
        tracing::error!(error = %error, "no tray icon; the close button keeps quitting");
    }
    app.manage(preference);
}

/// Every window's close button, and the moment a closed window stops existing.
///
/// Registered once, on the builder, rather than per window: a torn-off window is a window like any
/// other and must behave like one, and a handler attached at creation time would have to be
/// remembered by every future path that creates one.
///
/// Two events, two jobs. **CloseRequested** is where the close-to-tray decision is made, and where
/// a session that is about to lose its last window is written down while that window is still
/// there to be read. **Destroyed** is where a window that really went is taken out of the session
/// — but not during a quit, when every window is destroyed in turn and the session was already
/// saved intact.
pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    // A reply window is no part of the app's arrangement: closing one is just closing it.
    if !crate::windows::is_board_label(window.label()) {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            let is_last = windows::board_windows_of(app).len() <= 1;
            if resolve_close(app, is_last) == CloseAction::HideToTray {
                api.prevent_close();
                hide_windows(app);
                windows::snapshot(app);
                return;
            }
            // The last window closing quits: asked about like any quit while a change is stuck.
            if is_last && !quit_requested(app) && crate::commands::stuck::ask_before_quitting(app) {
                api.prevent_close();
                return;
            }
            if is_last {
                // The last window's geometry is only readable while it still exists, and the
                // destruction that follows reports no windows at all.
                windows::snapshot(app);
            }
        }
        // Windows broadcasts a change of light or dark mode to every top-level window, hidden
        // ones included, and the taskbar the tray mark sits on may just have changed colour.
        WindowEvent::ThemeChanged(_) => refresh_icon(app),
        // Not during a quit: every window is destroyed in turn, and the session was written
        // down intact before the first of them went.
        WindowEvent::Destroyed if !quit_requested(app) => {
            // Its number is free for the next window to open. See `windows::next_ordinal`.
            if let Some(ordinals) = app.try_state::<windows::Ordinals>() {
                ordinals.forget(window.label());
            }
            windows::snapshot(app);
            // One fewer window: down to one, the survivor loses its number and the menu its list.
            // Tauri has already dropped this window from the live set by the time it says so.
            windows::retitle_all(app);
            // With the last board window gone, a reply window must not keep the app running.
            if windows::board_windows_of(app).is_empty() {
                for reply in app.webview_windows().values() {
                    if let Err(error) = reply.destroy() {
                        tracing::warn!(error = %error, "could not close a reply window");
                    }
                }
            }
        }
        _ => {}
    }
}

/// Whether a deliberate quit is under way, and so whether a destruction means anything.
fn quit_requested<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<ClosePreference>()
        .map(|preference| preference.quit_requested())
        .unwrap_or(false)
}

/// The tray menu: Show, one entry per open window while there are several, and Quit.
///
/// A window's entry is a check item, checked while the window is on screen, and a click on it
/// hides or shows that window alone.
///
/// Rebuilt rather than mutated, because a menu is a list and the list changes; see
/// [`refresh_menu`] for when.
#[cfg(not(target_os = "linux"))]
fn window_menu<R: Runtime>(
    app: &AppHandle<R>,
    show: &MenuItem<R>,
    quit: &MenuItem<R>,
) -> anyhow::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    menu.append(show)?;
    for listed in windows::open_windows(app) {
        let id = format!("{WINDOW_ITEM_PREFIX}{}", listed.label);
        menu.append(&CheckMenuItem::with_id(
            app,
            id,
            listed.title,
            true,
            listed.visible,
            None::<&str>,
        )?)?;
    }
    menu.append(quit)?;
    Ok(menu)
}

/// Rebuilds the tray menu so it lists the windows that are open **now**.
///
/// A menu built once at startup would list that moment's windows forever, and the entries are the
/// only way to reach one window rather than all of them. It is called wherever the set of windows
/// can have changed, which is the same set of moments the window session is written down at.
#[cfg(not(target_os = "linux"))]
pub fn refresh_menu<R: Runtime>(app: &AppHandle<R>) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let rebuild = || -> anyhow::Result<()> {
        let show = MenuItem::with_id(app, SHOW_ITEM, SHOW_LABEL, true, None::<&str>)?;
        let quit = MenuItem::with_id(app, QUIT_ITEM, QUIT_LABEL, true, None::<&str>)?;
        tray.set_menu(Some(window_menu(app, &show, &quit)?))?;
        Ok(())
    };
    if let Err(error) = rebuild() {
        tracing::warn!(error = %error, "could not rebuild the tray menu");
    }
}

/// Puts the icon and its menu in the tray, through Tauri's own tray.
///
/// A built tray is an available one: nothing here can disappear later.
#[cfg(not(target_os = "linux"))]
fn build_tray(app: &AppHandle, availability: &TrayAvailability) -> anyhow::Result<()> {
    let show = MenuItem::with_id(app, SHOW_ITEM, SHOW_LABEL, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT_ITEM, QUIT_LABEL, true, None::<&str>)?;
    let menu = window_menu(app, &show, &quit)?;

    TrayIconBuilder::with_id(TRAY_ID)
        // The silhouette, not the colour logo: see `crate::icon`.
        .icon(tray_mark()?)
        // What the silhouette already is, said out loud. macOS is the only platform that acts on
        // it — it tints a template image to suit a light or dark menu bar.
        .icon_as_template(true)
        // The app's name from the config, which a branch instance suffixes with its branch.
        .tooltip(tray_tooltip(app))
        .menu(&menu)
        // The menu belongs to the right button; the left one toggles the window.
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| on_tray_icon_event(tray.app_handle(), event))
        .build(app)?;

    availability.online();
    tracing::info!("tray icon ready; closing the last window hides it by default");
    Ok(())
}

/// The tray mark in the ink the bar can show: white, or black on a light Windows taskbar.
#[cfg(not(target_os = "linux"))]
fn tray_mark() -> anyhow::Result<tauri::image::Image<'static>> {
    icon::tray_on(this_instance_mark(), taskbar_background())
}

/// What the taskbar is, read from the setting Windows' own light and dark mode writes.
///
/// An unreadable key is a Windows 10 from before light taskbars existed, whose taskbar is dark.
#[cfg(windows)]
fn taskbar_background() -> icon::TrayBackground {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    let value = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value::<u32, _>("SystemUsesLightTheme"))
        .ok();
    icon::TrayBackground::from_system_uses_light_theme(value)
}

/// macOS tints the template image itself, so the mark stays white there.
#[cfg(all(not(windows), not(target_os = "linux")))]
fn taskbar_background() -> icon::TrayBackground {
    icon::TrayBackground::Dark
}

/// Redraws the tray mark for the taskbar as it is now, for a change of light or dark mode.
#[cfg(not(target_os = "linux"))]
fn refresh_icon<R: Runtime>(app: &AppHandle<R>) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let redraw = || -> anyhow::Result<()> {
        tray.set_icon(Some(tray_mark()?))?;
        Ok(())
    };
    if let Err(error) = redraw() {
        tracing::warn!(error = %error, "could not redraw the tray icon");
    }
}

/// Linux's mark is white on every bar; there is nothing to redraw.
#[cfg(target_os = "linux")]
fn refresh_icon<R: Runtime>(_app: &AppHandle<R>) {}

/// Puts the icon and its two-item menu on the bar, as a StatusNotifierItem Arlesh exports itself.
///
/// See this module's header for why Linux does not use the tray Tauri builds. The service is built
/// with `assume_sni_available(true)`: a missing StatusNotifierWatcher is then not an error but a
/// call to [`ksni::Tray::watcher_offline`], and ksni registers the item by itself when the watcher
/// takes the bus name (it watches `NameOwnerChanged`), including after a shell restart. Arlesh
/// autostarts before a shell such as DankMaterialShell has its watcher up, so giving up at spawn
/// would leave that session with no icon for good.
///
/// Availability is optimistic before the spawn and corrected by the callbacks: ksni calls
/// `watcher_online` only after an offline, so a watcher present at spawn is never announced.
/// `spawn` itself resolves once the first registration attempt has been made, so by the time it
/// returns the flag already reflects a missing watcher.
#[cfg(target_os = "linux")]
fn build_tray(app: &AppHandle, availability: &TrayAvailability) -> anyhow::Result<()> {
    use ksni::TrayMethods;

    let tray = SystemTray::new(app, availability.clone())?;
    availability.online();
    let handle = tauri::async_runtime::block_on(tray.assume_sni_available(true).spawn())
        .map_err(|error| anyhow::anyhow!("registering the tray item: {error}"))?;

    // Held for the life of the app. The service owns itself once spawned, so this is belt and
    // braces — but it is also what a later tooltip or icon change would go through.
    app.manage(handle);

    Ok(())
}

/// Arlesh's StatusNotifierItem: the icon on a Linux bar, and what its two buttons do.
#[cfg(target_os = "linux")]
struct SystemTray {
    /// The app the click acts on. Every use hops to the main thread — see [`on_main_thread`].
    app: AppHandle,
    /// What the bar shows on hover, and the item's `Title`.
    title: String,
    /// The mark, in the ARGB32 the protocol asks for.
    icon: ksni::Icon,
    /// The open windows, as label and title, for the entries between Show and Quit.
    ///
    /// Held rather than read inside [`ksni::Tray::menu`], which the bar calls on the D-Bus task
    /// and while the service lock is held. Asking Tauri for a window's title from in there means
    /// a round trip to the main thread taken under a lock that the refresh is already holding —
    /// so the list is computed by [`refresh_menu`], outside it, and handed in.
    windows: Vec<crate::windows::ListedWindow>,
    /// Told whether a StatusNotifierWatcher is there, which is what the close button follows.
    availability: TrayAvailability,
}

#[cfg(target_os = "linux")]
impl SystemTray {
    /// Reads the icon and the window title once, at build time, since neither changes after.
    fn new(app: &AppHandle, availability: TrayAvailability) -> anyhow::Result<Self> {
        let (size, data) = icon::tray_argb32(this_instance_mark())?;
        let side = i32::try_from(size)?;

        Ok(Self {
            app: app.clone(),
            title: tray_tooltip(app),
            windows: windows::open_windows(app),
            availability,
            icon: ksni::Icon {
                width: side,
                height: side,
                data,
            },
        })
    }
}

#[cfg(target_os = "linux")]
impl ksni::Tray for SystemTray {
    /// The item's `Id`, which a bar may show as the item's name — DankMaterialShell heads the
    /// menu with it. So it is the app's name, the same as the title.
    fn id(&self) -> String {
        self.title.clone()
    }

    fn title(&self) -> String {
        self.title.clone()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.title.clone(),
            ..Default::default()
        }
    }

    /// The watcher is back after being gone: ksni has re-registered the item, so close may hide.
    fn watcher_online(&self) {
        tracing::info!("StatusNotifierWatcher is online; closing the last window hides it");
        self.availability.online();
    }

    /// No watcher (not up yet, or the shell is restarting): close quits until it returns.
    ///
    /// Returns `true` so the service keeps running and registers when the watcher appears.
    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        tracing::warn!(
            ?reason,
            "StatusNotifierWatcher is offline; the close button quits"
        );
        self.availability.offline();
        true
    }

    /// A plain left click. The whole reason this item exists rather than Tauri's.
    fn activate(&mut self, _x: i32, _y: i32) {
        on_main_thread(&self.app, toggle_windows);
    }

    /// Show, then one entry per open window while there are several, then Quit.
    ///
    /// Reads only what the struct already holds. The list is refreshed by [`refresh_menu`], which
    /// gathers it outside the service lock and hands it in — see [`SystemTray::windows`].
    ///
    /// A window's entry is checked while that window is on screen, and hides or shows it alone,
    /// where the click on the icon and Show both act on all of them. That is the division: the
    /// icon is the app, the menu reaches into it.
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let mut items: Vec<ksni::MenuItem<Self>> = vec![ksni::menu::StandardItem {
            label: SHOW_LABEL.to_string(),
            activate: Box::new(|tray: &mut Self| on_main_thread(&tray.app, show_windows)),
            ..Default::default()
        }
        .into()];

        for listed in self.windows.clone() {
            let label = listed.label;
            items.push(
                ksni::menu::CheckmarkItem {
                    label: menu_label(&listed.title),
                    checked: listed.visible,
                    activate: Box::new(move |tray: &mut Self| {
                        let label = label.clone();
                        on_main_thread(&tray.app, move |app| toggle_window(app, &label));
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }

        items.push(
            ksni::menu::StandardItem {
                label: QUIT_LABEL.to_string(),
                activate: Box::new(|tray: &mut Self| on_main_thread(&tray.app, quit)),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

/// Asks the bar to re-read the item, which is what makes it re-read the menu.
///
/// The window list lives in [`ksni::Tray::menu`] and is read fresh every time the bar asks for it,
/// so nothing here has to compose the entries — this only says "ask again".
#[cfg(target_os = "linux")]
pub fn refresh_menu<R: Runtime>(app: &AppHandle<R>) {
    let Some(handle) = app.try_state::<ksni::Handle<SystemTray>>() else {
        return;
    };
    let handle = handle.inner().clone();
    // Gathered here, before the lock: the titles come from Tauri, which answers them on the main
    // thread, and asking for them from inside the update would be a round trip taken under the
    // service lock that update itself holds.
    let open = windows::open_windows(app);
    // `update` is async — it takes that lock and then waits for the bar to acknowledge — so it is
    // spawned rather than awaited. Every caller is a window event or a command that has no
    // business blocking on a desktop bar answering, and nothing downstream depends on the menu
    // having been redrawn by the time this returns.
    tauri::async_runtime::spawn(async move {
        handle
            .update(|tray: &mut SystemTray| tray.windows = open)
            .await;
    });
}

/// Runs `action` on the thread that owns the windows.
///
/// The StatusNotifierItem answers D-Bus on the async runtime, not on the main thread, and showing
/// or hiding a window from anywhere else is not something to rely on. A failure here means the
/// event loop is gone, which is to say the app is already on its way out.
#[cfg(target_os = "linux")]
fn on_main_thread(app: &AppHandle, action: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || action(&handle)) {
        tracing::warn!(error = %error, "the tray could not reach the main thread");
    }
}

/// A title as a D-Bus menu label, which reads a lone underscore as an access-key marker.
///
/// A branch instance titled `Arlesh — snake_case` would otherwise show as `snakecase`; doubling is
/// the escape.
#[cfg(target_os = "linux")]
fn menu_label(title: &str) -> String {
    title.replace('_', "__")
}

/// Which mark this process wears: the outlined one when `scripts/box.py` started it.
fn this_instance_mark() -> icon::TrayMark {
    icon::TrayMark::from_box_variable(std::env::var_os(icon::BOX_VARIABLE).as_deref())
}

/// What the tray icon is called, on hover and wherever a bar names it: the app's name.
///
/// The app's name as the config gives it, not any window's title — a window's title carries its
/// number, and the tray holds the app rather than a window. A branch instance
/// keeps the suffix `scripts/box.py` puts in its config title, which is what tells
/// several instances' icons apart.
fn tray_tooltip(app: &AppHandle) -> String {
    windows::base_title(app)
}

/// What this close request means, according to the managed [`ClosePreference`].
///
/// A missing preference means the setup hook did not install one, and the honest answer is then
/// the old behaviour: let the window close rather than trap the user in an app with no tray.
fn resolve_close<R: Runtime>(app: &AppHandle<R>, is_last_window: bool) -> CloseAction {
    match app.try_state::<ClosePreference>() {
        Some(preference) => preference.action(is_last_window),
        None => {
            tracing::warn!("no close preference is managed; closing the window quits");
            CloseAction::Close
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        SHOW_ITEM => show_windows(app),
        QUIT_ITEM => quit(app),
        id if id.starts_with(WINDOW_ITEM_PREFIX) => {
            toggle_window(app, &id[WINDOW_ITEM_PREFIX.len()..]);
        }
        // Every other menu in the app comes through here too, so an unrecognised id is ordinary.
        _ => {}
    }
}

#[cfg(not(target_os = "linux"))]
fn on_tray_icon_event(app: &AppHandle, event: TrayIconEvent) {
    // On release, not on press: a press that turns into a drag is not a click.
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        toggle_windows(app);
    }
}

/// Shows every window and puts the keyboard into the last one to come back.
///
/// Every window, because the tray holds the app rather than a window: a two-monitor arrangement
/// put away with one click has to come back with one click, and there is no window among them that
/// is more "the app" than the others.
pub fn show_windows(app: &AppHandle) {
    for window in windows::board_windows_of(app).values() {
        if let Err(error) = show_window(window) {
            tracing::warn!(error = %error, "could not show a window");
        }
    }
    // Every entry's check has just changed.
    refresh_menu(app);
}

/// Puts one window on screen and gives it the keyboard: shown, brought back from minimised, and
/// focused.
///
/// Unminimised only when it **is** minimised. Windows restores a window with `SW_RESTORE`, which
/// also takes a maximised window out of maximised, so asking unconditionally would shrink a window
/// the user had maximised.
pub(crate) fn show_window<R: Runtime>(window: &tauri::WebviewWindow<R>) -> tauri::Result<()> {
    window.show()?;
    if window.is_minimized().unwrap_or(false) {
        window.unminimize()?;
    }
    window.set_focus()
}

/// Whether a window is on screen: shown, and not minimised.
///
/// Windows reports a minimised window as visible. Read on its own, that makes a click on the icon
/// "hide" a window that is already out of sight; with the minimised check, the click brings it
/// back instead, which is what the person clicking wanted.
fn on_screen<R: Runtime>(window: &tauri::WebviewWindow<R>) -> tauri::Result<bool> {
    Ok(window.is_visible()? && !window.is_minimized()?)
}

/// Hides one window, or shows it and puts the keyboard in it, for a click on its own tray entry.
///
/// The one place anything in the tray acts on a single window. The icon holds the app, so a click
/// on it toggles them all; the menu is how you reach past that to the window you want.
fn toggle_window<R: Runtime>(app: &AppHandle<R>, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    // Unreadable reads as hidden, so the click shows it — the failure that leaves nothing lost.
    let result = if on_screen(&window).unwrap_or(false) {
        window.hide()
    } else {
        show_window(&window)
    };
    if let Err(error) = result {
        tracing::warn!(error = %error, label = %label, "could not toggle the window");
    }
    // The entry's check has just changed.
    refresh_menu(app);
}

/// Hides every window, leaving the process — and the MCP endpoint — running.
fn hide_windows<R: Runtime>(app: &AppHandle<R>) {
    for window in windows::board_windows_of(app).values() {
        if let Err(error) = window.hide() {
            tracing::warn!(error = %error, "could not hide a window to the tray");
        }
    }
    // Every entry's check has just changed.
    refresh_menu(app);
}

/// Puts the windows away when any of them is showing, and brings them back when none is.
///
/// What the decision is, and why an unreadable visibility shows rather than hides, is
/// [`activate_action`]. It is asked once for the app rather than once per window, so that one
/// click never hides one window and shows another.
fn toggle_windows(app: &AppHandle) {
    let mut any_visible = None;
    for window in windows::board_windows_of(app).values() {
        match on_screen(window) {
            Ok(visible) => any_visible = Some(any_visible.unwrap_or(false) || visible),
            Err(error) => {
                tracing::warn!(error = %error, "could not read a window's visibility");
            }
        }
    }

    match activate_action(any_visible) {
        ActivateAction::Hide => hide_windows(app),
        ActivateAction::Show => show_windows(app),
    }
}

/// Ends the process, the way closing the window used to.
///
/// The session is written down **before** the quit is marked, while every window is still open and
/// still has a position to read. After that the windows are destroyed one at a time, and those
/// destructions are deliberately ignored — see [`on_window_event`] — so that a quit records the
/// arrangement the user quit with rather than the empty desktop it ends on.
///
/// `exit` unwinds Tauri's own shutdown — the managed
/// [`SessionFactory`](crate::database::session::SessionFactory) and the async runtime the MCP
/// listener lives on are dropped with the app — where `process::exit` would abandon both.
pub fn quit(app: &AppHandle) {
    // While a change is stuck, quitting loses it: a window asks first, and quits by [`quit_now`].
    if crate::commands::stuck::ask_before_quitting(app) {
        return;
    }
    quit_now(app);
}

/// Records the window session and that what follows is deliberate, before the app is ended.
pub(crate) fn leaving<R: Runtime>(app: &AppHandle<R>) {
    windows::snapshot(app);
    if let Some(preference) = app.try_state::<ClosePreference>() {
        preference.request_quit();
    }
}

/// [`quit`] without the question.
pub(crate) fn quit_now(app: &AppHandle) {
    leaving(app);
    tracing::info!("quitting Arlesh");
    app.exit(0);
}

/// Mirrors the frontend's stored close-to-tray setting onto the backend that acts on it.
///
/// Called on start and on every change. Until it arrives the backend runs on
/// [`DEFAULT_CLOSE_TO_TRAY`](crate::tray::DEFAULT_CLOSE_TO_TRAY), which is the same default the
/// stored setting has.
#[tauri::command]
pub fn set_close_to_tray(enabled: bool, preference: State<'_, ClosePreference>) {
    preference.set_close_to_tray(enabled);
}

/// Quits Arlesh. The keyboard's half of the tray menu's Quit.
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    quit(&app);
}
