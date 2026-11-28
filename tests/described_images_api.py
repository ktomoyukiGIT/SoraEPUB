"""説明付き画像・単独行キャプションのAPI/EPUB試験。続いてブラウザ試験を実行する。"""
import io
import json
from pathlib import Path
import struct
import sys
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
import zlib
base = sys.argv[1] if len(sys.argv) > 1 else 'http://127.0.0.1:4318'
root = Path(__file__).resolve().parents[1]
version = next(s.split('"')[1] for s in (root/'crates/soraepub-core/Cargo.toml').read_text().splitlines() if s.startswith('version = '))
assert json.load(urllib.request.urlopen(base+'/api/version'))['version'] == version

def png(w, h, color):
    def chunk(kind, data):
        return struct.pack('>I', len(data))+kind+data+struct.pack('>I', zlib.crc32(kind+data))
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))+chunk(b'IDAT', zlib.compress((b'\0'+bytes(color)*w)*h))+chunk(b'IEND', b'')
assets = [dict(path=name, media_type='image/png', data=list(png(w,h,color)), cover=False) for name,w,h,color in [('fig01.png',320,240,(200,80,80)),('fig02.png',400,260,(60,110,190)),('g.png',16,16,(30,30,30))]]
source = (root/'tests/fixtures/described_images.txt').read_text()
project = dict(format='soraepub-project',version=1,title='',creator='',identifier='urn:test:described-images',writing_mode='vertical_rl',source=source,assets=assets)
(root/'target/described-images-project.json').write_text(json.dumps(project))
ns = {'x':'http://www.w3.org/1999/xhtml'}
def post(path,payload):
    return urllib.request.urlopen(urllib.request.Request(base+path,data=json.dumps(payload).encode(),headers={'Content-Type':'application/json'}))
for mode in ['vertical_rl','horizontal_tb']:
    payload={k:v for k,v in project.items() if k not in ['format','version']}
    payload.update(writing_mode=mode,source=source.replace('\n','\r\n')+'［＃本文終わり］\r\n入力：人')
    result=json.load(post('/api/preview',payload));doc=ET.fromstring(result['xhtml'])
    assert len(doc.findall('.//x:figure',ns))==2
    assert len(doc.findall('.//x:p[@class="caption"]',ns))==2
    assert doc.findall('.//x:figure/x:img',ns)[0].get('alt')=='色分けした円と四角の図'
    assert doc.findall('.//x:figure/x:img',ns)[1].get('alt')=='「円と四角」のキャプション付きの図'
    assert result['block_lines']==list(range(11))
    assert result['diagnostics']==[]
    assert doc.find('.//x:div[@class="after-text"]',ns) is not None
    assert len(doc.findall('.//x:p[@class="caption"]//x:ruby',ns))==1
    assert len(doc.findall('.//x:p[@class="caption"]//x:img[@class="gaiji"]',ns))==1
    assert json.load(post('/api/preview',json.loads(json.dumps(payload))))==result
    for missing in ['fig01.png','g.png']:
        try:
            post('/api/export',dict(payload,assets=[a for a in assets if a['path']!=missing]));raise AssertionError('欠落画像を見逃した')
        except urllib.error.HTTPError as e:
            assert e.code==400 and missing in e.read().decode()
    epub=post('/api/export',payload).read()
    (root/f'target/described-images-{mode}.epub').write_bytes(epub)
    with zipfile.ZipFile(io.BytesIO(epub)) as archive:
        for a in assets:assert archive.read('OEBPS/images/'+a['path'])==bytes(a['data'])
        for name in archive.namelist():
            if name.endswith(('.xhtml','.opf','.xml')):ET.fromstring(archive.read(name))
        assert '［＃本文終わり］' not in archive.read('OEBPS/text/chapter1.xhtml').decode()
        assert '入力：人' in ''.join(archive.read(n).decode() for n in archive.namelist() if n.startswith('OEBPS/text/') and n.endswith('.xhtml'))
print(f'説明付き画像/キャプションAPI成功: {version}・縦横・代替説明・画像照合・欠落拒否・原稿/画像往復・元位置・EPUB XML')
