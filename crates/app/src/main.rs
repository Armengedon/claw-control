// No console window in release: this is a tray app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Claw Control tray app.
//!
//! Three threads:
//! - the **UI thread** runs the winit event loop, owns the tray icon and its
//!   menu, and updates the tooltip;
//! - the **button thread** listens for the MSI button (WMI) forever;
//! - the **worker thread** does the slow controller I/O (read, switch,
//!   confirm) one request at a time and shows the notice.
//!
//! They talk over channels (`mpsc`), so no thread blocks another.

use std::sync::mpsc::{self, Sender};
use std::thread;

use claw_core::ControllerMode;
use claw_core::buttons::MsiButton;
use claw_core::notice::{NoticeEvent, notice_for, notice_text};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::WindowId;

/// What the worker is asked to do.
enum Command {
    /// MSI button: switch to the other mode.
    Toggle,
    /// Menu: switch to this mode.
    SwitchTo(ControllerMode),
}

/// Messages the UI thread receives from the other threads.
enum UiEvent {
    Menu(MenuEvent),
    /// Current mode for the tooltip (`None`: unknown).
    Mode(Option<ControllerMode>),
}

/// Set once at startup: true if the Start-menu shortcut carrying our app id
/// is in place, so toasts can use "Claw Control" as sender.
static OWN_TOAST_SENDER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    // Per-user only (%APPDATA% shortcuts, HKCU). Failures are not fatal.
    let _ = claw_platform::settings::migrate_from_run_key();
    let _ = claw_platform::settings::refresh_autostart();
    // Our own toast sender only once the shortcut existed before this start.
    let own_sender = matches!(
        claw_platform::settings::ensure_start_menu_shortcut(),
        Ok(true)
    );
    OWN_TOAST_SENDER.store(own_sender, std::sync::atomic::Ordering::Relaxed);

    let event_loop = EventLoop::<UiEvent>::with_user_event()
        .build()
        .expect("cannot start the event loop");
    let proxy = event_loop.create_proxy();

    // Menu clicks arrive on tray-icon's own handler; forward them to the loop.
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        let _ = menu_proxy.send_event(UiEvent::Menu(e));
    })));

    let commands = spawn_worker(proxy.clone());
    let button_commands = commands.clone();
    thread::spawn(move || {
        claw_platform::buttons::watch_buttons_forever(|button| {
            if button == MsiButton::Msi {
                let _ = button_commands.send(Command::Toggle);
            }
        })
    });

    let mut app = App {
        commands,
        tray: None,
        items: None,
    };
    event_loop.run_app(&mut app).expect("event loop failed");
}

/// The worker thread: owns all controller I/O, one command at a time.
fn spawn_worker(ui: EventLoopProxy<UiEvent>) -> Sender<Command> {
    let (tx, rx) = mpsc::channel::<Command>();
    thread::spawn(move || {
        let _ = ui.send_event(UiEvent::Mode(read_mode()));
        // `for … in rx` ends when every sender is dropped (app exit).
        for command in rx.iter() {
            let target = match command {
                Command::SwitchTo(mode) => mode,
                Command::Toggle => match read_mode() {
                    Some(mode) => mode.next(),
                    None => {
                        notify(&NoticeEvent::controller_not_found());
                        continue;
                    }
                },
            };
            let result = claw_platform::switch_controller_mode(target);
            notify(&notice_for(target, &result));
            // Presses made while this switch ran are dropped, so a burst of
            // presses gives one switch, not a flip-flop. Menu choices are kept.
            let pending: Vec<Command> = rx.try_iter().collect();
            let last_menu = pending.into_iter().rev().find_map(|c| match c {
                Command::SwitchTo(mode) => Some(mode),
                Command::Toggle => None,
            });
            if let Some(mode) = last_menu {
                notify(&notice_for(
                    mode,
                    &claw_platform::switch_controller_mode(mode),
                ));
            }
            let _ = ui.send_event(UiEvent::Mode(read_mode()));
        }
    });
    tx
}

fn read_mode() -> Option<ControllerMode> {
    claw_platform::read_controller_mode().ok().map(|r| r.mode)
}

fn notify(event: &NoticeEvent) {
    let (title, body) = notice_text(event);
    // A missing notice must never stop the app.
    let own = OWN_TOAST_SENDER.load(std::sync::atomic::Ordering::Relaxed);
    let _ = claw_platform::notice::show_notice(&title, &body, own);
}

/// Menu entries we react to.
struct Items {
    gamepad: MenuItem,
    desktop: MenuItem,
    autostart: CheckMenuItem,
    quit: MenuItem,
}

struct App {
    commands: Sender<Command>,
    tray: Option<TrayIcon>,
    items: Option<Items>,
}

impl App {
    fn create_tray(&mut self) {
        let items = Items {
            gamepad: MenuItem::new("Gamepad mode", true, None),
            desktop: MenuItem::new("Desktop mode", true, None),
            autostart: CheckMenuItem::new(
                "Start with Windows",
                true,
                claw_platform::settings::autostart_enabled().unwrap_or(false),
                None,
            ),
            quit: MenuItem::new("Quit Claw Control", true, None),
        };
        let menu = Menu::new();
        let separator = PredefinedMenuItem::separator();
        let _ = menu.append_items(&[
            &items.gamepad,
            &items.desktop,
            &separator,
            &items.autostart,
            &items.quit,
        ]);
        self.tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Claw Control")
            .with_icon(tray_icon_image())
            .build()
            .ok();
        if self.tray.is_none() {
            // Without an icon there is no Quit menu: better to not run at all.
            notify(&NoticeEvent::Failed(
                "Could not create the tray icon; Claw Control is closing.".into(),
            ));
            std::process::exit(1);
        }
        self.items = Some(items);
    }
}

impl ApplicationHandler<UiEvent> for App {
    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        // tray-icon wants the icon created once the loop is running.
        if cause == StartCause::Init {
            self.create_tray();
        }
    }

    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UiEvent) {
        match event {
            UiEvent::Mode(mode) => {
                let text = match mode {
                    Some(m) => format!("Claw Control: {m}"),
                    None => "Claw Control: controller not found".to_owned(),
                };
                if let Some(tray) = &self.tray {
                    let _ = tray.set_tooltip(Some(text));
                }
            }
            UiEvent::Menu(e) => {
                let Some(items) = &self.items else { return };
                if e.id == items.gamepad.id() {
                    let _ = self
                        .commands
                        .send(Command::SwitchTo(ControllerMode::XInput));
                } else if e.id == items.desktop.id() {
                    let _ = self
                        .commands
                        .send(Command::SwitchTo(ControllerMode::Desktop));
                } else if e.id == items.autostart.id() {
                    // The menu already flipped the check mark; make the registry match,
                    // and show the real state if writing failed.
                    let wanted = items.autostart.is_checked();
                    if claw_platform::settings::set_autostart(wanted).is_err() {
                        items.autostart.set_checked(!wanted);
                    }
                } else if e.id == items.quit.id() {
                    self.tray = None; // removes the icon
                    event_loop.exit();
                }
            }
        }
    }
}

/// A plain 32×32 icon drawn in code (a rounded red square), until a real
/// icon file exists.
fn tray_icon_image() -> Icon {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let edge = x.min(y).min(SIZE - 1 - x).min(SIZE - 1 - y);
            let inside = edge >= 2;
            rgba.extend_from_slice(if inside {
                &[0xE0, 0x1B, 0x24, 0xFF]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).expect("valid icon size")
}
