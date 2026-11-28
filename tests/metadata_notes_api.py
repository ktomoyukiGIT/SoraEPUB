"""専用の一時GUI APIで書誌・注・往復リンクと保存用原稿の不変を確認する。"""
import io,json,sys,urllib.request,zipfile
from pathlib import Path
from xml.etree import ElementTree as ET
base='http://127.0.0.1:'+sys.argv[1]
out=Path('target/metadata-notes');out.mkdir(parents=True,exist_ok=True)
def post(route,payload):
    return urllib.request.urlopen(urllib.request.Request(base+route,data=json.dumps(payload).encode(),headers={'Content-Type':'application/json'})).read()
source='［＃章：一章］\n本文［＃注参照：f1］、文末［＃注参照：e1］。\n［＃章：二章］\n再参照［＃注参照：f1］。\n［＃ここから脚注：f1］\n漢字《かんじ》と［＃太字］説明［＃太字終わり］。\n［＃ここで脚注終わり］\n［＃ここから文末注：e1］\n文末の説明。\n［＃ここで文末注終わり］'
metadata=dict(people=[dict(name='著者',role='aut',reading='ちょしゃ'),dict(name='訳者',role='trl',reading='やくしゃ'),dict(name='編集者',role='edt',contributor=True)],languages=['ja','en'],subjects=['小説','古典'],rights='権利<&>',source='底本',relations=['https://example.org/'],identifiers=['urn:isbn:9780000000000'],subtitle='副題',alternate_titles=['別題'],series='シリーズ',series_position='2.1',coverage='日本',work_type='Text')
for mode in ['vertical_rl','horizontal_tb']:
    payload=dict(title='注の検証',creator='著者',identifier='urn:uuid:013b8974-9123-4914-95dd-692cf7332b48',source=source,writing_mode=mode,metadata=metadata)
    p=json.loads(post('/api/preview',payload));assert not p['diagnostics'],p['diagnostics'];assert len(p['book']['notes'])==2;assert len(p['source_map'])==len(p['block_lines']);assert source==payload['source']
    epub=post('/api/export',payload);(out/(mode+'.epub')).write_bytes(epub)
    with zipfile.ZipFile(io.BytesIO(epub)) as z:
        docs={name:ET.fromstring(z.read(name)) for name in z.namelist() if name.endswith('.xhtml')}
        ids={name:{e.attrib['id'] for e in doc.iter() if 'id' in e.attrib} for name,doc in docs.items()}
        import posixpath
        for name,doc in docs.items():
            for el in doc.iter():
                href=el.attrib.get('href','')
                if '#' in href:
                    file,anchor=href.split('#',1);target=posixpath.normpath(posixpath.join(posixpath.dirname(name),file)) if file else name
                    assert anchor in ids[target],(name,href)
        opf=ET.fromstring(z.read('OEBPS/package.opf'));ns={'dc':'http://purl.org/dc/elements/1.1/','opf':'http://www.idpf.org/2007/opf'}
        assert len(opf.findall('.//dc:creator',ns))==2 and len(opf.findall('.//dc:contributor',ns))==1
        assert [e.text for e in opf.findall('.//dc:language',ns)]==['ja','en']
        assert opf.find('.//dc:rights',ns).text=='権利<&>'
    (out/(mode+'.json')).write_text(json.dumps(p,ensure_ascii=False))
print('書誌・脚注/文末注の縦横出力、全参照/戻り先、位置対応を確認')
