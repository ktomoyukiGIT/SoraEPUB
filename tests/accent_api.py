"""アクセント分解と任意の利用者サンプルをAPI検証する。ブラウザは操作しない。

python3 tests/accent_api.py http://127.0.0.1:4318 [サンプルフォルダ]
"""
import hashlib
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

def post(path, payload):
    request = urllib.request.Request(base + path, data=json.dumps(payload).encode(), headers={'Content-Type': 'application/json'})
    return urllib.request.urlopen(request)

def export_text(payload):
    with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as book:
        texts = []
        for name in book.namelist():
            if name.endswith(('.xml', '.opf', '.xhtml')):
                node = ET.fromstring(book.read(name))
                if name.startswith('OEBPS/text/'):
                    texts.append(''.join(node.itertext()))
        return '\n'.join(texts)

source = (root / 'tests/fixtures/accents.txt').read_text().replace('\n', '\r\n')
invalid = '〔e\'〔A`〕〕'
source += '𠀀' + invalid + '後［＃未知］'
for mode in ['vertical_rl', 'horizontal_tb']:
    payload = dict(title='', creator='', identifier='urn:test:accents', writing_mode=mode, source=source, assets=[])
    preview = json.load(post('/api/preview', payload))
    text = ''.join(ET.fromstring(preview['xhtml']).itertext())
    assert 'Étude À Ô' in text and 'æ Æ œ Œ ß' in text
    assert invalid in text and '〔本全集第一巻所収〕' in text
    assert preview['block_lines'] == list(range(6))
    assert len(preview['diagnostics']) == 2
    assert [d['byte_offset'] for d in preview['diagnostics']] == [source.encode().rfind(invalid.encode()), source.encode().find('［＃未知］'.encode())]
    text = export_text(payload)
    assert 'Étude À Ô' in text and invalid in text
print(f'アクセントGUI API成功: {version}・縦横・CRLF・元位置診断・EPUB XML')

if len(sys.argv) > 2:
    for file in sorted(Path(sys.argv[2]).glob('*.txt')):
        raw = file.read_bytes()
        source = raw.decode('utf-8')
        for mode in ['vertical_rl', 'horizontal_tb']:
            payload.update(source=source, writing_mode=mode)
            preview = json.load(post('/api/preview', payload))
            text = ''.join(ET.fromstring(preview['xhtml']).itertext())
            # サンプル改訂後も、存在しない旧終了マーカーを要求しない。
            plain_lines = [line.strip() for line in source.splitlines() if line.strip() and not any(c in line for c in ['［', '《', '〔', '※'])]
            if plain_lines:
                assert plain_lines[-1] in text, file.name
            assert all(0 <= d['byte_offset'] <= len(raw) for d in preview['diagnostics'])
            if file.name == '02_characters_emphasis.txt':
                assert 'Étude' in text and 'À' in text and 'Ô' in text
                assert '〔E\'tude〕' not in text
                assert '※［＃「土へん＋竒」、135-8］' in text
                assert 'Étude' in export_text(payload)
            print(f'{file.name} {mode}: 診断{len(preview["diagnostics"])}件（全注記対応を意味しない）')
        assert hashlib.sha256(file.read_bytes()).digest() == hashlib.sha256(raw).digest()
