use crate::{
    D, MainWindow, Row, Slice, data,
    domain::{self, Expense, last, month},
    locale::Lang,
};
use chrono::{Days, Local, Months, NaiveDate as Date};
use rusqlite::Connection;
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};

pub fn model<T: 'static + Clone>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

pub fn lang(ui: &MainWindow) -> Lang {
    Lang::resolve(ui.global::<D>().get_lang())
}

pub fn parse(l: Lang, input: &str) -> Option<Date> {
    let d = Date::parse_from_str(input.trim(), l.date_format()).ok()?;
    (d >= Date::from_ymd_opt(1, 1, 1)? && d <= Date::from_ymd_opt(9999, 12, 31)?).then_some(d)
}

pub fn reset(ui: &MainWindow, date: Date) {
    ui.set_query("".into());
    ui.set_filter(0);
    ui.set_period(0);
    set_month_range(ui, date);
}

fn set_month_range(ui: &MainWindow, date: Date) {
    let l = lang(ui);
    ui.set_from(l.date(date).into());
    ui.set_until(l.date(last(date)).into());
}

pub fn slice_at(ui: &MainWindow, x: f32, y: f32) -> i32 {
    if !(0.68..=0.99).contains(&x.hypot(y)) {
        return -1;
    }
    let target = (x.atan2(-y) / std::f32::consts::TAU).rem_euclid(1.);
    ui.get_slices()
        .iter()
        .position(|s| target >= s.start && target < s.end)
        .map_or(-1, |i| i as i32)
}

pub enum Undo {
    Restore(Expense),
    RemoveCopy(Expense),
}

pub struct Session {
    pub db: Connection,
    pub date: Date,
    follows_current_month: bool,
    category_language: Option<i32>,
    pub items: Vec<Expense>,
    pub undo: Option<Undo>,
    pub editing: Option<Expense>,
    pub segments: Vec<Target>,
    colors: Vec<Color>,
}

#[derive(Clone, Copy)]
pub enum Target {
    Category(usize),
    Expense(usize),
    Budget,
}

fn change_detail(l: Lang, current: i64, previous: i64) -> String {
    if previous == 0 {
        return l.t("new_spending");
    }
    let delta = current - previous;
    let rate = i128::from(delta).abs() * 10000 / i128::from(previous);
    format!(
        "{} {} · {} ({})",
        l.t("previous_month"),
        l.money(previous),
        difference(l, delta),
        l.percent(rate)
    )
}

fn difference(l: Lang, delta: i64) -> String {
    match delta.cmp(&0) {
        std::cmp::Ordering::Equal => l.t("equal_total"),
        std::cmp::Ordering::Greater => l.t("spent_more").replace("%1$s", &l.money(delta)),
        std::cmp::Ordering::Less => l.t("spent_less").replace("%1$s", &l.money(-delta)),
    }
}

impl Session {
    pub fn new(db: Connection, today: Date) -> rusqlite::Result<Self> {
        let colors = db
            .prepare("SELECT color FROM categories ORDER BY display_order")?
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|s| {
                let rgb = u32::from_str_radix(s?.trim_start_matches('#'), 16)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
                Ok(Color::from_argb_encoded(0xff000000 | rgb))
            })
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if colors.len() != 8 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(Self {
            db,
            date: month(today),
            follows_current_month: true,
            category_language: None,
            items: vec![],
            undo: None,
            editing: None,
            segments: vec![],
            colors,
        })
    }

    pub fn translate_categories(&mut self, ui: &MainWindow, l: Lang) {
        if self.category_language != Some(l.0) {
            let mut names: Vec<SharedString> =
                domain::CATEGORIES.iter().map(|k| l.t(k).into()).collect();
            ui.set_categories(model(names.clone()));
            names.insert(0, l.t("all_categories").into());
            ui.set_filters(model(names));
            self.category_language = Some(l.0);
        }
    }

    pub fn render(&mut self, ui: &MainWindow) -> rusqlite::Result<()> {
        self.render_at(ui, Local::now().date_naive())
    }

    pub fn select_month(&mut self, date: Date, today: Date) {
        self.date = month(date);
        self.follows_current_month = self.date == month(today);
    }

    pub(crate) fn render_at(&mut self, ui: &MainWindow, today: Date) -> rusqlite::Result<()> {
        let l = lang(ui);
        let page = ui.get_page();
        if page == 0 {
            self.follows_current_month = true;
        }
        if self.follows_current_month && self.date != month(today) {
            self.date = month(today);
            if page != 1 || ui.get_period() != 4 {
                set_month_range(ui, self.date);
            }
        }
        let date = self.date;
        ui.set_month(l.month(date).into());
        let limit = data::limit(&self.db, date)?;
        ui.set_budget(limit.map(|n| l.input(n)).unwrap_or_default().into());
        ui.set_undo(self.undo.is_some());
        ui.set_duplicated(matches!(self.undo, Some(Undo::RemoveCopy(_))));
        self.translate_categories(ui, l);
        if page == 3 {
            return Ok(());
        }
        let (from, to) = match (page, ui.get_period()) {
            (1, 1) => (today, today),
            (1, 2) => (today - Days::new(6), today),
            (1, 3) => (today - Days::new(29), today),
            (1, 4) => match (parse(l, &ui.get_from()), parse(l, &ui.get_until())) {
                (Some(start), Some(end)) if start <= end => (start, end),
                _ => {
                    self.items.clear();
                    ui.set_rows(ModelRc::default());
                    ui.set_total("—".into());
                    ui.set_count("".into());
                    ui.set_error(l.t("invalid").into());
                    return Ok(());
                }
            },
            _ => (date, last(date)),
        };
        if page == 2 {
            self.items.clear();
            return self.summary(ui, l);
        }
        self.items = data::expenses(&self.db, from, to)?;
        if page == 1 {
            let key = domain::search_key(&ui.get_query());
            let category = ui.get_filter();
            self.items.retain(|e| {
                (category == 0 || category == e.category as i32 + 1)
                    && (key.is_empty() || domain::search_key(&e.note).contains(&key))
            });
            let total: i128 = self.items.iter().map(|e| i128::from(e.cents)).sum();
            ui.set_count(
                l.t("result_count")
                    .replace("%1$d", &self.items.len().to_string())
                    .into(),
            );
            ui.set_total(l.money(total).into());
        } else {
            let spent: i64 = self
                .items
                .iter()
                .try_fold(0i64, |sum, e| sum.checked_add(e.cents))
                .ok_or(rusqlite::Error::InvalidQuery)?;
            ui.set_spent(l.money(spent).into());
            let b = domain::budget(limit.unwrap_or(1), spent, today);
            ui.set_days(b.days.to_string().into());
            ui.set_status(if limit.is_some() { b.status } else { "" }.into());
            ui.set_daily(
                if limit.is_some() {
                    l.money(b.daily)
                } else {
                    "—".into()
                }
                .into(),
            );
            ui.set_balance(l.money(b.remaining).into());
            ui.set_percent(
                if limit.is_some() {
                    l.percent(b.hundredths)
                } else {
                    "—".into()
                }
                .into(),
            );
            ui.set_limit(l.money(limit.unwrap_or(0)).into());
            ui.set_ratio(b.hundredths.min(10000) as f32 / 10000.);
            self.chart(ui, l, spent, limit.unwrap_or(0));
        }
        let mut previous = None;
        let rows = self
            .items
            .iter()
            .take(if page == 0 { 4 } else { usize::MAX })
            .map(|e| {
                let cat = l.t(domain::CATEGORIES[e.category]);
                let heading = if page == 1 && previous != Some(e.date) {
                    l.date(e.date)
                } else {
                    String::new()
                };
                previous = Some(e.date);
                let name = if e.note.is_empty() {
                    cat.clone()
                } else {
                    e.note.clone()
                };
                let subtitle = if page == 0 {
                    format!("{}   ·   {}", cat, l.date(e.date))
                } else if !e.note.is_empty() {
                    cat
                } else {
                    String::new()
                };
                Row {
                    heading: heading.into(),
                    name: name.into(),
                    subtitle: subtitle.into(),
                    value: l.money(e.cents).into(),
                    category: e.category as i32,
                    tint: self.colors[e.category],
                    ..Default::default()
                }
            })
            .collect();
        ui.set_rows(model(rows));
        Ok(())
    }

    fn summary(&self, ui: &MainWindow, l: Lang) -> rusqlite::Result<()> {
        let prev = self.date - Months::new(1);
        let previous = data::monthly_totals(&self.db, prev)?;
        let current = data::monthly_totals(&self.db, self.date)?;
        let spent: i64 = current.iter().sum();
        ui.set_spent(l.money(spent).into());
        ui.set_comparison(l.t("compare_month").replace("%1$s", &l.month(prev)).into());
        ui.set_delta(difference(l, spent - previous.iter().sum::<i64>()).into());
        let mut indices: Vec<_> = (0..8)
            .filter(|&i| current[i] > 0 || previous[i] > 0)
            .collect();
        indices.sort_by_key(|&i| std::cmp::Reverse(current[i]));
        ui.set_rows(model(
            indices
                .into_iter()
                .map(|i| {
                    let p = i128::from(current[i]) * 10000 / i128::from(spent.max(1));
                    Row {
                        category: i as i32,
                        name: l.t(domain::CATEGORIES[i]).into(),
                        tint: self.colors[i],
                        value: l.money(current[i]).into(),
                        share: l.percent(p).into(),
                        portion: p as f32 / 10000.,
                        subtitle: change_detail(l, current[i], previous[i]).into(),
                        ..Default::default()
                    }
                })
                .collect(),
        ));
        Ok(())
    }

    fn chart(&mut self, ui: &MainWindow, l: Lang, spent: i64, limit: i64) {
        self.segments.clear();
        let mut slices = vec![];
        let full = spent.max(limit);
        let mut sum = 0;
        let mut push = |target, name: String, n: i64, tint| {
            if n <= 0 {
                return;
            }
            self.segments.push(target);
            // Floating point is used only for normalized drawing coordinates.
            let start = sum as f64 / full as f64;
            sum += n;
            slices.push(Slice {
                name: name.into(),
                value: l.money(n).into(),
                tint,
                start: start as f32,
                end: (sum as f64 / full as f64) as f32,
            });
        };
        match ui.global::<D>().get_chart() {
            1 => {
                for (i, n) in totals(&self.items).into_iter().enumerate() {
                    push(
                        Target::Category(i),
                        l.t(domain::CATEGORIES[i]),
                        n,
                        self.colors[i],
                    );
                }
            }
            2 => {
                for (i, e) in self.items.iter().enumerate() {
                    let name = if e.note.is_empty() {
                        l.t(domain::CATEGORIES[e.category])
                    } else {
                        e.note.clone()
                    };
                    push(Target::Expense(i), name, e.cents, self.colors[i % 8]);
                }
            }
            _ => {
                ui.set_slices(ModelRc::default());
                return;
            }
        }
        push(
            Target::Budget,
            l.t("remaining"),
            limit - spent,
            Color::from_rgb_u8(172, 183, 185),
        );
        ui.set_slices(model(slices));
    }
}

fn totals(items: &[Expense]) -> [i64; 8] {
    let mut totals = [0; 8];
    // The database transaction bounds the sum of all positive amounts per month.
    for e in items {
        totals[e.category] += e.cents
    }
    totals
}
#[test]
fn category_change_rates() {
    let l = Lang(0);
    assert_eq!(change_detail(l, 10, 0), l.t("new_spending"));
    for (current, previous, expected) in [
        (3, 2, "50,00%"),
        (0, 1, "100,00%"),
        (2, 3, "33,33%"),
        (20, 20, "0,00%"),
        (i64::MAX, 1, "922337203685477580600,00%"),
    ] {
        assert!(change_detail(l, current, previous).contains(expected));
    }
}
