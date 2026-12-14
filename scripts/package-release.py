"""Build a Windows single-EXE release with the complete built-in menu image archive.

After `npm.cmd run desktop:build -- -- --locked`, run this with Python 3.
The unsigned PE executable can carry a ZIP overlay. The Rust host reads that
archive directly; users do not need Python, source files or a separate resource folder.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
RELEASE = ROOT / 'release'
VERSION = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
CATALOG = json.loads((ROOT / 'content/catalog.json').read_text(encoding='utf-8'))
EXE = RELEASE / 'SweetHomeMenu.exe'
NOTES = f'版本说明-{VERSION}.md'


def digest(stream):
    value = hashlib.sha256()
    for block in iter(lambda: stream.read(1024 * 1024), b''):
        value.update(block)
    return value.hexdigest()


def embed():
    RELEASE.mkdir(exist_ok=True)
    source = ROOT / 'target/release/sweethome-menu-app.exe'
    with tempfile.NamedTemporaryFile(dir=RELEASE, suffix='.exe', delete=False) as temp:
        staged = Path(temp.name)
        with source.open('rb') as stream:
            shutil.copyfileobj(stream, temp)
    try:
        # Only the ID-addressed detail JPEGs belong in the overlay.
        with zipfile.ZipFile(staged, 'a', compression=zipfile.ZIP_STORED, allowZip64=True) as archive:
            for dish in CATALOG['dishes']:
                image = ROOT / 'content/images' / f"{dish['id']}.jpg"
                if not image.is_file() or not 0 < image.stat().st_size <= 500_000:
                    raise ValueError(f'Invalid catalog image: {image}')
                with image.open('rb') as stream:
                    if stream.read(3) != b'\xff\xd8\xff':
                        raise ValueError(f'Expected JPEG: {image}')
                archive.write(image, f"images/{dish['id']}.jpg")
            archive.comment = b'SweetHomeMenu built-in catalog v1'
        verify_embedded(staged)
        staged.replace(EXE)
    finally:
        if staged.exists():
            staged.unlink()
    print(f'Embedded {len(CATALOG["dishes"])} full-resolution images in {EXE}', flush=True)


def verify_embedded(executable):
    with zipfile.ZipFile(executable) as archive:
        expected = {f"images/{d['id']}.jpg" for d in CATALOG['dishes']}
        if set(archive.namelist()) != expected or len(archive.namelist()) != len(expected):
            raise ValueError('The EXE does not contain the complete catalog')
        for name in expected:
            with archive.open(name) as embedded, (ROOT / 'content' / name).open('rb') as original:
                if digest(embedded) != digest(original):
                    raise ValueError(f'Embedded image differs: {name}')


def package():
    verify_embedded(EXE)
    (RELEASE / '使用说明.txt').write_text(f'''家的菜单 SweetHomeMenu {VERSION} — Windows 11 x64

双击 SweetHomeMenu.exe 即可使用，无需源码、Node.js、Rust 或数据库服务器。
EXE 内置完整的 663 道菜品、食材与分类资料、高清配图和压缩小图。
首次启动自动准备内置菜单，请等候加载完成；无需联网下载或手动导入。
已经使用过只含水果的旧版时，会一次性补齐其他菜品。
已有同名菜品、食材单位、用餐记录会保留；以后不会反复补回删除的菜。
内置详情图保留原分辨率，每张不超过 0.5 MB。升级时自动替换匹配的旧版内置图，保留自选图片。

新增功能：按日期记录用餐、即时匹配菜名；导出 TXT、Markdown、CSV、XLSX。
详细更新与验证范围见“{NOTES}”。
运行依赖系统 Microsoft Edge WebView2 Runtime，本 EXE 尚未进行代码签名。

数据目录：%LOCALAPPDATA%/com.sweethomemenu.client/
替换旧版前退出应用，保留数据目录，建议先导出 .shmenu 完整备份。
换电脑时通过完整备份迁移个人数据；仅复制 EXE 会载入内置菜单。
完整备份数据版本为 2，旧版应用不支持恢复新版备份。

SHA256SUMS.txt 提供包内文件的 SHA-256 校验值。
''', encoding='utf-8-sig', newline='\r\n')
    shutil.copyfile(ROOT / f'docs/releases/{VERSION}.md', RELEASE / NOTES)
    files = ['SweetHomeMenu.exe', '使用说明.txt', NOTES]
    checksums = []
    for name in files:
        with (RELEASE / name).open('rb') as stream:
            checksums.append(f'{digest(stream)}  {name}')
    (RELEASE / 'SHA256SUMS.txt').write_text('\n'.join(checksums) + '\n', encoding='utf-8')
    archive_name = f'SweetHomeMenu-{VERSION}-windows-x64.zip'
    with zipfile.ZipFile(RELEASE / archive_name, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=6, allowZip64=True) as archive:
        for name in files + ['SHA256SUMS.txt']:
            archive.write(RELEASE / name, f'SweetHomeMenu-{VERSION}/{name}')
    with zipfile.ZipFile(RELEASE / archive_name) as archive:
        for name in files + ['SHA256SUMS.txt']:
            with archive.open(f'SweetHomeMenu-{VERSION}/{name}') as packed, (RELEASE / name).open('rb') as local:
                if digest(packed) != digest(local):
                    raise ValueError(f'Packaged file differs: {name}')
    with (RELEASE / archive_name).open('rb') as stream:
        checksums.append(f'{digest(stream)}  {archive_name}')
    (RELEASE / f'SHA256SUMS-{VERSION}.txt').write_text('\n'.join(checksums) + '\n', encoding='utf-8')
    print(f'Created and verified {archive_name}', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('phase', nargs='?', choices=('all', 'embed', 'package'), default='all')
    args = parser.parse_args()
    if args.phase in ('all', 'embed'):
        embed()
    if args.phase in ('all', 'package'):
        package()
