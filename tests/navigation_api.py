"""GUI/EPUB共通の中見出し目次と、縦棒なしルビの契約を確認する。"""
import io
import json
from pathlib import Path
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
root=Path(__file__).resolve().parents[1]
base=sys.argv[1] if len(sys.argv)>1 else 'http://127.0.0.1:4318'
source=(root/'tests/fixtures/navigation_ruby.txt').read_text().replace('\n','\r\n')
assert '｜' not in source
version=next(s.split('"')[1] for s in (root/'crates/soraepub-core/Cargo.toml').read_text().splitlines() if s.startswith('version = '))
ns={'x':'http://www.w3.org/1999/xhtml'}
def post(path,data):
 return urllib.request.urlopen(urllib.request.Request(base+path,data=json.dumps(data).encode(),headers={'Content-Type':'application/json'}))
def flatten(nodes):
 return [item for n in nodes for item in [n,*flatten(n['children'])]]
for mode in ['vertical_rl','horizontal_tb']:
 payload=dict(title='',creator='',identifier='urn:test:navigation',writing_mode=mode,source=source,assets=[])
 result=json.load(post('/api/preview',payload));assert result['version']==version;assert result['diagnostics']==[]
 flat=flatten(result['navigation']);titles=[n['title'] for n in flat]
 assert titles==['青空','第一章','第一節','同名','同名','山川','窓','かな','記録','第二章','letter']
 assert [result['block_lines'][n['index']] for n in flat]==[0,2,2,4,6,7,8,10,12,13,14]
 assert result['block_lines']==[0,1,2,4,6,7,8,9,10,11,12,13,14,15,16]
 assert 'toc-middle' not in json.dumps(result['book'])
 doc=ET.fromstring(result['xhtml']);assert len([n for n in doc.iter() if (n.get('id') or '').startswith('toc-middle-')])==8
 assert [r.text for r in doc.findall('.//x:rt',ns)]==['あおぞら','やま','かわ','やま','かわ','まど','カナ','レター']
 restored=json.loads(json.dumps(dict(format='soraepub-project',version=1,**payload)));restored.pop('format');restored.pop('version');assert json.load(post('/api/preview',restored))==result
 epub=post('/api/export',restored).read();(root/f'target/navigation-{mode}.epub').write_bytes(epub)
 with zipfile.ZipFile(io.BytesIO(epub)) as book:
  nav=ET.fromstring(book.read('OEBPS/nav.xhtml'));links=nav.findall('.//x:a',ns);assert [a.text for a in links]==titles
  assert len({a.get('href') for a in links if '#toc-middle-' in a.get('href')})==8
  for a in links:
   name,anchor=a.get('href').split('#');chapter=ET.fromstring(book.read('OEBPS/'+name));assert len([n for n in chapter.iter() if n.get('id')==anchor])==1
  for name in book.namelist():
   if name.endswith(('.xml','.opf','.xhtml')):ET.fromstring(book.read(name))
 bad=dict(payload,source=source+'𠀀［＃未知］');error=json.load(post('/api/preview',bad));assert len(error['diagnostics'])==1;assert error['diagnostics'][0]['byte_offset']==bad['source'].encode().find('［＃未知］'.encode())
print(f'目次/縦棒なしルビAPI成功: {version}・中/同行/窓・同名保持・原稿行・章/記載事項・全リンク解決・制作データ往復')
