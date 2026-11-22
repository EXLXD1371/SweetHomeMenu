DELETE FROM pending_examples WHERE name='梨';
INSERT INTO categories(name) VALUES ('水果') ON CONFLICT(name) DO NOTHING;
INSERT OR IGNORE INTO pending_examples(name) VALUES ('水晶梨'), ('皇冠梨'), ('秋月梨'), ('李子');

-- Catalog IDs are not local database IDs. Identify the unedited old seed by
-- its image digest, default dish fields and single original ingredient link.
CREATE TEMP TABLE retired_pear AS
SELECT d.id, r.ingredient_id
FROM dishes d
JOIN categories c ON c.id=d.category_id
JOIN dish_ingredients r ON r.dish_id=d.id
JOIN ingredients i ON i.id=r.ingredient_id
WHERE d.name='梨' AND c.name='水果' AND i.name='梨'
  AND d.image_ref='images/ac7c2ee78421933d4f98799ad8399e3ee099b39ecf5f6e1dae5de9f8ace4057d.png'
  AND d.estimated_minutes IS NULL AND d.cooking_difficulty=1 AND d.preparation_difficulty=1
  AND r.quantity_micros IS NULL AND r.note IS NULL AND r.optional=0
  AND (SELECT count(*) FROM dish_ingredients WHERE dish_id=d.id)=1;
DELETE FROM dishes WHERE id IN (SELECT id FROM retired_pear);
DELETE FROM ingredients WHERE id IN (SELECT ingredient_id FROM retired_pear)
  AND unit='个' AND note IS NULL AND image_ref IS NULL
  AND id NOT IN (SELECT ingredient_id FROM dish_ingredients)
  AND id NOT IN (SELECT ingredient_id FROM ingredient_aliases);
DROP TABLE retired_pear;
