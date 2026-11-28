"""起動中GUIで訓点・本文保持・診断・EPUB XMLを検証する。
python3 tests/kunten_api.py http://127.0.0.1:4318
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
source = (root / 'tests/fixtures/kunten.txt').read_text().replace('\n', '\r\n')
invalid = '［＃（ABC）］'
source += '𠀀' + invalid
ns = {'x': 'http://www.w3.org/1999/xhtml'}
def post(path, payload):
    request = urllib.request.Request(base + path, data=json.dumps(payload).encode(), headers={'Content-Type': 'application/json'})
    return urllib.request.urlopen(request)
for mode in ['vertical_rl', 'horizontal_tb']:
    payload = dict(title='', creator='', identifier='urn:test:kunten', writing_mode=mode, source=source, assets=[])
    preview = json.load(post('/api/preview', payload))
    node = ET.fromstring(preview['xhtml'])
    assert len(node.findall('.//x:sub[@class="kaeriten"]', ns)) == 11
    assert len(node.findall('.//x:sup[@class="okurigana"]', ns)) == 11
    assert preview['block_lines'] == list(range(8))
    first = preview['book']['chapters'][0]['blocks'][0]
    assert first['text'] == '自女王國東度海千餘里。'
    assert [(r['start'], r['end'], r['value']) for r in first['ranges']] == [(1, 1, '二'), (4, 4, '一'), (6, 6, 'レ')]
    assert len(preview['diagnostics']) == 1
    assert preview['diagnostics'][0]['byte_offset'] == source.encode().rfind(invalid.encode())
    restored = json.loads(json.dumps(dict(format='soraepub-project', version=1, **payload)))
    restored.pop('format'); restored.pop('version')
    assert json.load(post('/api/preview', restored)) == preview
    with zipfile.ZipFile(io.BytesIO(post('/api/export', restored).read())) as book:
        for name in book.namelist():
            if name.endswith(('.xml', '.opf', '.xhtml')):
                ET.fromstring(book.read(name))
        chapter = ET.fromstring(book.read('OEBPS/text/chapter1.xhtml'))
        assert len(chapter.findall('.//x:sub[@class="kaeriten"]', ns)) == 11
        assert len(chapter.findall('.//x:sup[@class="okurigana"]', ns)) == 11
        assert invalid in ''.join(chapter.itertext())
print(f'訓点API成功: {version}・縦横・22訓点・本文/原稿保持・CRLF/診断位置・制作データ契約往復・EPUB XML')
