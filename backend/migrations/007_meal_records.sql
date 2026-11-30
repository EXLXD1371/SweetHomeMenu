CREATE TABLE meal_records (
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id > 0 AND id <= 9007199254740991),
    date TEXT NOT NULL CHECK (valid_meal_date(date)),
    dish_id INTEGER REFERENCES dishes(id) ON DELETE SET NULL,
    name TEXT NOT NULL CHECK (valid_label(name)),
    position INTEGER NOT NULL CHECK (position >= 0),
    UNIQUE (date, dish_id),
    UNIQUE (date, position)
) STRICT;
CREATE INDEX meal_records_dish ON meal_records(dish_id);
