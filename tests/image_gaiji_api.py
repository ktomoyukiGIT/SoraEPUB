"""利用者提供画像の画像外字を新版APIで確認する。既存ブラウザは操作しない。

python3 tests/image_gaiji_api.py http://127.0.0.1:4318
"""
import io
import json
from pathlib import Path
import sys
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

base = sys.argv[1] if len(sys.argv) > 1 else 'http://127.0.0.1:4318'
root = Path(__file__).resolve().parents[1]
version = next(line.split('"')[1] for line in (root / 'crates/soraepub-core/Cargo.toml').read_text().splitlines() if line.startswith('version = '))
assert json.load(urllib.request.urlopen(base + '/api/version'))['version'] == version
image = b'GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b'
source = (root / 'tests/fixtures/image_gaiji.txt').read_text().replace('\n', '\r\n')
invalid = '※［＃画像外字（../bad.png）：説明］'
source += '𠀀' + invalid

def post(path, payload):
    request = urllib.request.Request(base + path, data=json.dumps(payload).encode(), headers={'Content-Type': 'application/json'})
    return urllib.request.urlopen(request)

ns = {'x': 'http://www.w3.org/1999/xhtml'}
for mode in ['vertical_rl', 'horizontal_tb']:
    payload = dict(title='', creator='', identifier='urn:test:image-gaiji', writing_mode=mode, source=source, assets=[])
    preview = json.load(post('/api/preview', payload))
    node = ET.fromstring(preview['xhtml'])
    assert len(node.findall('.//x:img[@class="gaiji"]', ns)) == 4
    assert len(node.findall('.//x:figure', ns)) == 0
    assert preview['block_lines'] == list(range(5))
    assert len(preview['diagnostics']) == 1
    assert preview['diagnostics'][0]['byte_offset'] == source.encode().rfind(invalid.encode())
    first = preview['book']['chapters'][0]['blocks'][0]
    assert first['text'] == '前※後。'
    metadata = first['ranges'][0]['kind']['gaiji_image']
    assert metadata == dict(path='art.gif', alt='外字の代替説明', source='※［＃画像外字（art.gif）：外字の代替説明］')
    try:
        post('/api/export', payload)
        raise AssertionError('画像欠落を見逃した')
    except urllib.error.HTTPError as error:
        assert error.code == 400
        assert 'art.gif' in error.read().decode()
    payload['assets'] = [dict(path='art.gif', media_type='image/gif', data=list(image), cover=False)]
    # 制作データと同じ原稿・画像契約をJSONで往復し、表示が一致することを確認する。
    restored = json.loads(json.dumps(dict(format='soraepub-project', version=1, **payload)))
    restored.pop('format')
    restored.pop('version')
    assert json.load(post('/api/preview', restored)) == preview
    with zipfile.ZipFile(io.BytesIO(post('/api/export', restored).read())) as book:
        assert book.read('OEBPS/images/art.gif') == image
        assert book.namelist().count('OEBPS/images/art.gif') == 1
        for name in book.namelist():
            if name.endswith(('.xml', '.opf', '.xhtml')):
                ET.fromstring(book.read(name))
        chapter = ET.fromstring(book.read('OEBPS/text/chapter1.xhtml'))
        assert len(chapter.findall('.//x:img[@class="gaiji"]', ns)) == 4
print(f'画像外字API成功: {version}・縦横・原注記・CRLF・元位置・欠落拒否・原稿/画像JSON往復・EPUB XML/画像同梱')
