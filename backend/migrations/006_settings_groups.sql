-- Preserve all identities and links while replacing the single-level category schema.
CREATE TABLE dish_groups (
 id INTEGER PRIMARY KEY CHECK(id > 0),
 name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK(valid_label(name)),
 position INTEGER NOT NULL DEFAULT 0 CHECK(position >= 0),
 fruit_default INTEGER NOT NULL DEFAULT 0 CHECK(fruit_default IN (0,1))
) STRICT;
CREATE TABLE ingredient_groups (
 id INTEGER PRIMARY KEY CHECK(id > 0),
 name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK(valid_label(name)),
 position INTEGER NOT NULL DEFAULT 0 CHECK(position >= 0)
) STRICT;
INSERT INTO dish_groups(id,name,position,fruit_default) SELECT id,name,id,name='水果' FROM categories;
CREATE TEMP TABLE saved_categories AS SELECT * FROM categories;
CREATE TEMP TABLE saved_dishes AS SELECT * FROM dishes;
CREATE TEMP TABLE saved_links AS SELECT * FROM dish_ingredients;
DROP TABLE dish_ingredients;
DROP TABLE dishes;
DROP TABLE categories;
CREATE TABLE categories (
 id INTEGER PRIMARY KEY CHECK(id > 0),
 name TEXT NOT NULL COLLATE NOCASE CHECK(valid_label(name)),
 group_id INTEGER NOT NULL REFERENCES dish_groups(id) ON DELETE CASCADE,
 position INTEGER NOT NULL DEFAULT 0 CHECK(position >= 0),
 UNIQUE(group_id,name)
) STRICT;
INSERT INTO categories(id,name,group_id) SELECT id,CASE WHEN name='水果' THEN '水果' ELSE '未细分' END,id FROM saved_categories;
CREATE TABLE dishes (
 id INTEGER PRIMARY KEY CHECK(id > 0),
 name TEXT NOT NULL CHECK(valid_label(name)),
 image_ref TEXT CHECK(image_ref IS NULL OR valid_image_ref(image_ref)),
 cooking_difficulty INTEGER NOT NULL DEFAULT 1 CHECK(cooking_difficulty BETWEEN 1 AND 5),
 preparation_difficulty INTEGER NOT NULL DEFAULT 1 CHECK(preparation_difficulty BETWEEN 1 AND 5),
 estimated_minutes INTEGER CHECK(estimated_minutes > 0),
 category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
 fruit INTEGER NOT NULL DEFAULT 0 CHECK(fruit IN (0,1))
) STRICT;
INSERT INTO dishes SELECT d.*,COALESCE((SELECT fruit_default FROM dish_groups WHERE id=d.category_id),0) FROM saved_dishes d;
CREATE INDEX idx_dishes_category ON dishes(category_id);
CREATE INDEX idx_dishes_name ON dishes(name COLLATE NOCASE);
CREATE TABLE dish_ingredients (
 dish_id INTEGER NOT NULL REFERENCES dishes(id) ON DELETE CASCADE,
 ingredient_id INTEGER NOT NULL REFERENCES ingredients(id) ON DELETE RESTRICT,
 quantity_micros INTEGER CHECK(quantity_micros BETWEEN 1 AND 1000000000000000000),
 note TEXT,
 optional INTEGER NOT NULL DEFAULT 0 CHECK(optional IN (0,1)),
 PRIMARY KEY(dish_id,ingredient_id)
) STRICT;
INSERT INTO dish_ingredients SELECT * FROM saved_links;
CREATE INDEX idx_dish_ingredients_ingredient ON dish_ingredients(ingredient_id);
DROP TABLE saved_categories;
DROP TABLE saved_dishes;
DROP TABLE saved_links;
ALTER TABLE ingredients ADD COLUMN group_id INTEGER REFERENCES ingredient_groups(id) ON DELETE SET NULL;
CREATE INDEX idx_ingredients_group ON ingredients(group_id);
INSERT INTO ingredient_groups(name,position) VALUES ('蔬菜',0),('肉禽',1),('水产',2),('蛋奶',3),('粮油',4),('调味品',5),('水果',6);
INSERT INTO categories(name,group_id,position)
SELECT seeds.name,g.id,seeds.position FROM (
 SELECT '荤菜' AS parent,'禽类' AS name,1 AS position UNION ALL
 SELECT '荤菜','猪肉类',2 UNION ALL SELECT '荤菜','牛肉类',3 UNION ALL
 SELECT '荤菜','羊肉类',4 UNION ALL SELECT '荤菜','海鲜类',5 UNION ALL SELECT '荤菜','综合荤菜',6 UNION ALL
 SELECT '素菜','叶菜类',1 UNION ALL SELECT '素菜','根茎类',2 UNION ALL SELECT '素菜','菌菇类',3 UNION ALL SELECT '素菜','豆制品类',4 UNION ALL
 SELECT '汤','肉汤',1 UNION ALL SELECT '汤','蔬菜汤',2 UNION ALL SELECT '汤','海鲜汤',3 UNION ALL
 SELECT '主食','米饭类',1 UNION ALL SELECT '主食','面食类',2 UNION ALL SELECT '主食','粥类',3
) seeds JOIN dish_groups g ON g.name=seeds.parent;
