use crate::{
    D, MainWindow,
    data::{self, Change},
    domain::{Expense, month},
    view::{Session, Target, Undo, lang, parse, reset},
};
use chrono::{Local, Months, NaiveDate as Date};
use slint::ComponentHandle;
use std::path::Path;

type Result<T = ()> = std::result::Result<T, &'static str>;
const FAILED: &str = "save_failed";
const INVALID: &str = "invalid";

fn preferences(ui: &MainWindow) -> [(&'static str, i32); 6] {
    let d = ui.global::<D>();
    [
        ("lang", d.get_lang()),
        ("theme", d.get_theme()),
        ("palette", d.get_palette()),
        ("chart", d.get_chart()),
        ("updates", ui.get_updates() as i32),
        ("hidden", ui.get_hidden() as i32),
    ]
}

pub fn open(ui: &MainWindow, path: &Path, verified: bool) -> Result<Option<Session>> {
    let today = Local::now().date_naive();
    let setup = ui.get_mode() == 1;
    let limit = if setup {
        Some((
            today,
            lang(ui)
                .parse_amount(&ui.get_budget(), None)
                .ok_or(INVALID)?,
        ))
    } else {
        None
    };
    if !cfg!(windows)
        && setup
        && (ui.get_password().chars().count() < 8 || ui.get_password() != ui.get_confirm())
    {
        return Err("repeat");
    }
    std::fs::create_dir_all(path.parent().ok_or(FAILED)?).map_err(|_| FAILED)?;
    #[cfg(windows)]
    let key = crate::windows::key(path).map_err(|_| "protected_error")?;
    #[cfg(not(windows))]
    let key = zeroize::Zeroizing::new(ui.get_password().as_bytes().to_vec());
    ui.set_password("".into());
    ui.set_confirm("".into());
    let mut db = data::open(path, &key).map_err(|_| "protected_error")?;
    drop(key);
    let read = |key| data::pref(&db, key).map_err(|_| "protected_error");
    let lock = read("lock")? != 0;
    let configured = read("setup")? != 0;
    if configured && setup {
        ui.set_mode(0);
        return Err("protected_error");
    }
    if configured {
        let d = ui.global::<D>();
        d.set_lang(read("lang")?.clamp(0, 10));
        d.set_theme(read("theme")?.clamp(0, 2));
        d.set_palette(read("palette")?.clamp(0, 3));
        d.set_chart(read("chart")?.clamp(0, 2));
        ui.set_hidden(read("hidden")? != 0);
        ui.set_auto_lock(lock);
        ui.set_updates(read("updates")? != 0);
        if cfg!(windows) && lock && !verified {
            ui.set_mode(0);
            return Ok(None);
        }
    } else if !setup {
        ui.set_mode(1);
        return Ok(None);
    } else {
        let mut prefs = preferences(ui).to_vec();
        prefs.push(("setup", 1));
        data::settings(&mut db, &prefs, limit).map_err(|_| FAILED)?;
    }
    let mut session = Session::new(db, today).map_err(|_| "protected_error")?;
    ui.set_page(0);
    reset(ui, session.date);
    session.render(ui).map_err(|_| FAILED)?;
    ui.set_mode(2);
    Ok(Some(session))
}

impl Session {
    fn edit(&mut self, ui: &MainWindow, e: Option<Expense>) {
        let l = lang(ui);
        ui.set_amount(
            e.as_ref()
                .map(|v| l.input(v.cents))
                .unwrap_or_default()
                .into(),
        );
        ui.set_category(e.as_ref().map_or(0, |v| v.category as i32));
        ui.set_note(
            e.as_ref()
                .map(|v| v.note.clone())
                .unwrap_or_default()
                .into(),
        );
        ui.set_date(
            l.date(
                e.as_ref()
                    .map_or_else(|| Local::now().date_naive(), |v| v.date),
            )
            .into(),
        );
        ui.set_existing(e.is_some());
        self.editing = e;
        ui.set_editing(true);
    }

    fn save_expense(&mut self, ui: &MainWindow, today: Date) -> Result {
        let note = ui.get_note();
        if note.encode_utf16().count() > 500 || note.contains('\0') {
            return Err("note_too_long");
        }
        if !(0..8).contains(&ui.get_category()) {
            return Err(INVALID);
        }
        let e = Expense {
            id: 0,
            cents: lang(ui)
                .parse_amount(&ui.get_amount(), self.editing.as_ref().map(|e| e.cents))
                .ok_or(INVALID)?,
            date: parse(lang(ui), &ui.get_date()).ok_or(INVALID)?,
            category: ui.get_category() as usize,
            note: note.trim().to_owned(),
        };
        let op = match &self.editing {
            Some(old) => Change::Edit(old, &e),
            None => Change::Add(&e),
        };
        data::change(&mut self.db, op).map_err(|_| FAILED)?;
        if month(e.date) != self.date || ui.get_page() == 3 {
            self.select_month(e.date, today);
            ui.set_page(1);
            reset(ui, self.date);
        }
        if let (Some(Undo::RemoveCopy(copy)), Some(old)) = (&self.undo, &self.editing)
            && copy.id == old.id
        {
            self.undo = None;
        }
        self.editing = None;
        ui.set_editing(false);
        Ok(())
    }

    pub fn handle(&mut self, ui: &MainWindow, key: &str, index: i32) -> Result {
        let today = Local::now().date_naive();
        if ui.get_editing() && !matches!(key, "cancel" | "save" | "delete" | "duplicate") {
            return Ok(());
        }
        match key {
            "new" => {
                self.edit(ui, None);
                return Ok(());
            }
            "cancel" => {
                self.editing = None;
                ui.set_editing(false);
                return Ok(());
            }
            "save" if ui.get_editing() => self.save_expense(ui, today)?,
            "save" if ui.get_page() == 3 => {
                let existing = data::limit(&self.db, self.date).map_err(|_| FAILED)?;
                let limit = lang(ui)
                    .parse_amount(&ui.get_budget(), existing)
                    .ok_or(INVALID)?;
                data::settings(&mut self.db, &preferences(ui), Some((self.date, limit)))
                    .map_err(|_| FAILED)?;
                ui.set_page(if self.date == month(today) { 0 } else { 2 });
            }
            "preferences" | "language" => {
                if ui.get_page() == 3 {
                    data::settings(&mut self.db, &preferences(ui), None).map_err(|_| FAILED)?;
                    ui.set_month(lang(ui).month(self.date).into());
                    if key == "language"
                        && let Some(value) = crate::domain::amount(&ui.get_budget())
                    {
                        ui.set_budget(lang(ui).input(value).into());
                    }
                    self.translate_categories(ui, lang(ui));
                }
                return Ok(());
            }
            "lock" | "verified-lock" => {
                data::settings(&mut self.db, &[("lock", ui.get_auto_lock() as i32)], None)
                    .map_err(|_| FAILED)?;
                return Ok(());
            }
            "delete" => {
                let item = self.editing.as_ref().ok_or(INVALID)?;
                data::change(&mut self.db, Change::Delete(item)).map_err(|_| FAILED)?;
                self.undo = self.editing.take().map(Undo::Restore);
                ui.set_editing(false);
            }
            "duplicate" => {
                let original = self.editing.as_ref().ok_or(INVALID)?;
                let mut copy = Expense {
                    date: today,
                    ..original.clone()
                };
                data::change(&mut self.db, Change::Duplicate(original, &copy))
                    .map_err(|_| FAILED)?;
                copy.id = self.db.last_insert_rowid();
                self.undo = Some(Undo::RemoveCopy(copy));
                self.editing = None;
                ui.set_editing(false);
            }
            "undo" => {
                let op = match &self.undo {
                    Some(Undo::Restore(e)) => Change::Restore(e),
                    Some(Undo::RemoveCopy(e)) => Change::Delete(e),
                    None => return Ok(()),
                };
                data::change(&mut self.db, op).map_err(|_| FAILED)?;
                self.undo = None;
                ui.set_undo(false);
                if ui.get_page() == 3 {
                    return Ok(());
                }
            }
            "dismiss" => {
                self.undo = None;
                ui.set_undo(false);
                return Ok(());
            }
            "hide" => {
                let hidden = !ui.get_hidden();
                data::settings(&mut self.db, &[("hidden", hidden as i32)], None)
                    .map_err(|_| FAILED)?;
                ui.set_hidden(hidden);
                return Ok(());
            }
            "search" | "page" => {
                if key == "search" {
                    ui.set_searching(true)
                }
                if ui.get_page() != 1 || index != 1 {
                    reset(ui, self.date);
                }
                ui.set_page(index);
            }
            "row" | "slice" => {
                let target = if key == "slice" {
                    *self.segments.get(index as usize).ok_or(INVALID)?
                } else if ui.get_page() == 2 {
                    use slint::Model;
                    Target::Category(
                        ui.get_rows()
                            .row_data(index as usize)
                            .ok_or(INVALID)?
                            .category as usize,
                    )
                } else {
                    Target::Expense(index as usize)
                };
                match target {
                    Target::Expense(i) => {
                        self.edit(ui, Some(self.items.get(i).ok_or(INVALID)?.clone()));
                        return Ok(());
                    }
                    Target::Category(i) => {
                        reset(ui, self.date);
                        ui.set_filter(i as i32 + 1);
                        ui.set_page(1)
                    }
                    Target::Budget => ui.set_page(3),
                }
            }
            "month" => {
                let d = match index {
                    -1 => self.date - Months::new(1),
                    1 => self.date + Months::new(1),
                    _ => month(today),
                };
                if !(Date::from_ymd_opt(1, 1, 1).unwrap()
                    ..=Date::from_ymd_opt(9999, 12, 1).unwrap())
                    .contains(&d)
                {
                    return Ok(());
                }
                self.select_month(d, today);
                ui.set_period(0);
            }
            "clear" => reset(ui, self.date),
            "filter" | "refresh" => (),
            _ => return Ok(()),
        }
        self.render_at(ui, today).map_err(|_| FAILED)
    }
}
