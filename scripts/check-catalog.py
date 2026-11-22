"""Validate the reviewed catalog and refresh its resumable image status."""
import argparse
import json
import re
import struct
from decimal import Decimal
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--require-images', action='store_true')
parser.add_argument('--refresh-status', action='store_true')
args = parser.parse_args()
catalog = json.loads((ROOT / 'content/catalog.json').read_text(encoding='utf-8'))
review = (ROOT / 'docs/菜单汇总与核对.md').read_text(encoding='utf-8')
new_names = re.findall(r'^\| ([^|]+) \| N\d[^\n]+', review, re.M)
old_names = re.findall(r'^\| (\d+) \| ([^|]+) \|', review, re.M)
expected = {int(idx): name.strip() for idx, name in old_names}
expected.update({idx: name.strip() for idx, name in enumerate(new_names, 33)})
assert len(expected) == 631
fruit_doc = (ROOT / 'docs/水果清单.md').read_text(encoding='utf-8')
fruit_rows = [line for line in fruit_doc.splitlines() if line.startswith('| ')][2:]
fruit_names = [name for line in fruit_rows for name in line.split('|')[2].strip().split('、')]
assert len(set(fruit_names)) == len(fruit_names) == 32
varieties = {"水晶梨": 662, "皇冠梨": 663, "秋月梨": 664}
original_ids = iter([632, *range(634, 662)])
for name in fruit_names:
    idx = varieties[name] if name in varieties else next(original_ids)
    expected[idx] = name
assert {d['id']: d['name'] for d in catalog['dishes']} == expected
assert len(catalog['dishes']) == len({d['name'] for d in catalog['dishes']}) == len(expected)
ingredients = {i['name']: i for i in catalog['ingredients']}
assert len(ingredients) == len(catalog['ingredients'])
labels = [s.strip().casefold() for i in ingredients.values() for s in [i['name'], *i['aliases']]]
assert len(labels) == len(set(labels)) and all(labels)
assert all(i['unit'].strip() for i in ingredients.values())
for dish in catalog['dishes']:
    assert dish['rows'] and len(dish['rows']) == len({r['name'] for r in dish['rows']}), dish['name']
    assert 1 <= dish['cooking'] <= 5 and 1 <= dish['preparation'] <= 5
    assert dish['minutes'] is None or isinstance(dish['minutes'], int) and dish['minutes'] > 0
    if dish['id'] >= 632:
        assert dish['category'] == '水果' and [r['name'] for r in dish['rows']] == [dish['name']]
    for row in dish['rows']:
        assert set(row) == {'name', 'quantity', 'note', 'optional'}, (dish['name'], row)
        assert row['name'] in ingredients and isinstance(row['optional'], bool)
        if row['quantity'] is not None:
            assert re.fullmatch(r'\d+(?:\.\d{1,6})?', row['quantity'])
            assert 0 < Decimal(row['quantity']) <= 10**12
        if 32 < dish['id'] <= 631:
            assert row['note'].startswith('两人份估算'), dish['name']
missing = []
total_bytes = 0
for idx, name in expected.items():
    path = ROOT / f'content/images/{idx}.png'
    if not path.exists():
        missing.append(idx)
        continue
    size = path.stat().st_size
    assert 0 < size <= 20 * 1024**2, name
    with path.open('rb') as image:
        header = image.read(24)
    assert header[:8] == b'\x89PNG\r\n\x1a\n', name
    width, height = struct.unpack('>II', header[16:24])
    assert 0 < width <= 16384 and 0 < height <= 16384, name
    total_bytes += size
assert total_bytes + (ROOT / 'content/catalog.json').stat().st_size < 4 * 1024**3
if args.refresh_status:
    path = ROOT / 'content/menu-production.json'
    status = json.loads(path.read_text(encoding='utf-8'))
    for row in status:
        assert expected[row['id']] == row['name']
        row['ingredients_prepared'] = True
        row['image_ready'] = row['id'] not in missing
    path.write_text(json.dumps(status, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(f'PASS: {len(expected)} reviewed dishes, {len(ingredients)} ingredients, quantities and references.')
print(f'Images: {len(expected)-len(missing)}/{len(expected)}; {len(missing)} pending; {total_bytes/1024**2:.1f} MiB.')
if args.require_images and missing:
    raise SystemExit('Incomplete image set: ' + ', '.join(map(str, missing)))
