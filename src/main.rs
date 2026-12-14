// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published
// by the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod counter;
#[cfg(target_os = "linux")]
mod desktop;
mod history;
#[cfg(unix)]
mod hyprland;
mod i18n;
mod settings;
mod update;
mod window_frame;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use i18n::tr;
use settings::{Language, Settings, Theme};
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::winit::window::WindowButtons;
use slint::winit_030::{EventResult as WinitEventResult, WinitWindowAccessor};
use slint::{ComponentHandle, LogicalSize, Timer, TimerMode};

slint::include_modules!();

/// How often the clipboard is checked while auto-fetch is on. Windows only reads a
/// change counter on each tick, so it can afford to look more often.
#[cfg(windows)]
const CLIPBOARD_POLL_INTERVAL: Duration = Duration::from_millis(250);
#[cfg(not(windows))]
const CLIPBOARD_POLL_INTERVAL: Duration = Duration::from_millis(500);
/// Pause between seeing a clipboard change and reading it (Windows).
const CLIPBOARD_SETTLE_DELAY: Duration = Duration::from_millis(50);
/// Ticks a change is retried for when the clipboard cannot be read.
const CLIPBOARD_MAX_RETRIES: u32 = 4;
/// Compact window size; the height grows to fit the detailed counts (`compact_height`).
const COMPACT_SIZE: (f32, f32) = (420.0, 340.0);
const NORMAL_SIZE: (f32, f32) = (800.0, 800.0);
/// Must match the normal-mode minimum size in ui/app.slint.
#[cfg(unix)]
const NORMAL_MIN_SIZE: (i64, i64) = (540, 600);

/// Hyprland window state before compact mode.
#[cfg(unix)]
#[derive(Clone, Copy)]
struct PreCompactWindow {
    floating: bool,
    position: (i64, i64),
    size: (i64, i64),
}

enum DialogAction {
    None,
    // Only the Linux clipboard-tools warning offers this.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    HideClipboardWarning,
    /// New version available: installed or its page opened when confirmed, kept for the
    /// menu-bar update button when put off.
    Update(PendingUpdate),
}

/// A newer version the user has not taken yet.
#[derive(Clone)]
struct PendingUpdate {
    version: String,
    /// Download page, when this copy cannot install it itself.
    url: String,
    /// Set when this copy can download and install it.
    update: Option<Box<cargo_packager_updater::Update>>,
}

struct DialogSpec {
    title: String,
    message: String,
    checkbox: Option<String>,
    confirm: String,
    dismiss: Option<String>,
    action: DialogAction,
    /// Download progress dialog: no buttons, closed by the app.
    progress: bool,
}

impl DialogSpec {
    fn info(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            checkbox: None,
            confirm: "OK".into(),
            dismiss: None,
            action: DialogAction::None,
            progress: false,
        }
    }
}

struct App {
    ui: slint::Weak<MainWindow>,
    settings: RefCell<Settings>,
    dialogs: RefCell<VecDeque<DialogSpec>>,
    toast_timer: Timer,
    manual: RefCell<Option<ManualWindow>>,
    /// Last text seen on (or written to) the clipboard.
    last_clipboard: Arc<Mutex<String>>,
    /// Undo/redo history of the text box.
    history: RefCell<history::History>,
    /// Bumped to ask the text box to move its cursor.
    cursor_serial: Cell<i32>,
    /// Update put off with "Later", behind the menu-bar update button.
    pending_update: RefCell<Option<PendingUpdate>>,
}

impl App {
    fn ui(&self) -> MainWindow {
        self.ui.upgrade().expect("main window alive")
    }

    fn toast(&self, text: impl Into<slint::SharedString>, duration: Duration) {
        let ui = self.ui();
        ui.set_toast_text(text.into());
        ui.set_toast_visible(true);
        let weak = self.ui.clone();
        self.toast_timer
            .start(TimerMode::SingleShot, duration, move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_toast_visible(false);
                }
            });
    }

    fn push_dialog(&self, spec: DialogSpec) {
        self.dialogs.borrow_mut().push_back(spec);
        if !self.ui().get_dialog_visible() {
            self.show_next_dialog();
        }
    }

    fn show_next_dialog(&self) {
        let ui = self.ui();
        let dialogs = self.dialogs.borrow();
        let Some(spec) = dialogs.front() else {
            ui.set_dialog_visible(false);
            return;
        };
        ui.set_dialog_title(spec.title.as_str().into());
        ui.set_dialog_message(spec.message.as_str().into());
        ui.set_dialog_checkbox_text(spec.checkbox.as_deref().unwrap_or_default().into());
        ui.set_dialog_checkbox_checked(false);
        ui.set_dialog_confirm_text(spec.confirm.as_str().into());
        ui.set_dialog_dismiss_text(spec.dismiss.as_deref().unwrap_or_default().into());
        ui.set_dialog_busy(spec.progress);
        ui.set_dialog_visible(true);
    }

    fn close_dialog(&self, confirmed: bool) {
        let ui = self.ui();
        // The progress dialog is only closed by the update itself.
        if self
            .dialogs
            .borrow()
            .front()
            .is_some_and(|spec| spec.progress)
        {
            return;
        }
        let Some(spec) = self.dialogs.borrow_mut().pop_front() else {
            ui.set_dialog_visible(false);
            return;
        };
        match spec.action {
            DialogAction::HideClipboardWarning => {
                if ui.get_dialog_checkbox_checked() {
                    let mut settings = self.settings.borrow_mut();
                    settings.hide_clipboard_warning = true;
                    settings.save();
                }
            }
            DialogAction::Update(pending) => {
                ui.set_dialog_visible(false);
                if confirmed {
                    self.take_update(pending);
                } else {
                    self.set_pending_update(Some(pending));
                }
                self.show_next_dialog();
                return;
            }
            _ => {}
        }
        ui.set_dialog_visible(false);
        self.show_next_dialog();
    }

    /// Shows (or hides) the menu-bar update button for an update put off.
    fn set_pending_update(&self, pending: Option<PendingUpdate>) {
        let ui = self.ui();
        ui.set_update_pending(pending.is_some());
        if let Some(pending) = &pending {
            let version = &pending.version;
            ui.set_update_tooltip(
                if i18n::is_japanese() {
                    format!("バージョン {version} に更新")
                } else {
                    format!("Update to version {version}")
                }
                .into(),
            );
        }
        *self.pending_update.borrow_mut() = pending;
    }

    /// Installs the update, or opens its download page when this copy cannot.
    fn take_update(&self, pending: PendingUpdate) {
        match pending.update.clone() {
            Some(update) => {
                self.set_pending_update(None);
                self.start_update(*update, pending);
            }
            // The button stays: the update is only done once the new version is installed.
            None => {
                open_url(&pending.url);
                self.set_pending_update(Some(pending));
            }
        }
    }

    /// Downloads the update (showing its progress), checks its signature and installs it.
    /// Windows: the installer is started and this process exits; the installer starts the
    /// new version when done. Linux: the AppImage file is swapped and the app restarted.
    /// macOS: the .app is swapped and the app restarted.
    fn start_update(&self, update: cargo_packager_updater::Update, pending: PendingUpdate) {
        let ui = self.ui();
        // In front of any other queued dialog, so nothing covers it.
        self.dialogs.borrow_mut().push_front(DialogSpec {
            title: tr(
                "アップデートをダウンロードしています",
                "Downloading the update",
            )
            .into(),
            message: if i18n::is_japanese() {
                format!("バージョン {} をダウンロードしています。", update.version)
            } else {
                format!("Downloading version {}.", update.version)
            },
            checkbox: None,
            confirm: String::new(),
            dismiss: None,
            action: DialogAction::None,
            progress: true,
        });
        ui.set_dialog_progress(0.0);
        self.show_next_dialog();

        let weak = self.ui.clone();
        std::thread::spawn(move || {
            let received = Cell::new(0u64);
            let shown_percent = Cell::new(0u64);
            let finished = {
                let weak = weak.clone();
                let version = update.version.clone();
                move || {
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        ui.set_dialog_title(
                            tr(
                                "アップデートをインストールしています",
                                "Installing the update",
                            )
                            .into(),
                        );
                        ui.set_dialog_message(
                            if i18n::is_japanese() {
                                format!("バージョン {version} をインストールしています。")
                            } else {
                                format!("Installing version {version}.")
                            }
                            .into(),
                        );
                        ui.set_dialog_progress(1.0);
                    });
                }
            };
            let downloaded = update.download_extended(
                |chunk, total| {
                    received.set(received.get() + chunk as u64);
                    let Some(total) = total.filter(|&total| total > 0) else {
                        return;
                    };
                    let percent = (received.get() * 100 / total).min(100);
                    if percent != shown_percent.replace(percent) {
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            ui.set_dialog_progress(percent as f32 / 100.0);
                        });
                    }
                },
                finished,
            );
            // The signature was checked by the download; an update that fails it is an error.
            let result = downloaded.and_then(|bytes| update.install(bytes));
            let _ = weak.upgrade_in_event_loop(move |_| {
                APP.with(|cell| {
                    let Some(app) = cell.borrow().clone() else {
                        return;
                    };
                    match result {
                        Ok(()) => {
                            // Only reached on Linux and macOS: Windows exits in `install`.
                            RESTART_AFTER_UPDATE.set(true);
                            let _ = slint::quit_event_loop();
                        }
                        Err(e) => {
                            // Close the progress dialog, then report. The update can be
                            // tried again from the menu-bar button.
                            app.dialogs.borrow_mut().pop_front();
                            app.ui().set_dialog_visible(false);
                            app.set_pending_update(Some(pending));
                            app.push_dialog(DialogSpec::info(
                                tr("更新エラー", "Update error"),
                                format!(
                                    "{}{e}",
                                    tr(
                                        "アップデートをインストールできませんでした: ",
                                        "Failed to install the update: "
                                    )
                                ),
                            ));
                        }
                    }
                });
            });
        });
    }

    /// Replaces the text from app code (clear, file, clipboard) as one undo step.
    fn replace_text(&self, text: &str) {
        self.history.borrow_mut().record_replace(text);
        self.ui().set_text(text.into());
    }

    fn undo(&self) {
        let restored = self.history.borrow_mut().undo();
        if let Some((text, cursor)) = restored {
            self.restore_text(&text, cursor);
        }
    }

    fn redo(&self) {
        let restored = self.history.borrow_mut().redo();
        if let Some((text, cursor)) = restored {
            self.restore_text(&text, cursor);
        }
    }

    fn restore_text(&self, text: &str, cursor: usize) {
        let ui = self.ui();
        ui.set_text(text.into());
        ui.set_cursor_request(i32::try_from(cursor).unwrap_or(i32::MAX));
        self.cursor_serial
            .set(self.cursor_serial.get().wrapping_add(1));
        ui.set_cursor_request_serial(self.cursor_serial.get());
    }

    fn write_clipboard(&self, text: &str) -> bool {
        match clipboard::write_text(text) {
            Ok(()) => {
                // Do not feed our own copy back into the text box via auto-fetch.
                *self.last_clipboard.lock().unwrap() = text.to_string();
                true
            }
            Err(e) => {
                self.toast(
                    format!("{}{e}", tr("エラー: ", "Error: ")),
                    Duration::from_secs(3),
                );
                false
            }
        }
    }

    fn open_file(&self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(tr("テキストファイル", "Text Files"), &["txt"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => self.replace_text(&String::from_utf8_lossy(&bytes)),
            Err(e) => eprintln!("Failed to read file: {e}"),
        }
    }

    fn save_file(&self) {
        let text = self.ui().get_text();
        if text.is_empty() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title(tr("名前を付けて保存", "Save As"))
            .set_file_name("document.txt")
            .add_filter(tr("テキストファイル", "Text Files"), &["txt"])
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, text.as_bytes()) {
            Ok(()) => self.toast(
                format!(
                    "{}{}",
                    tr("ファイルを保存しました: ", "Saved: "),
                    path.display()
                ),
                Duration::from_secs(3),
            ),
            Err(e) => self.toast(
                format!("{}{e}", tr("エラー: ", "Error: ")),
                Duration::from_secs(3),
            ),
        }
    }

    fn open_manual(&self) {
        if let Some(manual) = self.manual.borrow().as_ref() {
            manual.set_dark(self.ui().get_effective_dark());
            let _ = manual.show();
            return;
        }
        let Ok(manual) = ManualWindow::new() else {
            return;
        };
        manual.set_dark(self.ui().get_effective_dark());
        manual.on_open_url(|url| open_url(&url));
        let _ = manual.show();
        // The first frame of a second window can be drawn with the display scale applied
        // twice (seen on Hyprland at 1.5x) until it is resized: lay it out again once the
        // window has its real scale.
        let weak = manual.as_weak();
        Timer::single_shot(Duration::from_millis(100), move || {
            if let Some(manual) = weak.upgrade() {
                manual.window().with_winit_window(|w| {
                    let size = w.inner_size();
                    let _ = w.request_inner_size(size);
                    w.request_redraw();
                });
            }
        });
        *self.manual.borrow_mut() = Some(manual);
    }

    fn show_about(&self) {
        self.push_dialog(DialogSpec::info(
            tr("バージョン情報", "About"),
            format!(
                "{}\n{}{}\n{}eldomk",
                i18n::app_name(),
                tr("バージョン: ", "Version: "),
                env!("CARGO_PKG_VERSION"),
                tr("制作者: ", "Author: "),
            ),
        ));
    }
}

fn open_url(url: &str) {
    if let Err(e) = webbrowser::open(url) {
        eprintln!("Failed to open {url}: {e}");
    }
}

fn to_ui_counts(c: counter::Counts) -> Counts {
    let n = |v: usize| i32::try_from(v).unwrap_or(i32::MAX);
    Counts {
        with_spaces: n(c.with_spaces),
        without_newlines: n(c.without_newlines),
        without_spaces_and_newlines: n(c.without_spaces_and_newlines),
        lines: n(c.lines),
        english_words: n(c.english_words),
        bytes_utf8: n(c.bytes_utf8),
        bytes_utf16: n(c.bytes_utf16),
        bytes_shift_jis: n(c.bytes_shift_jis),
        bytes_euc_jp: n(c.bytes_euc_jp),
        bytes_jis: n(c.bytes_jis),
        manuscript_pages: n(c.manuscript_pages),
    }
}

/// Runs an update check in the background and reports back on the UI thread.
fn spawn_update_check(app: &Rc<App>, manual: bool) {
    let weak = app.ui.clone();
    std::thread::spawn(move || {
        let result = update::check();
        let _ = weak.upgrade_in_event_loop(move |_| {
            APP.with(|cell| {
                let Some(app) = cell.borrow().clone() else {
                    return;
                };
                match result {
                    Ok(update::UpdateStatus::Available(release)) => {
                        let version = release.version.clone();
                        let installable = release.update.is_some();
                        let pending = PendingUpdate {
                            version: release.version,
                            url: release.url,
                            update: release.update,
                        };
                        let ja = i18n::is_japanese();
                        app.push_dialog(DialogSpec {
                            title: tr("アップデートがあります", "Update available").into(),
                            message: match (installable, ja) {
                                (true, true) => format!(
                                    "バージョン {version} が利用可能です。今すぐ更新しますか？\n\n\
                                     ダウンロードしてインストールした後、アプリを再起動します。"
                                ),
                                (true, false) => format!(
                                    "Version {version} is available. Update now?\n\n\
                                     The app restarts after downloading and installing it."
                                ),
                                (false, true) => format!(
                                    "バージョン {version} が利用可能です。ダウンロードページを開きますか？"
                                ),
                                (false, false) => format!(
                                    "Version {version} is available. Open the download page?"
                                ),
                            },
                            checkbox: None,
                            confirm: if installable {
                                tr("今すぐ更新", "Update now")
                            } else {
                                tr("ダウンロードページを開く", "Open download page")
                            }
                            .into(),
                            dismiss: Some(tr("後で", "Later").into()),
                            action: DialogAction::Update(pending),
                            progress: false,
                        });
                    }
                    Ok(update::UpdateStatus::UpToDate) if manual => {
                        app.push_dialog(DialogSpec::info(
                            tr("更新の確認", "Check for updates"),
                            tr(
                                "現在入手可能な更新はありません。",
                                "You are using the latest version.",
                            ),
                        ))
                    }
                    Err(e) if manual => app.push_dialog(DialogSpec::info(
                        tr("更新エラー", "Update error"),
                        format!(
                            "{}{e}",
                            tr(
                                "更新の確認中にエラーが発生しました: ",
                                "Failed to check for updates: "
                            )
                        ),
                    )),
                    _ => {}
                }
            });
        });
    });
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
    /// Set once an update was installed (Linux, macOS): start the new version on the way out.
    static RESTART_AFTER_UPDATE: Cell<bool> = const { Cell::new(false) };
}

fn main() -> Result<(), slint::PlatformError> {
    // macOS: keep the native traffic lights over a transparent title bar, with the
    // content (our bar) extending underneath, like the legacy `hiddenInset` style.
    // Only for the main window, the first one created: windows are created with the
    // executable's name as their title, so the title cannot tell them apart.
    #[cfg(target_os = "macos")]
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|attributes| {
            use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
            static MAIN_WINDOW_CREATED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !MAIN_WINDOW_CREATED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                attributes
                    .with_titlebar_transparent(true)
                    .with_fullsize_content_view(true)
                    .with_title_hidden(true)
            } else {
                attributes
            }
        })
        .select()?;
    // Windows: the main window gets its corner preference as it is created. Slint creates
    // the native window only once the event loop runs, after `show()`, too late to set
    // it then.
    #[cfg(windows)]
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|attributes| {
            use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
            static MAIN_WINDOW_CREATED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !MAIN_WINDOW_CREATED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                attributes.with_corner_preference(windows_corner_preference(
                    WINDOWS_ROUND_CORNERS.load(std::sync::atomic::Ordering::Relaxed),
                ))
            } else {
                attributes
            }
        })
        .select()?;

    let ui = MainWindow::new()?;
    ui.set_platform_macos(cfg!(target_os = "macos"));
    let buttons = window_frame::desktop_buttons();
    ui.set_show_minimize_button(buttons.minimize);
    ui.set_show_maximize_button(buttons.maximize);
    ui.set_show_close_button(buttons.close);
    // Must be set before the window is shown.
    slint::set_xdg_app_id("com.eldomk.CharacterCounter")?;
    let settings = Settings::load();

    let app = Rc::new(App {
        ui: ui.as_weak(),
        settings: RefCell::new(settings.clone()),
        dialogs: RefCell::new(VecDeque::new()),
        toast_timer: Timer::default(),
        manual: RefCell::new(None),
        last_clipboard: Arc::new(Mutex::new(String::new())),
        history: RefCell::new(history::History::default()),
        cursor_serial: Cell::new(0),
        pending_update: RefCell::new(None),
    });
    APP.with(|cell| *cell.borrow_mut() = Some(app.clone()));

    ui.set_theme_mode(match settings.theme {
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
        Theme::Auto => ThemeMode::Auto,
    });
    // ---- Language: system language unless chosen in the Tool menu -------------------
    {
        let set_language = {
            let weak = ui.as_weak();
            move |language: Language| {
                let japanese = i18n::apply(language);
                if let Some(ui) = weak.upgrade() {
                    ui.global::<I18n>().set_japanese(japanese);
                }
            }
        };
        set_language(settings.language);
        ui.set_language_mode(match settings.language {
            Language::Auto => LanguageMode::Auto,
            Language::Japanese => LanguageMode::Japanese,
            Language::English => LanguageMode::English,
        });
        let app = app.clone();
        ui.on_language_changed(move |mode| {
            let language = match mode {
                LanguageMode::Auto => Language::Auto,
                LanguageMode::Japanese => Language::Japanese,
                LanguageMode::English => Language::English,
            };
            set_language(language);
            let mut settings = app.settings.borrow_mut();
            if settings.language != language {
                settings.language = language;
                settings.save();
            }
        });
    }
    // ---- Window menu (right-click on the menu bar) -------------------------------------------
    {
        let weak = ui.as_weak();
        ui.on_show_window_menu(move |x, y| {
            let Some(ui) = weak.upgrade() else { return };
            ui.window().with_winit_window(|w| {
                w.show_window_menu(slint::winit_030::winit::dpi::LogicalPosition::new(x, y));
            });
        });
    }

    // ---- Always on top on Wayland ----------------------------------------------------------
    // Wayland has no way for apps to keep themselves above others, so winit ignores the
    // window's flag there: ask the compositor directly where it offers a way (KDE Plasma
    // through a KWin script, Hyprland by pinning). GNOME offers none to apps.
    #[cfg(target_os = "linux")]
    {
        let hypr = hyprland::Hyprland::detect();
        let kde = desktop::current() == desktop::Desktop::Kde;
        if desktop::is_wayland() && (hypr.is_some() || kde) {
            // Hyprland: whether pinning had to float a tiled window, to tile it again.
            let floated_for_pin = Arc::new(AtomicBool::new(false));
            ui.on_pinned_changed(move |pinned| {
                let hypr = hypr.clone();
                let floated_for_pin = floated_for_pin.clone();
                std::thread::spawn(move || {
                    let Some(hypr) = hypr else {
                        if let Err(e) = desktop::kwin_set_keep_above(pinned) {
                            eprintln!("Could not change keep-above through KWin: {e}");
                        }
                        return;
                    };
                    if pinned {
                        // Compact mode turns pinning on as it starts: let it float and
                        // resize the window first.
                        std::thread::sleep(Duration::from_millis(150));
                    }
                    let Some(info) = hypr.main_window() else {
                        return;
                    };
                    if pinned {
                        // Hyprland can only pin floating windows.
                        if !info.floating {
                            hypr.set_floating(&info.address, true);
                            floated_for_pin.store(true, Ordering::Release);
                        }
                        let info = hypr.main_window().unwrap_or(info);
                        hypr.set_pinned(&info, true);
                    } else {
                        hypr.set_pinned(&info, false);
                        if floated_for_pin.swap(false, Ordering::AcqRel) {
                            hypr.set_floating(&info.address, false);
                        }
                    }
                });
            });
        }
    }

    // ---- Window corners: rounded unless turned off in the Tool menu -----------------
    {
        ui.set_rounded_corners(settings.rounded_corners);
        // Hyprland rounds every window itself, so the app draws square corners there and
        // only asks Hyprland to stop rounding when the option is off.
        #[cfg(unix)]
        let hypr = hyprland::Hyprland::detect();
        #[cfg(unix)]
        let apply_to_wm = move |rounded: bool| {
            let Some(hypr) = hypr.clone() else { return };
            std::thread::spawn(move || {
                // The window may not be mapped yet right after startup.
                for _ in 0..20 {
                    if let Some(info) = hypr.main_window() {
                        hypr.set_rounding(&info.address, rounded);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        };
        #[cfg(unix)]
        {
            ui.set_wm_rounds_corners(hyprland::Hyprland::detect().is_some());
            if !settings.rounded_corners {
                apply_to_wm(false);
            }
        }
        // Windows: the corners are left to the system (Windows 11 rounds them, Windows 10
        // keeps them square). A transparent window would show black corners there.
        #[cfg(windows)]
        {
            ui.set_wm_rounds_corners(true);
            // Windows 10 cannot round them: the option is greyed out there.
            ui.set_corners_unsupported(!window_frame::windows_rounds_corners());
        }
        let app = app.clone();
        ui.on_rounded_corners_changed(move |rounded| {
            #[cfg(unix)]
            apply_to_wm(rounded);
            #[cfg(windows)]
            set_windows_corner_preference(&app.ui(), rounded);
            let mut settings = app.settings.borrow_mut();
            if settings.rounded_corners != rounded {
                settings.rounded_corners = rounded;
                settings.save();
            }
        });
    }
    ui.set_counts(to_ui_counts(counter::count("")));

    // ---- Minimize ---------------------------------------------------------------
    // Through winit directly: Slint's `minimized` property can stay set after the window
    // was restored from the taskbar (on some Windows setups), and setting it again then
    // changes nothing.
    {
        let weak = ui.as_weak();
        ui.on_minimize(move || {
            if let Some(ui) = weak.upgrade() {
                ui.window().with_winit_window(|w| w.set_minimized(true));
            }
        });
    }

    // ---- Text & counting ----------------------------------------------------
    {
        let app = app.clone();
        ui.on_text_changed(move |text| {
            // Changes made through the history are already recorded; anything else
            // was typed in the text box.
            app.history
                .borrow_mut()
                .record_edit(&text, std::time::Instant::now());
            app.ui().set_counts(to_ui_counts(counter::count(&text)));
        });
    }
    {
        let app = app.clone();
        ui.on_undo(move || app.undo());
    }
    {
        let app = app.clone();
        ui.on_redo(move || app.redo());
    }

    // ---- Copy / clear ----------------------------------------------------------
    {
        let app = app.clone();
        ui.on_copy_text(move || {
            let text = app.ui().get_text();
            if !text.is_empty() && app.write_clipboard(&text) {
                app.toast(
                    tr("テキスト全体をコピーしました", "Copied all text"),
                    Duration::from_secs(2),
                );
            }
        });
    }
    {
        let app = app.clone();
        ui.on_clear_text(move || {
            if !app.ui().get_text().is_empty() {
                app.replace_text("");
                app.toast(
                    tr("テキストボックスをクリアしました", "Cleared the text box"),
                    Duration::from_secs(2),
                );
            }
        });
    }
    {
        let app = app.clone();
        ui.on_copy_value(move |value| {
            if app.write_clipboard(&value) {
                app.toast(
                    if i18n::is_japanese() {
                        format!("「{value}」をコピーしました")
                    } else {
                        format!("Copied \"{value}\"")
                    },
                    Duration::from_secs(2),
                );
            }
        });
    }

    // ---- Files -------------------------------------------------------------------
    {
        let app = app.clone();
        ui.on_open_file(move || app.open_file());
    }
    {
        let app = app.clone();
        ui.on_save_file(move || app.save_file());
    }
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });

    // ---- Title bar window controls ----------------------------------------------------
    ui.on_close_window(|| {
        let _ = slint::quit_event_loop();
    });

    // ---- Help ----------------------------------------------------------------------
    {
        let app = app.clone();
        ui.on_open_manual(move || app.open_manual());
    }
    {
        let app = app.clone();
        ui.on_show_about(move || app.show_about());
    }
    {
        let app = app.clone();
        ui.on_check_updates(move || spawn_update_check(&app, true));
    }
    {
        let app = app.clone();
        ui.on_update_now(move || {
            let pending = app.pending_update.borrow().clone();
            if let Some(pending) = pending {
                app.take_update(pending);
            }
        });
    }

    // ---- Dialog ----------------------------------------------------------------------
    {
        let app = app.clone();
        ui.on_dialog_confirm(move || app.close_dialog(true));
    }
    {
        let app = app.clone();
        ui.on_dialog_dismiss(move || app.close_dialog(false));
    }

    // ---- Theme -------------------------------------------------------------------------
    {
        let app = app.clone();
        ui.on_theme_changed(move |mode| {
            let mut settings = app.settings.borrow_mut();
            settings.theme = match mode {
                ThemeMode::Light => Theme::Light,
                ThemeMode::Dark => Theme::Dark,
                ThemeMode::Auto => Theme::Auto,
            };
            settings.save();
        });
    }
    {
        let app = app.clone();
        ui.on_effective_dark_changed(move |dark| {
            if let Some(manual) = app.manual.borrow().as_ref() {
                manual.set_dark(dark);
            }
        });
    }

    // ---- Compact mode window sizing --------------------------------------------------
    {
        let weak = ui.as_weak();
        // Floating state of the window before entering compact mode (Hyprland only).
        #[cfg(unix)]
        let pre_compact_floating: Arc<Mutex<Option<PreCompactWindow>>> = Arc::default();
        // Set when compact mode ends because the window was maximized.
        let exit_for_maximize = Rc::new(Cell::new(false));

        // Maximizing the window ends compact mode: through the app's own maximize
        // button / title bar double-click ...
        {
            let weak = ui.as_weak();
            let exit_for_maximize = exit_for_maximize.clone();
            ui.on_maximize_from_compact(move || {
                if let Some(ui) = weak.upgrade().filter(|ui| ui.get_compact()) {
                    exit_for_maximize.set(true);
                    ui.set_compact(false);
                }
            });
        }
        // ... or through the system (e.g. Windows snap, macOS green button). Hyprland
        // reports even floating windows as maximized, so this is skipped there and only
        // a change to maximized counts.
        #[cfg(unix)]
        let watch_system_maximize = hyprland::Hyprland::detect().is_none();
        // On Hyprland, follow Hyprland's own maximized state instead.
        #[cfg(unix)]
        if !watch_system_maximize {
            ui.set_wm_handles_maximize(true);
            ui.on_wm_set_maximized(|maximized| {
                std::thread::spawn(move || {
                    let Some(hypr) = hyprland::Hyprland::detect() else {
                        return;
                    };
                    if let Some(info) = hypr.main_window() {
                        hypr.set_maximized(&info.address, maximized);
                    }
                });
            });
            // Any maximize / unmaximize resizes the window: re-read the state then.
            let sync = {
                let weak = ui.as_weak();
                move || {
                    let weak = weak.clone();
                    std::thread::spawn(move || {
                        let Some(info) = hyprland::Hyprland::detect().and_then(|h| h.main_window())
                        else {
                            return;
                        };
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            let was = ui.get_wm_maximized();
                            ui.set_wm_maximized(info.maximized);
                            // Maximized from Hyprland (e.g. a keybind) while compact.
                            if info.maximized && !was && ui.get_compact() {
                                ui.invoke_maximize_from_compact();
                            }
                        });
                    });
                }
            };
            sync();
            ui.window().on_winit_window_event(move |_, event| {
                if matches!(event, WindowEvent::Resized(_)) {
                    sync();
                }
                WinitEventResult::Propagate
            });
        }
        #[cfg(not(unix))]
        let watch_system_maximize = true;
        if watch_system_maximize {
            let weak = ui.as_weak();
            let exit_for_maximize = exit_for_maximize.clone();
            let was_maximized = Cell::new(false);
            ui.window().on_winit_window_event(move |window, event| {
                if matches!(event, WindowEvent::Resized(_)) {
                    let maximized = window.is_maximized();
                    if maximized
                        && !was_maximized.replace(maximized)
                        && let Some(ui) = weak.upgrade().filter(|ui| ui.get_compact())
                    {
                        exit_for_maximize.set(true);
                        ui.set_compact(false);
                    }
                    was_maximized.set(maximized);
                }
                WinitEventResult::Propagate
            });
        }

        ui.on_compact_changed(move |compact| {
            let weak = weak.clone();
            let maximizing = !compact && exit_for_maximize.replace(false);
            #[cfg(unix)]
            let hypr = hyprland::Hyprland::detect();
            // Record the window state now, before the new size constraints reach it.
            #[cfg(unix)]
            if compact {
                *pre_compact_floating.lock().unwrap() = hypr
                    .as_ref()
                    .and_then(|h| h.main_window())
                    .map(|info| PreCompactWindow {
                        floating: info.floating,
                        position: info.position,
                        size: info.size,
                    });
            }
            #[cfg(unix)]
            let pre_compact_floating = pre_compact_floating.clone();
            // Let the new min/max constraints reach the window first.
            Timer::single_shot(Duration::from_millis(50), move || {
                let Some(ui) = weak.upgrade() else { return };
                let window = ui.window();
                // Like the legacy version: no maximize button in compact mode.
                // (Windows/macOS only; winit cannot change buttons on Linux.)
                window.with_winit_window(|w| {
                    let mut buttons = w.enabled_buttons();
                    buttons.set(WindowButtons::MAXIMIZE, !compact);
                    w.set_enabled_buttons(buttons);
                });

                if maximizing {
                    // On Hyprland, put a window that was tiled before compact mode back
                    // into tiling so un-maximizing returns it to the layout, then maximize
                    // it through Hyprland.
                    #[cfg(unix)]
                    if let Some(hypr) = hypr {
                        let pre = pre_compact_floating.lock().unwrap().take();
                        std::thread::spawn(move || {
                            let Some(info) = hypr.main_window() else {
                                return;
                            };
                            if pre.is_some_and(|pre| !pre.floating) {
                                hypr.set_floating(&info.address, false);
                            }
                            if !info.maximized {
                                hypr.set_maximized(&info.address, true);
                            }
                        });
                        return;
                    }
                    // Stay maximized. The maximize happened under the compact size limits,
                    // so request it again now that they are lifted to fill the screen.
                    window.set_maximized(false);
                    window.set_maximized(true);
                    return;
                }

                window.set_maximized(false);
                let (w, h) = if compact {
                    let h = compact_height(&ui);
                    SHOWN_COMPACT_HEIGHT.store(h as u32, Ordering::Release);
                    (COMPACT_SIZE.0, h)
                } else {
                    NORMAL_SIZE
                };

                // Tiled windows ignore size requests: ask Hyprland to float/resize it.
                // The window is then sized only through IPC so the two requests don't race.
                #[cfg(unix)]
                if let Some(hypr) = hypr {
                    std::thread::spawn(move || {
                        let Some(info) = hypr.main_window() else {
                            return;
                        };
                        let address = info.address.as_str();
                        let mut pre = pre_compact_floating.lock().unwrap();
                        if compact {
                            let was_floating = pre.is_some_and(|pre| pre.floating);
                            if !was_floating {
                                hypr.set_floating(address, true);
                            }
                            hypr.resize(address, w as u32, h as u32);
                            if !was_floating {
                                hypr.center(address);
                            }
                        } else {
                            match pre.take() {
                                Some(PreCompactWindow {
                                    floating: false, ..
                                }) => {
                                    hypr.set_floating(address, false);
                                }
                                Some(PreCompactWindow {
                                    floating: true,
                                    position: (x, y),
                                    size: (pw, ph),
                                }) => {
                                    // Stay floating and return to the size and place it had
                                    // before compact mode.
                                    let (pw, ph) =
                                        (pw.max(NORMAL_MIN_SIZE.0), ph.max(NORMAL_MIN_SIZE.1));
                                    hypr.resize(address, pw as u32, ph as u32);
                                    hypr.move_to(address, x, y);
                                }
                                None => {
                                    hypr.resize(address, w as u32, h as u32);
                                }
                            }
                        }
                    });
                    return;
                }

                window.set_size(LogicalSize::new(w, h));
            });
        });
    }

    // ---- Compact mode: follow the detailed counts being expanded or collapsed -------------
    {
        let weak = ui.as_weak();
        ui.on_compact_fit_changed(move || {
            let weak = weak.clone();
            // The detailed counts are only laid out after this change is handled: measure
            // once the layout has caught up.
            Timer::single_shot(Duration::from_millis(30), move || {
                let Some(ui) = weak.upgrade().filter(|ui| ui.get_compact()) else {
                    return;
                };
                let height = compact_height(&ui);
                #[cfg_attr(not(unix), allow(unused_variables))]
                let before = SHOWN_COMPACT_HEIGHT.swap(height as u32, Ordering::AcqRel);
                #[cfg(unix)]
                if let Some(hypr) = hyprland::Hyprland::detect() {
                    // Floating in compact mode: resized through Hyprland like on entering it.
                    std::thread::spawn(move || {
                        if let Some(info) = hypr.main_window() {
                            // Keep the top edge in place. Hyprland resizes around the center,
                            // and may already have done so to honor the new size limits.
                            let (x, y) = info.position;
                            let top = y + (info.size.1 - before as i64) / 2;
                            hypr.resize(&info.address, COMPACT_SIZE.0 as u32, height as u32);
                            hypr.move_to(&info.address, x, top);
                        }
                    });
                    return;
                }
                ui.window()
                    .set_size(LogicalSize::new(COMPACT_SIZE.0, height));
            });
        });
    }

    // ---- Clipboard auto-fetch ------------------------------------------------------------
    // Polled on a thread of its own rather than from a UI timer, so it keeps running
    // whatever the event loop is doing (window in the background, a modal move/resize
    // loop on Windows, ...).
    let auto_fetch = Arc::new(AtomicBool::new(ui.get_auto_clipboard()));
    // GNOME (Wayland) lets only the focused app read the clipboard, and has no protocol
    // for helpers like wl-paste to read it from the background. There the clipboard is
    // read on the UI thread through Slint's own connection (see below), which works
    // while the window has focus.
    #[cfg(target_os = "linux")]
    let gnome_clipboard = desktop::current() == desktop::Desktop::Gnome && desktop::is_wayland();
    // Shown on the toolbar: auto-fetch with a caveat, and no always-on-top.
    #[cfg(target_os = "linux")]
    {
        ui.set_clipboard_needs_focus(gnome_clipboard);
        ui.set_pin_unsupported(gnome_clipboard);
    }
    {
        let auto_fetch = auto_fetch.clone();
        ui.on_auto_clipboard_changed(move |on| auto_fetch.store(on, Ordering::Release));
    }
    {
        let weak = ui.as_weak();
        let last = app.last_clipboard.clone();
        #[cfg(target_os = "linux")]
        let gnome = gnome_clipboard;
        #[cfg(not(target_os = "linux"))]
        let gnome = false;
        std::thread::spawn(move || {
            if gnome {
                return; // polled from the UI thread instead
            }
            // Windows: the clipboard is only opened after its sequence number changes.
            // Opening it on every tick can make copying fail in other apps that try to
            // open it at the same moment.
            let mut seen: Option<u32> = None;
            let mut failed_reads = 0;
            let mut was_on = false;
            loop {
                std::thread::sleep(CLIPBOARD_POLL_INTERVAL);
                if !auto_fetch.load(Ordering::Acquire) {
                    was_on = false;
                    continue;
                }
                let change = clipboard::change_count();
                if was_on && change.is_some() && change == seen {
                    continue;
                }
                if was_on && change.is_some() {
                    // Give the copying app a moment to finish putting its data on.
                    std::thread::sleep(CLIPBOARD_SETTLE_DELAY);
                }
                was_on = true;
                let text = clipboard::read_text().filter(|t| !t.is_empty());
                let Some(text) = text else {
                    // Busy (another app has it open) or no text: retry on the next ticks,
                    // then give up on this change until the clipboard changes again.
                    failed_reads += 1;
                    if failed_reads >= CLIPBOARD_MAX_RETRIES {
                        seen = change;
                        failed_reads = 0;
                    }
                    continue;
                };
                seen = change;
                failed_reads = 0;
                {
                    let mut last = last.lock().unwrap();
                    if *last == text {
                        continue;
                    }
                    *last = text.clone();
                }
                let sent = weak.upgrade_in_event_loop(move |ui| {
                    if ui.get_auto_clipboard() {
                        APP.with(|cell| {
                            if let Some(app) = cell.borrow().as_ref() {
                                app.replace_text(&text);
                            }
                        });
                    }
                });
                if sent.is_err() {
                    break; // the event loop is gone
                }
            }
        });
    }

    // Read by the window attributes hook as the native window is created.
    #[cfg(windows)]
    WINDOWS_ROUND_CORNERS.store(
        ui.get_rounded_corners(),
        std::sync::atomic::Ordering::Relaxed,
    );
    ui.show()?;
    // GNOME: read the clipboard through a hidden text field's paste, i.e. Slint's own
    // Wayland clipboard, which works while the window has focus.
    #[cfg(target_os = "linux")]
    let _gnome_poll_timer = gnome_clipboard.then(|| {
        let timer = Timer::default();
        let weak = ui.as_weak();
        let last = app.last_clipboard.clone();
        timer.start(TimerMode::Repeated, CLIPBOARD_POLL_INTERVAL, move || {
            let Some(ui) = weak.upgrade() else { return };
            if !ui.get_auto_clipboard() {
                return;
            }
            let text = ui.invoke_read_clipboard().to_string();
            if text.is_empty() {
                return; // not focused, or no text on the clipboard
            }
            {
                let mut last = last.lock().unwrap();
                if *last == text {
                    return;
                }
                *last = text.clone();
            }
            APP.with(|cell| {
                if let Some(app) = cell.borrow().as_ref() {
                    app.replace_text(&text);
                }
            });
        });
        timer
    });

    // ---- Startup checks ----------------------------------------------------------------------
    #[cfg(target_os = "linux")]
    if !settings.hide_clipboard_warning && !gnome_clipboard && !clipboard::has_linux_helpers() {
        app.push_dialog(DialogSpec {
            title: tr("クリップボードライブラリの不足", "Clipboard tools missing").into(),
            message: tr("必要なクリップボードライブラリが見つかりません。\n\n\
                クリップボードの自動取得機能を正常に動作させるには、'wl-paste' (Wayland) または 'xclip' (X11) が必要です。\n\n\
                これらのライブラリがなくてもアプリケーションは基本的な機能を利用できますが、クリップボードの自動取得が正しく機能しない可能性があります。\n\n\
                お使いのディストリビューションのパッケージマネージャを使用してインストールしてください。\n\
                例(Debian/Ubuntuなど): sudo apt install wl-clipboard",
                "The clipboard tools this app needs were not found.\n\n\
                Automatic clipboard fetching needs 'wl-paste' (Wayland) or 'xclip' (X11).\n\n\
                Without them the app still works, but automatic clipboard fetching may not.\n\n\
                Please install them with your distribution's package manager.\n\
                Example (Debian/Ubuntu): sudo apt install wl-clipboard",
            )
            .into(),
            checkbox: Some(tr("今後はこのメッセージを表示しない", "Don't show this again").into()),
            confirm: "OK".into(),
            dismiss: None,
            action: DialogAction::HideClipboardWarning,
            progress: false,
        });
    }
    spawn_update_check(&app, false);

    slint::run_event_loop()?;

    // Tear down windows before thread-locals go away.
    app.manual.borrow_mut().take();
    APP.with(|cell| cell.borrow_mut().take());

    if RESTART_AFTER_UPDATE.get() {
        if cfg!(target_os = "macos") {
            restart_app_bundle();
        } else {
            restart_appimage();
        }
    }
    Ok(())
}

/// Windows: whether the main window is created with rounded corners (the saved option),
/// read by the window attributes hook in `main`.
#[cfg(windows)]
static WINDOWS_ROUND_CORNERS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

#[cfg(windows)]
fn windows_corner_preference(
    rounded: bool,
) -> slint::winit_030::winit::platform::windows::CornerPreference {
    use slint::winit_030::winit::platform::windows::CornerPreference;
    if rounded {
        CornerPreference::Round
    } else {
        CornerPreference::DoNotRound
    }
}

/// Windows 11: asks the system to round the window's corners, or not. Windows 10 has
/// square corners whatever is asked.
#[cfg(windows)]
fn set_windows_corner_preference(ui: &MainWindow, rounded: bool) {
    use slint::winit_030::winit::platform::windows::WindowExtWindows;
    ui.window()
        .with_winit_window(|w| w.set_corner_preference(windows_corner_preference(rounded)));
}

/// macOS: starts the .app again, which now holds the new version. `open -n` starts a new
/// instance even while this one is still on its way out.
fn restart_app_bundle() {
    let Some(bundle) = update::macos_app_bundle() else {
        return;
    };
    if let Err(e) = std::process::Command::new("open")
        .arg("-n")
        .arg(&bundle)
        .spawn()
    {
        eprintln!("Failed to restart {}: {e}", bundle.display());
    }
}

/// Starts the AppImage again: it now holds the new version (on Linux the updater only
/// installs AppImages). The new copy must not keep anything of this one's mount, which would
/// otherwise stay mounted (and its runtime running) as long as the new version runs.
fn restart_appimage() {
    let Some(appimage) = std::env::var_os("APPIMAGE") else {
        return;
    };
    let mut command = std::process::Command::new(&appimage);
    // AppRun works from inside the mount: start from where the app was started instead.
    if let Some(dir) = std::env::var_os("OWD")
        .map(std::path::PathBuf::from)
        .filter(|dir| dir.is_dir())
        .or_else(dirs::home_dir)
    {
        command.current_dir(dir);
    }
    // Drop the search paths AppRun added into the mount (PATH, LD_LIBRARY_PATH, ...);
    // the new runtime adds its own.
    if let Some(appdir) = std::env::var("APPDIR").ok().filter(|dir| !dir.is_empty()) {
        for (key, value) in std::env::vars() {
            if !value.contains(&appdir) {
                continue;
            }
            let kept: Vec<&str> = value
                .split(':')
                .filter(|path| !path.is_empty() && !path.starts_with(&appdir))
                .collect();
            if kept.is_empty() {
                command.env_remove(&key);
            } else {
                command.env(&key, kept.join(":"));
            }
        }
    }
    // Set again by the new runtime.
    for key in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
        command.env_remove(key);
    }
    // The AppImage runtime hands the app files that keep its mount alive (the mount
    // directory, a pipe) without close-on-exec: don't pass them on to the new copy.
    #[cfg(target_os = "linux")]
    if let Ok(entries) = std::fs::read_dir("/proc/self/fd") {
        let fds: Vec<i32> = entries
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
            .filter(|&fd| fd > 2)
            .collect();
        for fd in fds {
            // SAFETY: only sets a flag on a descriptor; one that is not open (the
            // directory listing's own) just makes the call fail.
            unsafe {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
        }
    }
    if let Err(e) = command.spawn() {
        eprintln!("Failed to restart {}: {e}", appimage.to_string_lossy());
    }
}

/// The compact height last applied to the window.
static SHOWN_COMPACT_HEIGHT: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(COMPACT_SIZE.1 as u32);

/// Compact-mode window height: fits the content (taller with the detailed counts open),
/// never below the compact minimum.
fn compact_height(ui: &MainWindow) -> f32 {
    ui.get_compact_fit_height().ceil().max(COMPACT_SIZE.1)
}
