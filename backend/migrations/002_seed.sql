-- Applied once, in the migration transaction. Never restore deleted/edited defaults on startup.
INSERT INTO categories (name) VALUES ('荤菜'), ('素菜'), ('汤'), ('主食');
INSERT INTO ingredients (name, unit) VALUES
    ('番茄', '个'), ('鸡蛋', '个'), ('猪肉', '克'), ('西兰花', '克'),
    ('虾仁', '克'), ('黄瓜', '根'), ('排骨', '克'), ('玉米', '根'),
    ('大米', '克'), ('土豆', '个'), ('青椒', '个'), ('葱', '克'),
    ('姜', '克'), ('蒜', '克'), ('盐', '克'), ('糖', '克'),
    ('食用油', '毫升'), ('生抽', '毫升'), ('醋', '毫升'), ('面粉', '克');
INSERT INTO ingredient_aliases (ingredient_id, name)
    SELECT id, '西红柿' FROM ingredients WHERE name = '番茄';
INSERT INTO ingredient_aliases (ingredient_id, name)
    SELECT id, '青花菜' FROM ingredients WHERE name = '西兰花';
INSERT INTO ingredient_aliases (ingredient_id, name)
    SELECT id, '马铃薯' FROM ingredients WHERE name = '土豆';
INSERT INTO ingredient_aliases (ingredient_id, name)
    SELECT id, '苞米' FROM ingredients WHERE name = '玉米';
