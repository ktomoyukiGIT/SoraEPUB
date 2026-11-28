"""一時APIで奥付と本文/注/保存用入力の分離、EPUBの末尾と目次を確認する。"""
import io,json,sys,urllib.request,zipfile
from pathlib import Path
from xml.etree import ElementTree as ET
base='http://127.0.0.1:'+sys.argv[1];out=Path('target/colophon');out.mkdir(parents=True,exist_ok=True)
def post(route,p):
 return urllib.request.urlopen(urllib.request.Request(base+route,data=json.dumps(p).encode(),headers={'Content-Type':'application/json'})).read()
source='［＃章：第一章］\n本文［＃注参照：n1］。\n［＃章：第二章］\n元の奥付はそのまま。\n［＃ここから文末注：n1］\n巻末の注。\n［＃ここで文末注終わり］'
p=dict(title='海辺の手紙',creator='著者',publisher='空色出版',date='2026-11-19',identifier='urn:uuid:013b8974-9123-4914-95dd-692cf7332b48',source=source,writing_mode='vertical_rl',metadata=dict(people=[dict(name='著者',role='aut'),dict(name='訳者',role='trl')],rights='権利 <&>'))
off=json.loads(post('/api/preview',p));ns={'h':'http://www.w3.org/1999/xhtml','opf':'http://www.idpf.org/2007/opf'}
for mode,direction in [('vertical_rl','horizontal'),('vertical_rl','same_as_body'),('horizontal_tb','same_as_body')]:
 p['writing_mode']=mode;p['metadata']['colophon']=dict(enabled=True,heading='奥付',direction=direction,toc=True,edition='初版',additional='追記 <&>\n二行目')
 a=json.loads(post('/api/preview',p));root=ET.fromstring(a['xhtml']);col=root.find('.//h:section[@class="generated-colophon'+(' colophon-horizontal' if direction=='horizontal' else '')+'"]',ns);assert col is not None
 assert a['source_map']==off['source_map'] and a['block_lines']==off['block_lines'];assert a['book']['chapters']==off['book']['chapters'];assert a['navigation'][-1]['generated']=='colophon';assert p['source']==source
 text=''.join(col.itertext());assert '訳　訳者' in text and '追記 <&>\n二行目' in text and p['identifier'] not in text
 confirm=ET.fromstring(json.loads(post('/api/colophon',p)));other=confirm.find('.//h:section[@class="'+col.attrib['class']+'"]',ns);assert ET.tostring(col)==ET.tostring(other)
 data=post('/api/export',p);name=f'{mode}-{direction}';(out/(name+'.epub')).write_bytes(data)
 with zipfile.ZipFile(io.BytesIO(data)) as z:
  opf=ET.fromstring(z.read('OEBPS/package.opf'));assert opf.find('opf:spine',ns)[-1].attrib['idref']=='generated-colophon'
  assert z.namelist().count('OEBPS/text/colophon.xhtml')==1
  doc=ET.fromstring(z.read('OEBPS/text/colophon.xhtml'));assert ET.tostring(doc.find('.//h:section[@class="'+col.attrib['class']+'"]',ns))==ET.tostring(col)
  expected='horizontal-tb' if direction=='horizontal' or mode=='horizontal_tb' else 'vertical-rl';assert doc.find('h:body',ns).attrib['class']==expected
  assert 'text/colophon.xhtml' in z.read('OEBPS/nav.xhtml').decode();assert '巻末の注。' in z.read('OEBPS/text/chapter2.xhtml').decode()
p['metadata']['colophon']['enabled']=False
with zipfile.ZipFile(io.BytesIO(post('/api/export',p))) as z:assert 'OEBPS/text/colophon.xhtml' not in z.namelist()
assert not json.loads(post('/api/preview',p))['navigation'][-1].get('generated')
print('奥付の縦横/本文と同じ・確認欄/出力一致・原稿/位置不変・注の後の最終spine・目次・オフを確認')
