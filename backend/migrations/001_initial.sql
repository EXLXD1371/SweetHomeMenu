-- Functions valid_label and valid_image_ref are registered on every Rust connection.
CREATE TABLE categories (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (valid_label(name))
) STRICT;

CREATE TABLE ingredients (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (valid_label(name)),
    image_ref TEXT CHECK (image_ref IS NULL OR valid_image_ref(image_ref)),
    unit TEXT NOT NULL CHECK (valid_label(unit)),
    note TEXT
) STRICT;

CREATE TABLE ingredient_aliases (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    ingredient_id INTEGER NOT NULL REFERENCES ingredients(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (valid_label(name))
) STRICT;
CREATE INDEX idx_aliases_ingredient ON ingredient_aliases(ingredient_id);

CREATE TABLE dishes (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    name TEXT NOT NULL CHECK (valid_label(name)),
    image_ref TEXT CHECK (image_ref IS NULL OR valid_image_ref(image_ref)),
    cooking_difficulty INTEGER NOT NULL DEFAULT 1 CHECK (cooking_difficulty BETWEEN 1 AND 5),
    preparation_difficulty INTEGER NOT NULL DEFAULT 1 CHECK (preparation_difficulty BETWEEN 1 AND 5),
    estimated_minutes INTEGER CHECK (estimated_minutes > 0),
    category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL
) STRICT;
CREATE INDEX idx_dishes_category ON dishes(category_id);
CREATE INDEX idx_dishes_name ON dishes(name COLLATE NOCASE);

CREATE TABLE dish_ingredients (
    dish_id INTEGER NOT NULL REFERENCES dishes(id) ON DELETE CASCADE,
    ingredient_id INTEGER NOT NULL REFERENCES ingredients(id) ON DELETE RESTRICT,
    quantity_micros INTEGER CHECK (quantity_micros BETWEEN 1 AND 1000000000000000000),
    note TEXT,
    optional INTEGER NOT NULL DEFAULT 0 CHECK (optional IN (0, 1)),
    PRIMARY KEY (dish_id, ingredient_id)
) STRICT;
CREATE INDEX idx_dish_ingredients_ingredient ON dish_ingredients(ingredient_id);

-- Canonical names and aliases share one namespace, including within the same ingredient.
CREATE TRIGGER ingredient_name_insert BEFORE INSERT ON ingredients
WHEN EXISTS (SELECT 1 FROM ingredient_aliases WHERE name = NEW.name)
BEGIN SELECT RAISE(ABORT, 'ingredient name conflicts with alias'); END;
CREATE TRIGGER ingredient_name_update BEFORE UPDATE OF name ON ingredients
WHEN EXISTS (SELECT 1 FROM ingredient_aliases WHERE name = NEW.name)
BEGIN SELECT RAISE(ABORT, 'ingredient name conflicts with alias'); END;
CREATE TRIGGER alias_name_insert BEFORE INSERT ON ingredient_aliases
WHEN EXISTS (SELECT 1 FROM ingredients WHERE name = NEW.name)
BEGIN SELECT RAISE(ABORT, 'alias conflicts with ingredient name'); END;
CREATE TRIGGER alias_name_update BEFORE UPDATE OF name ON ingredient_aliases
WHEN EXISTS (SELECT 1 FROM ingredients WHERE name = NEW.name)
BEGIN SELECT RAISE(ABORT, 'alias conflicts with ingredient name'); END;

CREATE TRIGGER protect_referenced_unit BEFORE UPDATE OF unit ON ingredients
WHEN NEW.unit <> OLD.unit AND EXISTS (
    SELECT 1 FROM dish_ingredients WHERE ingredient_id = OLD.id
)
BEGIN SELECT RAISE(ABORT, 'cannot change unit of referenced ingredient'); END;
