"""起動済み新版GUIで外字APIを確認する。既存原稿・ブラウザは操作しない。

python3 tests/gaiji_api.py http://127.0.0.1:4318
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
source = '［＃太字］｜※［＃か半濁点、1-4-87］《よみ》［＃太字終わり］※［＃補助漢字、第4水準2-1-1］\r\n前※［＃予約、1-13-80］後'

def post(path, payload):
    request = urllib.request.Request(base + path, data=json.dumps(payload).encode(), headers={'Content-Type': 'application/json'})
    return urllib.request.urlopen(request)

for mode in ['vertical_rl', 'horizontal_tb']:
    payload = dict(title='外字API試験', creator='', identifier='urn:test:jis-gaiji', writing_mode=mode, source=source, assets=[])
    preview = json.load(post('/api/preview', payload))
    ET.fromstring(preview['xhtml'])
    assert 'か\u309a' in preview['xhtml'] and '𠂉' in preview['xhtml']
    assert '<rt>よみ</rt>' in preview['xhtml']
    assert '※［＃予約、1-13-80］' in preview['xhtml']
    assert preview['block_lines'] == [0, 1]
    assert len(preview['diagnostics']) == 1
    assert preview['diagnostics'][0]['byte_offset'] == source.encode().rfind('※'.encode())
    with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as book:
        chapters = []
        for name in book.namelist():
            if name.endswith(('.xml', '.opf', '.xhtml')):
                raw = book.read(name)
                ET.fromstring(raw)
                if name.startswith('OEBPS/text/'):
                    chapters.append(raw.decode())
        assert any('か\u309a' in text and '𠂉' in text for text in chapters)
print(f'外字GUI API成功: {version}・縦横・複数Unicode・補助漢字・ルビ・元位置診断・EPUB XML')
