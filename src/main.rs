#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod data;
mod domain;
mod locale;
#[cfg(windows)]
mod updates;
mod view;
#[cfg(windows)]
mod windows;

use chrono::Local;
use slint::{
    ComponentHandle, Timer, TimerMode,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            event::WindowEvent,
            keyboard::{KeyCode, PhysicalKey},
            window::Theme,
        },
    },
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
use view::lang;

slint::include_modules!();

#[cfg(windows)]
fn authenticate(ui: &MainWindow, enable: bool) {
    ui.set_busy(true);
    let weak = ui.as_weak();
    slint::spawn_local(async move {
        if let Some(ui) = weak.upgrade() {
            let success = windows::verify(ui.window()).await == Some(true);
            ui.set_busy(false);
            if success {
                ui.invoke_action(
                    if enable {
                        "verified-lock"
                    } else {
                        "verified-open"
                    }
                    .into(),
                    0,
                );
            } else {
                if enable {
                    ui.set_auto_lock(false)
                }
                ui.set_error(lang(&ui).t("protected_error").into());
            }
        }
    })
    .unwrap();
}

fn shortcuts(ui: &MainWindow, idle: Rc<Cell<Instant>>) {
    let weak = ui.as_weak();
    let mut ctrl = false;
    ui.window().on_winit_window_event(move |_, event| {
        use EventResult::{PreventDefault, Propagate};
        let Some(ui) = weak.upgrade() else {
            return Propagate;
        };
        if matches!(
            event,
            WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::CursorMoved { .. }
                | WindowEvent::Touch(_)
        ) {
            idle.set(Instant::now());
        }
        match event {
            WindowEvent::ThemeChanged(t) => ui.global::<D>().set_system_dark(*t == Theme::Dark),
            WindowEvent::ModifiersChanged(m) => ctrl = m.state().control_key(),
            WindowEvent::Focused(false) => ctrl = false,
            WindowEvent::KeyboardInput { event, .. }
                if event.state.is_pressed() && !event.repeat =>
            {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return Propagate;
                };
                use KeyCode::*;
                let (key, n) = match code {
                    Escape if ui.get_editing() => ("cancel", 0),
                    _ if !ctrl => return Propagate,
                    KeyS if ui.get_mode() != 2 => ("open", 0),
                    _ if ui.get_mode() != 2 => return Propagate,
                    KeyS => ("save", 0),
                    _ if ui.get_editing() => return Propagate,
                    KeyN => ("new", 0),
                    KeyF => ("search", 1),
                    KeyZ if ui.get_undo() => ("undo", 0),
                    Digit1 => ("page", 0),
                    Digit2 => ("page", 1),
                    Digit3 => ("page", 2),
                    Digit4 => ("page", 3),
                    _ => return Propagate,
                };
                ui.invoke_action(key.into(), n);
                return PreventDefault;
            }
            _ => (),
        }
        Propagate
    });
}

fn clear_session(ui: &MainWindow) {
    ui.set_mode(0);
    ui.set_editing(false);
    ui.set_rows(Default::default());
    ui.set_slices(Default::default());
    ui.set_note("".into());
    ui.set_amount("".into());
    ui.set_query("".into());
    ui.set_balance(Default::default());
    ui.set_limit(Default::default());
    ui.set_spent(Default::default());
    ui.set_daily(Default::default());
    ui.set_days(Default::default());
    ui.set_percent(Default::default());
    ui.set_status(Default::default());
    ui.set_comparison(Default::default());
    ui.set_delta(Default::default());
    ui.set_budget(Default::default());
    ui.set_date(Default::default());
    ui.set_from(Default::default());
    ui.set_until(Default::default());
    ui.set_total(Default::default());
    ui.set_count(Default::default());
    ui.set_password(Default::default());
    ui.set_confirm(Default::default());
    ui.set_available(Default::default());
    ui.set_page(0);
    ui.set_category(0);
    ui.set_filter(0);
    ui.set_period(0);
    ui.set_ratio(0.);
    ui.set_searching(false);
    ui.set_existing(false);
    ui.set_undo(false);
    ui.set_duplicated(false);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ui = MainWindow::new()?;
    ui.global::<D>().set_lang(10);
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    let path = dirs::data_local_dir()
        .ok_or("Local data directory unavailable")?
        .join("Sobrou")
        .join("sobrou.db");
    let state = RefCell::new(None::<view::Session>);
    ui.set_windows(cfg!(windows));
    ui.on_update_message(|version, i| {
        locale::Lang::resolve(i)
            .t("update_found")
            .replace("%1$s", &version)
            .into()
    });
    #[cfg(windows)]
    let checks = Timer::default();
    ui.global::<D>()
        .on_lookup(|key, i| locale::Lang::resolve(i).t(&key).into());
    let weak = ui.as_weak();
    ui.on_find_slice(move |x, y| weak.upgrade().map_or(-1, |ui| view::slice_at(&ui, x, y)));
    let first = !path.try_exists()?;
    let weak = ui.as_weak();
    ui.on_action(move |action, index| {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_busy() {
            return;
        }
        let key = action.as_str();
        let mut session = state.borrow_mut();
        ui.set_error("".into());
        if key == "timeout" {
            #[cfg(windows)]
            checks.stop();
            *session = None;
            clear_session(&ui);
            return;
        }
        #[cfg(windows)]
        if (key == "open" && ui.get_mode() == 0 && ui.get_auto_lock())
            || (key == "lock" && ui.get_auto_lock())
        {
            authenticate(&ui, key == "lock");
            return;
        }
        #[cfg(windows)]
        if key == "release" && session.is_some() {
            let _ = updates::open(&ui);
            return;
        }
        let result = if let Some(s) = session.as_mut() {
            s.handle(&ui, key, index)
        } else if matches!(key, "open" | "startup" | "verified-open") {
            app::open(&ui, &path, key == "verified-open").map(|s| *session = s)
        } else {
            ui.set_month(lang(&ui).month(Local::now().date_naive()).into());
            Ok(())
        };
        #[cfg(windows)]
        if result.is_ok() && session.is_some() {
            if !ui.get_updates() {
                checks.stop();
                ui.set_available("".into());
            } else if !checks.running() {
                updates::check(&ui);
                let weak = ui.as_weak();
                checks.start(
                    TimerMode::Repeated,
                    Duration::from_secs(12 * 3600),
                    move || {
                        if let Some(ui) = weak.upgrade()
                            && ui.get_mode() == 2
                            && ui.get_updates()
                        {
                            updates::check(&ui);
                        }
                    },
                );
            }
        }
        if let Err(message) = result {
            if matches!(key, "lock" | "verified-lock") {
                ui.set_auto_lock(!ui.get_auto_lock())
            }
            ui.set_error(lang(&ui).t(message).into());
        }
    });
    let idle = Rc::new(Cell::new(Instant::now()));
    shortcuts(&ui, idle.clone());
    let timer = Timer::default();
    let weak = ui.as_weak();
    let mut date = Local::now().date_naive();
    timer.start(TimerMode::Repeated, Duration::from_secs(10), move || {
        let Some(ui) = weak.upgrade() else { return };
        let now = Local::now().date_naive();
        if ui.get_mode() == 2
            && ui.get_auto_lock()
            && idle.get().elapsed() >= Duration::from_secs(300)
        {
            ui.invoke_action("timeout".into(), 0);
        } else if date != now && !ui.get_editing() && ui.get_page() != 3 {
            date = now;
            ui.invoke_action("refresh".into(), 0);
        }
    });
    if first {
        ui.set_mode(1)
    } else if cfg!(windows) {
        ui.invoke_action("startup".into(), 0);
    }
    ui.set_month(lang(&ui).month(date).into());
    ui.show()?;
    ui.global::<D>().set_system_dark(
        ui.window().with_winit_window(|w| w.theme()).flatten() == Some(Theme::Dark),
    );
    slint::run_event_loop()?;
    Ok(())
}

#[cfg(test)]
mod tests;
