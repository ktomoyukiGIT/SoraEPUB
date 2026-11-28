"""新版GUIの開始／終了型ルビAPI試験。ブラウザや既存原稿は操作しない。

python3 tests/paired_ruby_api.py http://127.0.0.1:4318
"""
import io
import json
from pathlib import Path
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

base = sys.argv[1] if len(sys.argv) > 1 else 'http://127.0.0.1:4318'
root = Path(__file__).resolve().parents[1]
version = next(line.split('"')[1] for line in (root / 'crates/soraepub-core/Cargo.toml').read_text().splitlines() if line.startswith('version = '))
assert json.load(urllib.request.urlopen(base + '/api/version'))['version'] == version
source = (root / 'tests/fixtures/paired_ruby.txt').read_text()
invalid = '［＃左にルビ付き］空《そら》色［＃左に「sky」のルビ付き終わり］'
source += '𠀀。' + invalid
original = source

def post(path, payload):
    request = urllib.request.Request(base + path, data=json.dumps(payload).encode(), headers={'Content-Type': 'application/json'})
    return urllib.request.urlopen(request)

for mode in ['vertical_rl', 'horizontal_tb']:
    payload = dict(title='開始終了ルビAPI試験', creator='', identifier='urn:test:paired-ruby', writing_mode=mode, source=source, assets=[])
    preview = json.load(post('/api/preview', payload))
    ET.fromstring(preview['xhtml'])
    assert '<rt>れんじまど</rt>' in preview['xhtml']
    assert '<rt>sky</rt>' in preview['xhtml']
    assert 'か\u309a𠀀' in preview['xhtml']
    assert invalid in preview['xhtml']
    assert preview['block_lines'] == list(range(6))
    assert len(preview['diagnostics']) == 1
    assert preview['diagnostics'][0]['byte_offset'] == source.encode().rfind(invalid.encode())
    with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as book:
        chapters = []
        for name in book.namelist():
            if name.endswith(('.xml', '.opf', '.xhtml')):
                raw = book.read(name)
                ET.fromstring(raw)
                if name.startswith('OEBPS/text/'):
                    chapters.append(raw.decode())
        assert any('<rt>れんじまど</rt>' in text and invalid in text for text in chapters)
    assert payload['source'] == original
print(f'開始／終了型ルビGUI API成功: {version}・縦横・外字・左右ルビ・元位置診断・原稿保持・EPUB XML')
