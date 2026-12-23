CREATE TABLE categories (
    id INTEGER PRIMARY KEY CHECK(id BETWEEN 1 AND 8),
    name_key TEXT UNIQUE NOT NULL,
    icon TEXT NOT NULL,
    color TEXT NOT NULL,
    display_order INTEGER UNIQUE NOT NULL
) STRICT;
INSERT INTO categories VALUES
    (1,'cat_food','food','#E98942',1),
    (2,'cat_grocery','cart','#24A67C',2),
    (3,'cat_transport','bus','#488CEA',3),
    (4,'cat_fun','games','#9867DB',4),
    (5,'cat_health','heart','#E15B5B',5),
    (6,'cat_bills','bill','#109DA7',6),
    (7,'cat_shopping','bag','#E0649B',7),
    (8,'cat_other','more','#798794',8);
CREATE TABLE expenses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    amount_cents INTEGER NOT NULL CHECK(amount_cents > 0),
    category_id INTEGER NOT NULL REFERENCES categories(id),
    expense_date TEXT NOT NULL CHECK(date(expense_date) IS expense_date),
    note TEXT NOT NULL CHECK(length(note) <= 500),
    created_at INTEGER NOT NULL DEFAULT(unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT(unixepoch())
) STRICT;
CREATE INDEX by_day ON expenses(expense_date, id);
CREATE TABLE budgets (
    year_month TEXT PRIMARY KEY,
    limit_cents INTEGER NOT NULL CHECK(limit_cents > 0)
) STRICT;
CREATE TABLE preferences (key TEXT PRIMARY KEY, value INTEGER NOT NULL) STRICT;
PRAGMA user_version=1;
