"""行中地付きと未実装改段の扱いをGUI API/EPUBで検証する。"""
import io
import json
from pathlib import Path
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
base = sys.argv[1] if len(sys.argv)>1 else 'http://127.0.0.1:4318'
root = Path(__file__).resolve().parents[1]
version = next(line.split('"')[1] for line in (root/'crates/soraepub-core/Cargo.toml').read_text().splitlines() if line.startswith('version = '))
assert json.load(urllib.request.urlopen(base+'/api/version'))['version']==version
source=(root/'tests/fixtures/inline_end.txt').read_text().replace('\n','\r\n')
source+='［＃改段］\r\n𠀀［＃地から65536字上げ］後'
ns={'x':'http://www.w3.org/1999/xhtml'}
def post(path,payload):
    return urllib.request.urlopen(urllib.request.Request(base+path,data=json.dumps(payload).encode(),headers={'Content-Type':'application/json'}))
for mode in ['vertical_rl','horizontal_tb']:
    payload=dict(title='',creator='',identifier='urn:test:inline-end',writing_mode=mode,source=source,assets=[])
    result=json.load(post('/api/preview',payload));node=ET.fromstring(result['xhtml'])
    assert len(node.findall('.//x:span[@class="inline-end"]',ns))==6
    assert len(node.findall('.//x:p[@class="has-inline-end"]',ns))==6
    assert result['book']['chapters'][0]['blocks'][0]['text']=='前の本文。署名'
    r=result['book']['chapters'][0]['blocks'][0]['ranges'][0]
    assert (r['start'],r['end'],r['kind'],r['value'])==(5,7,'inline_end_aligned','0')
    assert result['block_lines']==list(range(10))
    assert len(result['diagnostics'])==2
    assert [d['byte_offset'] for d in result['diagnostics']]==[source.encode().find('［＃改段］'.encode()),source.encode().find('［＃地から65536字上げ］'.encode())]
    assert not node.findall('.//x:div[@class="page-break"]',ns)
    restored=json.loads(json.dumps(dict(format='soraepub-project',version=1,**payload)));restored.pop('format');restored.pop('version')
    assert json.load(post('/api/preview',restored))==result
    with zipfile.ZipFile(io.BytesIO(post('/api/export',restored).read())) as book:
        for name in book.namelist():
            if name.endswith(('.xml','.opf','.xhtml')):ET.fromstring(book.read(name))
        chapter=ET.fromstring(book.read('OEBPS/text/chapter1.xhtml'))
        assert len(chapter.findall('.//x:span[@class="inline-end"]',ns))==6
        assert '［＃改段］' in ''.join(chapter.itertext())
print(f'行中地付きAPI成功: {version}・縦横・同一段落・字上げ・本文/原稿保持・元位置・JSON往復・改段維持・EPUB XML')
