"""本文終了区分・記載事項の画像/ページ/章/元位置をAPIとEPUBで検証する。"""
import io
import json
from pathlib import Path
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
root=Path(__file__).resolve().parents[1]
base=sys.argv[1] if len(sys.argv)>1 else 'http://127.0.0.1:4318'
source=(root/'tests/fixtures/body_end.txt').read_text().replace('\n','\r\n')
source+='重複前［＃本文終わり］\r\n［＃本文終わり］\r\n末尾'
image=b'GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b'
ns={'x':'http://www.w3.org/1999/xhtml'}
version=next(s.split('"')[1] for s in (root/'crates/soraepub-core/Cargo.toml').read_text().splitlines() if s.startswith('version = '))
def post(path,payload):
 return urllib.request.urlopen(urllib.request.Request(base+path,data=json.dumps(payload).encode(),headers={'Content-Type':'application/json'}))
for mode in ['vertical_rl','horizontal_tb']:
 payload=dict(title='',creator='担当',identifier='urn:test:body-end',writing_mode=mode,source=source,assets=[dict(path='art.gif',media_type='image/gif',data=list(image),cover=False)])
 result=json.load(post('/api/preview',payload));doc=ET.fromstring(result['xhtml'])
 assert result['version']==version
 assert len(doc.findall('.//x:div[@class="after-text"]',ns))==3
 assert len(doc.findall('.//x:div[@class="illustration-page"]',ns))==1
 assert len(doc.findall('.//x:p[@class="body-end"]',ns))==1
 assert len(result['diagnostics'])==2
 at=source.encode().find('重複前'.encode());assert [d['byte_offset'] for d in result['diagnostics']]==[source.encode().find('［＃本文終わり］'.encode(),at),source.encode().rfind('［＃本文終わり］'.encode())]
 assert result['block_lines']==list(range(13))
 assert result['book']['chapters'][0]['blocks'][1]['type']=='after_text'
 assert result['book']['chapters'][1]['blocks'][0]['type']=='after_text'
 restored=json.loads(json.dumps(dict(format='soraepub-project',version=1,**payload)));restored.pop('format');restored.pop('version')
 assert json.load(post('/api/preview',restored))==result
 epub=post('/api/export',restored).read();(root/f'target/body-end-{mode}.epub').write_bytes(epub)
 with zipfile.ZipFile(io.BytesIO(epub)) as archive:
  assert archive.read('OEBPS/images/art.gif')==image
  for name in archive.namelist():
   if name.endswith(('.xml','.opf','.xhtml')):ET.fromstring(archive.read(name))
  for name in ['chapter1','chapter2']:
   chapter=ET.fromstring(archive.read('OEBPS/text/'+name+'.xhtml'));assert chapter.find('.//x:div[@class="after-text"]',ns) is not None
  assert '記録' in archive.read('OEBPS/nav.xhtml').decode()
print(f'本文終了API成功: {version}・記載事項保持・章/画像/改ページ・重複診断・CRLF元位置・制作データ往復・EPUB XML')
