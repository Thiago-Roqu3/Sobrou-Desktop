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
fn month_rollover_preserves_history_filters_and_manual_months() {
    platform::set_platform(Box::new(Headless)).unwrap();
    let ui = MainWindow::new().unwrap();
    let december = chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let january = december.succ_opt().unwrap();
    let mut db = data::open(std::path::Path::new(":memory:"), b"test-only").unwrap();
    for (date, cents) in [(december, 100), (january, 200)] {
        let expense = domain::Expense {
            id: 0,
            cents,
            category: 1,
            date,
            note: "Mercado".into(),
        };
        data::change(&mut db, data::Change::Add(&expense)).unwrap();
    }
    let mut app = view::Session::new(db, december).unwrap();

    ui.set_page(1);
    view::reset(&ui, app.date);
    ui.set_query("mercado".into());
    ui.set_filter(2);
    app.render_at(&ui, january).unwrap();
    assert_eq!(app.date, january);
    assert_eq!(ui.get_query(), "mercado");
    assert_eq!(ui.get_filter(), 2);
    assert_eq!(ui.get_from(), lang(&ui).date(january));
    assert_eq!(app.items.len(), 1);
    assert_eq!(app.items[0].date, january);

    let february = chrono::NaiveDate::from_ymd_opt(2027, 2, 1).unwrap();
    ui.set_period(1);
    app.render_at(&ui, january.succ_opt().unwrap()).unwrap();
    assert!(app.items.is_empty());
    app.render_at(&ui, january).unwrap();
    assert_eq!(app.items.len(), 1);
    ui.set_period(4);
    app.render_at(&ui, february).unwrap();
    assert_eq!(ui.get_from(), lang(&ui).date(january));
    assert_eq!(ui.get_period(), 4);
    assert_eq!(app.items[0].date, january);

    ui.set_page(2);
    app.select_month(december, february);
    app.render_at(&ui, february).unwrap();
    assert_eq!(app.date, domain::month(december));
    app.select_month(january, january);
    app.render_at(&ui, february).unwrap();
    assert_eq!(app.date, february);
}

#[test]
fn native_workflow() {
    platform::set_platform(Box::new(Headless)).unwrap();
    let ui = MainWindow::new().unwrap();
    ui.global::<D>()
        .on_lookup(|key, i| locale::Lang::resolve(i).t(&key).into());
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
    let original = app.items[0].clone();
    app.handle(&ui, "duplicate", 0).unwrap();
    assert!(ui.get_duplicated() && ui.get_undo());
    assert_eq!(app.items.len(), 2);
    assert_ne!(app.items[0].id, original.id);
    assert_eq!(app.items[0].date, today);
    app.handle(&ui, "page", 3).unwrap();
    ui.set_budget("123,45".into());
    app.handle(&ui, "undo", 0).unwrap();
    assert_eq!(ui.get_budget(), "123,45");
    app.handle(&ui, "page", 1).unwrap();
    ui.set_query("CAFE".into());
    app.handle(&ui, "filter", 0).unwrap();
    assert_eq!(app.items, [original]);
    app.handle(&ui, "row", 0).unwrap();
    app.handle(&ui, "delete", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 0);
    app.handle(&ui, "undo", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 1);
    app.handle(&ui, "page", 2).unwrap();
    render(&ui, "summary");
    assert!(
        ui.get_rows()
            .row_data(0)
            .unwrap()
            .subtitle
            .contains(&lang(&ui).t("new_spending"))
    );
    assert_eq!(ui.get_rows().row_data(0).unwrap().name, "Mercado");
    ui.window().set_size(slint::PhysicalSize::new(800, 620));
    app.handle(&ui, "page", 3).unwrap();
    render(&ui, "settings");
    for i in 0..10 {
        ui.global::<D>().set_lang(i);
        app.handle(&ui, "language", 0).unwrap();
        let l = lang(&ui);
        assert_eq!(ui.get_budget(), l.input(300000));
        app.handle(&ui, "page", 0).unwrap();
        assert_eq!(ui.get_spent(), l.money(65400));
        app.handle(&ui, "page", 3).unwrap();
    }
    ui.global::<D>().set_theme(2);
    ui.global::<D>().set_lang(2);
    app.handle(&ui, "language", 0).unwrap();
    assert_eq!(
        ui.get_categories().row_data(0).unwrap(),
        lang(&ui).t("cat_food")
    );
    app.handle(&ui, "page", 0).unwrap();
    render(&ui, "dark");
    assert_eq!(ui.get_spent(), "$654.00");
    ui.global::<D>().set_chart(2);
    app.render(&ui).unwrap();
    assert_eq!(view::slice_at(&ui, 0., -0.82), 0);
    app.handle(&ui, "slice", 0).unwrap();
    ui.set_amount("40".into());
    app.handle(&ui, "save", 0).unwrap();
    app.handle(&ui, "page", 1).unwrap();
    for period in [1, 2, 3, 4] {
        ui.set_period(period);
        app.handle(&ui, "filter", 0).unwrap();
        assert_eq!(ui.get_total(), "$659.00");
    }
    ui.set_from("invalid".into());
    app.handle(&ui, "filter", 0).unwrap();
    assert_eq!(ui.get_rows().row_count(), 0);
    app.handle(&ui, "page", 3).unwrap();
    ui.set_updates(true);
    app.handle(&ui, "preferences", 0).unwrap();
    ui.set_updates(false);
    drop(app);
    ui.set_mode(0);
    ui.set_password("test-only".into());
    let reopened = app::open(&ui, &path, false).unwrap().unwrap();
    assert_eq!(ui.get_spent(), "$659.00");
    assert!(ui.get_updates());
    assert_eq!(ui.global::<D>().get_chart(), 2);
    ui.set_page(3);
    ui.global::<D>().set_lang(10);
    let mut reopened = reopened;
    reopened.handle(&ui, "language", 0).unwrap();
    drop(reopened);
    ui.set_mode(0);
    ui.set_password("test-only".into());
    ui.global::<D>().set_lang(0);
    let automatic = app::open(&ui, &path, false).unwrap().unwrap();
    assert_eq!(ui.global::<D>().get_lang(), 10);
    assert_eq!(lang(&ui).0, locale::Lang::resolve(10).0);
    #[cfg(windows)]
    {
        let mut automatic = automatic;
        ui.set_auto_lock(true);
        automatic.handle(&ui, "verified-lock", 0).unwrap();
        automatic.handle(&ui, "new", 0).unwrap();
        ui.set_note("private test note".into());
        ui.set_amount("123".into());
        ui.set_query("private".into());
        drop(automatic);
        clear_session(&ui);
        assert_eq!(ui.get_mode(), 0);
        assert!(!ui.get_editing());
        assert!(ui.get_balance().is_empty() && ui.get_spent().is_empty());
        assert!(ui.get_note().is_empty() && ui.get_amount().is_empty());
        assert!(ui.get_budget().is_empty() && ui.get_query().is_empty());
        assert_eq!(ui.get_rows().row_count(), 0);
        assert_eq!(ui.get_slices().row_count(), 0);
        assert!(app::open(&ui, &path, false).unwrap().is_none());
        assert_eq!(ui.get_mode(), 0);
        assert!(ui.get_auto_lock());
        assert!(ui.get_spent().is_empty());
    }
    #[cfg(not(windows))]
    drop(automatic);
    std::fs::remove_file(&path).unwrap();
    #[cfg(windows)]
    std::fs::remove_file(path.with_extension("key")).unwrap();
}

#[test]
fn summary_matches_history_for_large_month() {
    let db = data::open(std::path::Path::new(":memory:"), b"test-only").unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    db.execute_batch(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<10000)
         INSERT INTO expenses(amount_cents, category_id, expense_date, note)
         SELECT i, 1+i%8, CASE WHEN i%2=0 THEN '2024-02-01' ELSE '2024-02-29' END, 'Mercado' FROM n;
         INSERT INTO expenses(amount_cents,category_id,expense_date,note)
         VALUES(1,1,'2024-01-31',''),(1,1,'2024-03-01','');",
    )
    .unwrap();
    let history = || {
        let mut sums = [0i64; 8];
        for item in data::expenses(&db, domain::month(date), date).unwrap() {
            sums[item.category] += item.cents;
        }
        sums
    };
    let summary = || data::monthly_totals(&db, date).unwrap();
    let expected = history();
    assert_eq!(expected.iter().sum::<i64>(), 50_005_000);
    assert_eq!(summary(), expected);
    if std::env::var_os("SOBROU_BENCH").is_some() {
        for query in [&history as &dyn Fn() -> [i64; 8], &summary] {
            let start = std::time::Instant::now();
            for _ in 0..50 {
                assert_eq!(query(), expected);
            }
            eprintln!("Mean per month: {:?}", start.elapsed() / 50);
        }
    }
}
