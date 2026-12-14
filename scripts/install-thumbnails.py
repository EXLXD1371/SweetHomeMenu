"""Seed the disposable app thumbnail cache using catalog original SHA-256 identities."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import sqlite3
from PIL import Image

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('data_dir', type=Path)
args = parser.parse_args()
project = Path(__file__).resolve().parents[1]
catalog = json.loads((project / 'content/catalog.json').read_text(encoding='utf-8'))
db = sqlite3.connect((args.data_dir.resolve() / 'menu.sqlite3').as_uri() + '?mode=ro', uri=True)
used = {r[0] for r in db.execute('SELECT image_ref FROM dishes UNION SELECT image_ref FROM ingredients') if r[0]}
jobs = []
for dish in catalog['dishes']:
    number = dish['id']
    original = project / f'content/images/{number}.jpg'
    candidates = list((project / 'content/images-s').glob(f'{number}~*.jpg'))
    plain = project / f'content/images-s/{number}.jpg'
    if plain.exists(): candidates.append(plain)
    if len(candidates) != 1: raise ValueError(f'Expected one thumbnail for {number}: {candidates}')
    small = candidates[0]
    with Image.open(small) as image:
        assert image.format == 'JPEG' and max(image.size) <= 16384
        image.verify()
    assert 0 < small.stat().st_size <= 20 * 1024 * 1024
    digest = hashlib.sha256(original.read_bytes()).hexdigest()
    if f'images/{digest}.jpg' in used: jobs.append((small, digest))
cache = args.data_dir / 'thumbnails-v1'
cache.mkdir(exist_ok=True)
for source, digest in jobs:
    temporary = cache / f'{digest}.tmp'
    shutil.copyfile(source, temporary)
    temporary.replace(cache / f'{digest}.jpg')
print(f'Installed {len(jobs)} thumbnails; database and originals unchanged.')
