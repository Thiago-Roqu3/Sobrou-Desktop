use crate::domain::{Expense, last, month};
use chrono::NaiveDate as Date;
use rusqlite::{Connection, OptionalExtension, Result, TransactionBehavior, ffi, params};
use std::path::Path;

pub fn open(path: &Path, key: &[u8]) -> Result<Connection> {
    if key.is_empty() || key.len() > i32::MAX as usize {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut db = Connection::open(path)?;
    // SAFETY: the live connection exclusively owns this handle. SQLCipher
    // copies the supplied bytes during this call, before any database access.
    let rc = unsafe { ffi::sqlite3_key(db.handle(), key.as_ptr().cast(), key.len() as i32) };
    if rc != ffi::SQLITE_OK {
        return Err(rusqlite::Error::SqliteFailure(ffi::Error::new(rc), None));
    }
    db.query_row("PRAGMA cipher_version", [], |r| r.get::<_, String>(0))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY;")?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    match tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))? {
        0 => tx.execute_batch(include_str!("schema.sql"))?,
        1 => (),
        _ => return Err(rusqlite::Error::InvalidQuery),
    }
    tx.commit()?;
    Ok(db)
}

pub fn pref(db: &Connection, key: &str) -> Result<i32> {
    Ok(db
        .query_row("SELECT value FROM preferences WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or(0))
}

pub fn settings(
    db: &mut Connection,
    prefs: &[(&str, i32)],
    limit: Option<(Date, i64)>,
) -> Result<()> {
    let tx = db.transaction()?;
    for (key, value) in prefs {
        tx.execute(
            "INSERT OR REPLACE INTO preferences VALUES(?1,?2)",
            params![key, value],
        )?;
    }
    if let Some((date, cents)) = limit {
        tx.execute(
            "INSERT OR REPLACE INTO budgets VALUES(?1,?2)",
            params![date.format("%Y-%m").to_string(), cents],
        )?;
    }
    tx.commit()
}

pub fn limit(db: &Connection, date: Date) -> Result<Option<i64>> {
    db.query_row(
        "SELECT limit_cents FROM budgets WHERE year_month=?1",
        [date.format("%Y-%m").to_string()],
        |r| r.get(0),
    )
    .optional()
}

pub fn monthly_totals(db: &Connection, date: Date) -> Result<[i64; 8]> {
    let mut totals = [0; 8];
    let mut stmt = db.prepare_cached(
        "SELECT category_id-1, SUM(amount_cents) FROM expenses
         WHERE expense_date BETWEEN ?1 AND ?2 GROUP BY category_id",
    )?;
    let mut rows = stmt.query([month(date), last(date)])?;
    while let Some(row) = rows.next()? {
        let category = usize::from(row.get::<_, u8>(0)?);
        *totals
            .get_mut(category)
            .ok_or(rusqlite::Error::InvalidQuery)? = row.get(1)?;
    }
    Ok(totals)
}

pub fn expenses(db: &Connection, from: Date, to: Date) -> Result<Vec<Expense>> {
    db.prepare_cached(
        "SELECT id,amount_cents,category_id-1,expense_date,note FROM expenses
                WHERE expense_date BETWEEN ?1 AND ?2 ORDER BY expense_date DESC,id DESC",
    )?
    .query_map([from, to], |r| {
        Ok(Expense {
            id: r.get(0)?,
            cents: r.get(1)?,
            category: r.get::<_, u8>(2)? as usize,
            date: r.get(3)?,
            note: r.get(4)?,
        })
    })?
    .collect()
}

pub enum Change<'a> {
    Add(&'a Expense),
    Duplicate(&'a Expense, &'a Expense),
    Edit(&'a Expense, &'a Expense),
    Delete(&'a Expense),
    Restore(&'a Expense),
}

pub fn change(db: &mut Connection, change: Change) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Change::Duplicate(old, _) | Change::Edit(old, _) | Change::Delete(old) = change {
        let unchanged: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM expenses
            WHERE id=?1 AND amount_cents=?2 AND category_id=?3 AND expense_date=?4 AND note=?5)",
            params![
                old.id,
                old.cents,
                old.category as i64 + 1,
                old.date,
                old.note
            ],
            |r| r.get(0),
        )?;
        if !unchanged {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
    }
    let item = match change {
        Change::Delete(old) => {
            tx.execute("DELETE FROM expenses WHERE id=?1", [old.id])?;
            return tx.commit();
        }
        Change::Edit(old, e) => {
            tx.execute("UPDATE expenses SET amount_cents=?1,category_id=?2,expense_date=?3,note=?4,updated_at=unixepoch() WHERE id=?5",
                       params![e.cents,e.category as i64+1,e.date,e.note,old.id])?;
            e
        }
        Change::Add(e) | Change::Duplicate(_, e) | Change::Restore(e) => {
            let id = matches!(change, Change::Restore(_)).then_some(e.id);
            tx.execute("INSERT INTO expenses(amount_cents,category_id,expense_date,note,id) VALUES(?1,?2,?3,?4,?5)",
                       params![e.cents,e.category as i64+1,e.date,e.note,id])?;
            e
        }
    };
    // SQLite's integer SUM fails on overflow. Roll back even on restore or a move between months.
    tx.query_row(
        "SELECT SUM(amount_cents) FROM expenses WHERE expense_date BETWEEN ?1 AND ?2",
        [month(item.date), last(item.date)],
        |r| r.get::<_, i64>(0),
    )?;
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_round_trip_and_transaction_guards() {
        let path = std::env::temp_dir().join(format!(
            "sobrou-{}-{}.db",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let mut db = open(&path, b"test key").unwrap();
        let d = Date::from_ymd_opt(2028, 2, 29).unwrap();
        settings(&mut db, &[("lang", 3)], Some((d, 1))).unwrap();
        assert_eq!(limit(&db, d).unwrap(), Some(1));
        assert_eq!(limit(&db, d.succ_opt().unwrap()).unwrap(), None);
        assert_eq!(
            db.query_row("PRAGMA foreign_keys", [], |row| row.get::<_, i32>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            db.query_row("PRAGMA temp_store", [], |row| row.get::<_, i32>(0))
                .unwrap(),
            2
        );
        let item = Expense {
            id: 1,
            cents: 1,
            category: 0,
            date: d,
            note: "Café ' ?".into(),
        };
        change(&mut db, Change::Add(&item)).unwrap();
        let max = Expense {
            cents: i64::MAX,
            ..item.clone()
        };
        assert!(change(&mut db, Change::Add(&max)).is_err());
        change(&mut db, Change::Edit(&item, &max)).unwrap();
        assert!(change(&mut db, Change::Delete(&item)).is_err());
        assert!(change(&mut db, Change::Duplicate(&item, &item)).is_err());
        assert!(change(&mut db, Change::Edit(&item, &item)).is_err());
        change(&mut db, Change::Delete(&max)).unwrap();
        change(&mut db, Change::Restore(&max)).unwrap();
        drop(db);
        assert!(!std::fs::read(&path).unwrap().starts_with(b"SQLite format"));
        assert!(open(&path, b"wrong").is_err());
        let db = open(&path, b"test key").unwrap();
        assert_eq!(pref(&db, "lang").unwrap(), 3);
        assert_eq!(expenses(&db, d, d).unwrap(), [max]);
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}
