"""独立図版・画像外字・図説明・分割後の目次/注リンクを実Rust APIで検証。"""
import io,json,posixpath,struct,sys,zlib,zipfile
from pathlib import Path
import urllib.request
import xml.etree.ElementTree as ET
base=sys.argv[1] if len(sys.argv)>1 else 'http://127.0.0.1:4318'
out=Path('target/illustrations');out.mkdir(parents=True,exist_ok=True)
def png(w,h,color):
 def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
 return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,2,0,0,0))+chunk(b'IDAT',zlib.compress((b'\0'+bytes(color)*w)*h))+chunk(b'IEND',b'')
assets=[dict(path=name,media_type='image/png',data=list(png(w,h,c)),cover=False) for name,w,h,c in [('wide.png',1800,700,(70,130,190)),('tall.png',500,1600,(160,85,100)),('g.png',16,16,(20,20,20))]]
source='''前※［＃画像外字（g.png）：字］後［＃注参照：f］
［＃ここから4字下げ］
内側の本文
［＃改ページ］
［＃図（wide.png）入る：横長の図／図の説明］
説明［＃「説明」はキャプション］
［＃キャプション］山《やま》と ※［＃画像外字（g.png）：字］［＃キャプション終わり］
［＃図（tall.png）入る］
［＃ここで字下げ終わり］
［＃改ページ］
後節［＃中見出し］
後の本文［＃注参照：e］
［＃ここから脚注：f］
脚注の説明
［＃ここで脚注終わり］
［＃ここから文末注：e］
文末の説明
［＃ここで文末注終わり］'''
project=dict(format='soraepub-project',version=1,title='図版の確認',creator='',identifier='urn:test:illustrations',writing_mode='vertical_rl',source=source,assets=assets)
(out/'project.json').write_text(json.dumps(project,ensure_ascii=False))
def post(path,payload):return urllib.request.urlopen(urllib.request.Request(base+path,data=json.dumps(payload).encode(),headers={'Content-Type':'application/json'}))
for mode in ['vertical_rl','horizontal_tb']:
 payload=dict(project,writing_mode=mode);preview=json.load(post('/api/preview',payload));assert not preview['diagnostics'],preview['diagnostics'];(out/f'{mode}.preview.json').write_text(json.dumps(preview,ensure_ascii=False))
 epub=post('/api/export',payload).read();(out/f'{mode}.epub').write_bytes(epub)
 with zipfile.ZipFile(io.BytesIO(epub)) as z:
  docs={n:ET.fromstring(z.read(n)) for n in z.namelist() if n.endswith(('.xhtml','.opf','.xml'))}
  names=set(z.namelist());ids={n:{e.get('id') for e in d.iter() if e.get('id')} for n,d in docs.items()}
  for n,d in docs.items():
   for e in d.iter():
    for attr in ['href','src']:
     value=e.get(attr)
     if not value or ':' in value.split('#')[0]:continue
     path,_,fragment=value.partition('#');target=posixpath.normpath(posixpath.join(posixpath.dirname(n),path)) if path else n
     assert target in names,(n,value)
     if fragment:assert fragment in ids.get(target,set()),(n,value)
  ns={'x':'http://www.w3.org/1999/xhtml','o':'http://www.idpf.org/2007/opf'}
  image_docs=[(n,d) for n,d in docs.items() if d.find('.//x:div[@class="illustration-page"]',ns) is not None]
  assert len(image_docs)==2
  for n,d in image_docs:
   assert d.find('x:body',ns).get('class')=='horizontal-tb image-document'
   assert len(d.findall('.//x:figure',ns))==1
   assert d.find('.//x:div[@class="indent"]',ns) is None
  assert sum(len(d.findall('.//x:p[@class="caption"]',ns)) for n,d in image_docs)==2
  assert sum(len(d.findall('.//x:img[@class="gaiji"]',ns)) for n,d in image_docs)==1
  opf=docs['OEBPS/package.opf'];assert opf.find('o:spine',ns).get('page-progression-direction')==('rtl' if mode=='vertical_rl' else 'ltr')
  assert len(opf.findall('o:spine/o:itemref',ns))==4
  for a in assets:assert z.read('OEBPS/images/'+a['path'])==bytes(a['data'])
 print(mode,'4 spine / 2 independent images / all XML links / unchanged image bytes: OK')
