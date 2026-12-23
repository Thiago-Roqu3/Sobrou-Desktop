use super::*;
use slint::{
    Model,
    platform::{
        self,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};

struct Headless;
impl platform::Platform for Headless {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn platform::WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

fn render(ui: &MainWindow, name: &str) {
    platform::update_timers_and_animations();
    let snap = ui.window().take_snapshot().unwrap();
    if let Some(path) = std::env::var_os("SOBROU_TEST_SNAPSHOTS") {
        let file = format!("{name}-{}x{}.rgba", snap.width(), snap.height());
        std::fs::write(std::path::PathBuf::from(path).join(file), snap.as_bytes()).unwrap();
    }
}

#[test]
fn native_workflow() {
    platform::set_platform(Box::new(Headless)).unwrap();
    let ui = MainWindow::new().unwrap();
    ui.global::<D>()
        .on_lookup(|key, i| locale::Lang(i).t(&key).into());
    ui.window().set_size(slint::PhysicalSize::new(1140, 820));
    ui.set_windows(true);
    ui.set_mode(1);
    let today = Local::now().date_naive();
    ui.set_month(lang(&ui).month(today).into());
    ui.show().unwrap();
    render(&ui, "setup");
    let path = std::env::temp_dir().join(format!(
        "sobrou-ui-{}-{}.db",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    ui.set_budget("0".into());
    assert!(app::open(&ui, &path, false).is_err());
    assert!(!path.exists());
    ui.set_budget("3.000,00".into());
    ui.set_password("test-only".into());
    ui.set_confirm("test-only".into());
    let mut app = app::open(&ui, &path, false).unwrap().unwrap();
    assert_eq!(ui.get_mode(), 2);
    for (i, value, note) in [
        (3, "148,00", "Cinema"),
        (1, "398,50", "Mercado Central"),
        (2, "72,50", "Transporte"),
        (0, "35", "Café da manhã"),
    ] {
        app.handle(&ui, "new", 0).unwrap();
        assert_eq!(ui.get_date(), lang(&ui).date(today));
        ui.set_category(i);
        ui.set_amount(value.into());
        ui.set_note(note.into());
        app.handle(&ui, "save", 0).unwrap();
    }
    assert_eq!(ui.get_spent(), "R$ 654,00");
    assert_eq!(ui.get_balance(), "R$ 2.346,00");
    render(&ui, "home");
    ui.global::<D>().set_chart(1);
    app.render(&ui).unwrap();
    render(&ui, "chart");
    assert_eq!(ui.get_slices().row_count(), 5);
    app.handle(&ui, "slice", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 1);
    app.handle(&ui, "clear", 0).unwrap();
    ui.set_query("CAFE".into());
    app.handle(&ui, "filter", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 1);
    render(&ui, "history");
    app.handle(&ui, "row", 0).unwrap();
    render(&ui, "editor");
    app.handle(&ui, "delete", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 0);
    app.handle(&ui, "undo", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 1);
    app.handle(&ui, "page", 2).unwrap();
    render(&ui, "summary");
    assert_eq!(ui.get_rows().row_data(0).unwrap().name, "Mercado");
    ui.window().set_size(slint::PhysicalSize::new(800, 620));
    app.handle(&ui, "page", 3).unwrap();
    render(&ui, "settings");
    ui.global::<D>().set_theme(2);
    ui.global::<D>().set_lang(2);
    app.handle(&ui, "page", 0).unwrap();
    render(&ui, "dark");
    assert_eq!(ui.get_spent(), "R$ 654.00");
    ui.global::<D>().set_chart(2);
    app.render(&ui).unwrap();
    assert_eq!(view::slice_at(&ui, 0., -0.82), 0);
    app.handle(&ui, "slice", 0).unwrap();
    ui.set_amount("40".into());
    app.handle(&ui, "save", 0).unwrap();
    app.handle(&ui, "page", 1).unwrap();
    for period in [1, 2, 3] {
        ui.set_period(period);
        app.handle(&ui, "filter", 0).unwrap();
        assert_eq!(ui.get_total(), "R$ 659.00");
    }
    ui.set_from("invalid".into());
    app.handle(&ui, "filter", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 0);
    app.handle(&ui, "page", 3).unwrap();
    app.handle(&ui, "preferences", 0).unwrap();
    drop(app);
    ui.set_mode(0);
    ui.set_password("test-only".into());
    let reopened = app::open(&ui, &path, false).unwrap().unwrap();
    assert_eq!(ui.get_spent(), "R$ 659.00");
    assert_eq!(ui.global::<D>().get_chart(), 2);
    drop(reopened);
    std::fs::remove_file(&path).unwrap();
    #[cfg(windows)]
    std::fs::remove_file(path.with_extension("key")).unwrap();
}
