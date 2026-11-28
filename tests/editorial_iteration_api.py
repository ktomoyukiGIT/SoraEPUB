"""訂正/ママ注記とくの字点を起動中GUIのAPI/EPUBで検証する。"""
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
source = (root / 'tests/fixtures/editorial_iteration.txt').read_text().replace('\n', '\r\n')
invalid = '［＃ルビの「不在」はママ］'
source += '𠀀' + invalid
ns = {'x':'http://www.w3.org/1999/xhtml'}
def post(path, payload):
    request = urllib.request.Request(base+path, data=json.dumps(payload).encode(), headers={'Content-Type':'application/json'})
    return urllib.request.urlopen(request)
for mode in ['vertical_rl', 'horizontal_tb']:
    payload = dict(title='', creator='', identifier='urn:test:editorial-iteration', writing_mode=mode, source=source, assets=[])
    preview = json.load(post('/api/preview', payload)); node = ET.fromstring(preview['xhtml'])
    assert len(node.findall('.//x:span[@class="notes"]', ns)) == 4
    glyphs = node.findall('.//x:span[@class="iteration-glyph"]', ns)
    assert len(glyphs) == 7
    assert [n.text for n in glyphs].count('〳〵') == 4
    assert [n.text for n in glyphs].count('〴〵') == 3
    assert [n.text for n in node.findall('.//x:rt', ns)] == ['ママ', 'ざる', 'ゆう', 'わくわく']
    blocks = preview['book']['chapters'][0]['blocks']
    assert blocks[1]['text'] == '紋附だとか［＃「紋附だとか」は底本では「絞附だとか」］。'
    assert blocks[5]['text'] == '本文前〱本文後。'
    assert preview['block_lines'] == list(range(11))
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
        assert len(chapter.findall('.//x:span[@class="notes"]', ns)) == 4
        assert len(chapter.findall('.//x:span[@class="iteration-glyph"]', ns)) == 7
        assert invalid in ''.join(chapter.itertext())
print(f'訂正/ママ・くの字API成功: {version}・縦横・4注記/7記号・本文とルビ保持・元位置・JSON往復・EPUB XML')
