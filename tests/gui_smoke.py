"""GUI起動後に実行: python3 tests/gui_smoke.py（標準ライブラリのみ）"""
import sys
import json
import io
import urllib.request
import urllib.error
import zipfile
import xml.etree.ElementTree as ET

BASE = sys.argv[1].rstrip('/') if len(sys.argv) > 1 else 'http://127.0.0.1:4317'

def post(path, value):
    request = urllib.request.Request(BASE + path, data=json.dumps(value).encode(), headers={'Content-Type': 'application/json', 'Origin': BASE})
    return urllib.request.urlopen(request)

for path in ['/', '/app.js', '/style.css', '/book.css','/history.mjs','/search.mjs','/preview.mjs']:
    assert urllib.request.urlopen(BASE + path).status == 200
payload = dict(title='GUI試験', creator='著者', identifier='urn:test:gui', writing_mode='vertical_rl', source='第一節［＃大見出し］\n猫《ねこ》\n［＃挿絵（cat.png）入る］', assets=[])
preview = json.load(post('/api/preview', payload))
assert '<h2>第一節</h2>' in preview['xhtml']
assert '<rt>ねこ</rt>' in preview['xhtml']
assert 'vertical-rl' in preview['xhtml']
try:
    post('/api/export', payload)
    raise AssertionError('画像不足が拒否されませんでした')
except urllib.error.HTTPError as e:
    assert e.code == 400
payload['assets'] = [dict(path='cat.png', media_type='image/png', data=[137,80,78,71], cover=False)]
with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as z:
    assert z.read('OEBPS/images/cat.png') == bytes([137,80,78,71])
    for name in z.namelist():
        if name.endswith(('.xml', '.opf', '.xhtml')):
            ET.fromstring(z.read(name))
payload['writing_mode'] = 'horizontal_tb'
assert 'horizontal-tb' in json.load(post('/api/preview', payload))['xhtml']
other_port = '4318' if BASE.endswith(':4317') else '4317'
for origin in ['https://example.com', 'http://127.0.0.1:' + other_port]:
    request = urllib.request.Request(BASE + '/api/export', data=b'{}', headers={'Content-Type':'application/json','Origin':origin})
    try:
        urllib.request.urlopen(request)
        raise AssertionError('異なるOriginが拒否されませんでした')
    except urllib.error.HTTPError as e:
        assert e.code == 400
print('GUI API検証成功: 静的配信・組方向・ルビ・見出し・画像不足・画像同梱・XML・同一Origin受理/外部と別ポートのOrigin拒否')

payload.update(title='', source='前\x0c後\n\n［＃ここから太字］\n猫《ねこ》\n［＃太字終わり］')
preview = json.load(post('/api/preview', payload))
ET.fromstring(preview['xhtml'])
assert '\x0c' not in preview['xhtml'] and '<h1>' not in preview['xhtml']
assert preview['block_lines'] == [0,0,0,1,3]
assert not preview['diagnostics']
print('制御文字・空行・複数行注記・原稿行対応のGUI検証成功')

payload.update(title='題\x00', source='｜猫《ね\x0bこ》\n本文\x00')
result = json.load(post('/api/preview', payload))
ET.fromstring(result['xhtml'])
assert len(result['diagnostics']) == 2
with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as z:
    for name in z.namelist():
        if name.endswith(('.xml', '.opf', '.xhtml')):
            ET.fromstring(z.read(name))
print('不正制御文字を含む書名・ルビ・本文のEPUB XML検証成功')

payload.update(title='', source='［＃図（cat.png）入る：作者／撮影：氏名］')
result = json.load(post('/api/preview', payload))
assert '<figcaption>作者<br />撮影：氏名</figcaption>' in result['xhtml']
assert result['block_lines'] == [0]
assert not result['diagnostics']
ET.fromstring(result['xhtml'])
print('キャプションと改行のGUI API検証成功')

payload.update(title='',source='［＃章：第一章／節１］\n漢字《《括弧》》\n［＃章扉（cat.png）：第二章］\n次章の本文')
result=json.load(post('/api/preview',payload))
assert len(result['book']['chapters'])==2
assert result['block_lines']==[0,1,2,3]
assert '次章の本文' in result['xhtml'] and '漢字《括弧》' in result['xhtml']
assert 'chapter-title-page' in result['xhtml']
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    nav=ET.fromstring(z.read('OEBPS/nav.xhtml'))
    ns={'x':'http://www.w3.org/1999/xhtml'}
    assert len(nav.findall('.//x:ol/x:li/x:ol',ns))==1
    for link in nav.findall('.//x:a',ns):
        href=link.attrib['href']; file,_,anchor=href.partition('#')
        chapter=ET.fromstring(z.read('OEBPS/'+file))
        assert not anchor or any(e.attrib.get('id')==anchor for e in chapter.iter())
print('章・節・章扉・二重山括弧・EPUB目次リンクのGUI API検証成功')

payload.update(title='',source='［＃地付き］署名\n［＃ここから地から２字上げ］\n配置本文\n［＃図（cat.png）入る］\n［＃ここで字上げ終わり］\n［＃ここから改行天付き、折り返して３字下げ］\n本文\n［＃ここで字下げ終わり］')
result=json.load(post('/api/preview',payload))
assert result['block_lines']==[0,2,3,6]
# 図版は独立ページへ移るため、配置のCSSは同じ範囲内の本文で検査する。
aligned = result['book']['chapters'][0]['blocks'][1]
assert aligned['type'] == 'end_aligned' and aligned['em'] == 2
assert aligned['blocks'][0]['text'] == '配置本文'
assert not result['diagnostics']
assert 'padding-inline-end:2em' in result['xhtml']
assert '--first-indent:-3em' in result['xhtml']
ET.fromstring(result['xhtml'])
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    ET.fromstring(z.read('OEBPS/text/chapter1.xhtml'))
    assert z.read('OEBPS/images/cat.png')
print('配置注記・画像・原稿行対応・EPUB出力のGUI API検証成功')

payload.update(title='',source='［＃ここから地付き揃え］\n長い文章の行。\n短い行。\n［＃ここで地付き揃え終わり］')
result=json.load(post('/api/preview',payload))
assert not result['diagnostics']
assert result['block_lines']==[1,2]
assert result['book']['chapters'][0]['blocks'][0]['type']=='ground_aligned'
assert 'ground-aligned-content' in result['xhtml']
ET.fromstring(result['xhtml'])
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    ET.fromstring(z.read('OEBPS/text/chapter1.xhtml'))
    assert b'.ground-aligned-content' in z.read('OEBPS/styles/book.css')
print('地付き揃えのプレビュー・原稿行対応・EPUB出力のGUI API検証成功')

payload.update(title='',source='［＃ここから地付き揃え］\n［＃ここから１２字詰め］\n［＃ここから罫囲み］\n猫《ねこ》の文章\n［＃図（cat.png）入る］\n［＃ここで罫囲み終わり］\n［＃ここで字詰め終わり］\n［＃ここで地付き揃え終わり］\n［＃ここから横組み］\nA+B=123\n［＃ここで横組み終わり］')
result=json.load(post('/api/preview',payload))
assert not result['diagnostics']
assert result['block_lines']==[3,4,9]
for marker in ['ground-aligned-content','inline-size:12em','boxed-block','horizontal-block']:
    assert marker in result['xhtml']
ET.fromstring(result['xhtml'])
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    ET.fromstring(z.read('OEBPS/text/chapter1.xhtml'))
    assert z.read('OEBPS/images/cat.png')
print('字詰め・罫囲み・横組みと地付き揃えの併用・EPUB出力のGUI API検証成功')

payload.update(source='［＃罫囲み］囲み［＃罫囲み終わり］後\n［＃横組み］A+B［＃横組み終わり］終')
result=json.load(post('/api/preview',payload))
assert not result['diagnostics']
assert '<span class="frame">囲み</span>後' in result['xhtml']
assert '<span class="inline-horizontal">A+B</span>終' in result['xhtml']
print('行頭からの行内罫囲み・横組みのGUI API検証成功')

payload.update(source='青空《あおぞら》［＃「青空」の左に「sky」のルビ］\n猫［＃「猫」に「ママ」の注記］\nかな《カナ》とletter《レター》')
result=json.load(post('/api/preview',payload))
assert not result['diagnostics']
assert 'ruby-under' in result['xhtml']
assert '<rt>sky</rt>' in result['xhtml'] and '<rt>ママ</rt>' in result['xhtml']
assert 'かな<rt>カナ</rt>' in result['xhtml']
ET.fromstring(result['xhtml'])
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    ET.fromstring(z.read('OEBPS/text/chapter1.xhtml'))
    assert '<rt>sky</rt>' in z.read('OEBPS/text/chapter1.xhtml').decode()
print('左右ルビ・ママ注記・かな英字ルビのGUI API・EPUB XML検証成功')

payload.update(source='前［＃割り注］東側［＃改行］西側［＃割り注終わり］後\n（１）［＃「（１）」は行右小書き］\n［＃行左小書き］（２）［＃行左小書き終わり］')
result=json.load(post('/api/preview',payload))
assert not result['diagnostics']
assert result['block_lines']==[0,1,2]
for marker in ['warichu-line','superscript','subscript']:
    assert marker in result['xhtml']
assert '東側</span><span class="warichu-line">西側' in result['xhtml']
ET.fromstring(result['xhtml'])
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    ET.fromstring(z.read('OEBPS/text/chapter1.xhtml'))
    assert b'.warichu{' in z.read('OEBPS/styles/book.css')
print('割り注・内部改行・行右小書き・行左小書きのGUI API・EPUB XML検証成功')

payload.update(source='猫《ねこ》［＃「猫」の左に白丸傍点］\n線［＃「線」に二重傍線］\n［＃波線］対象［＃波線終わり］')
result=json.load(post('/api/preview',payload))
assert not result['diagnostics']
for marker in ['emphasis-open-circle','emphasis-left','underline-double','underline-wavy']:
    assert marker in result['xhtml']
ET.fromstring(result['xhtml'])
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    ET.fromstring(z.read('OEBPS/text/chapter1.xhtml'))
    assert b'.emphasis-open-circle' in z.read('OEBPS/styles/book.css')
print('傍点・傍線の種類と左側指定のGUI API・EPUB XML検証成功')

payload.update(source='［＃ここから２字下げ、折り返して３字下げ、地から２字上げ］\n本文\n［＃ここで字下げ終わり］')
result=json.load(post('/api/preview',payload))
assert not result['diagnostics']
assert result['block_lines']==[1]
block=result['book']['chapters'][0]['blocks'][0]
assert (block['type'],block['first_em'],block['rest_em'],block['end_em'])==('paragraph_layout',2,3,2)
assert '--first-indent:-1em' in result['xhtml']
with zipfile.ZipFile(io.BytesIO(post('/api/export',payload).read())) as z:
    ET.fromstring(z.read('OEBPS/text/chapter1.xhtml'))
print('連結配置注記のモデル・原稿行対応・EPUB XML検証成功')

payload.update(title='', source='［＃ページの左右中央］\n［＃３字下げ］扉［＃中見出し］\n［＃改ページ］\n通常本文。', assets=[])
result = json.load(post('/api/preview', payload))
assert not result['diagnostics']
assert result['block_lines'] == [1, 2, 3]
assert 'class="page-centered"' in result['xhtml']
assert result['book']['chapters'][0]['blocks'][0]['type'] == 'page_centered'
with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as z:
    for name in z.namelist():
        if name.endswith(('.xml', '.opf', '.xhtml')):
            ET.fromstring(z.read(name))
print('ページの左右中央・見出し字下げ・原稿行対応・EPUB XMLのGUI API検証成功')

from pathlib import Path
payload.update(title='', source=(Path(__file__).resolve().parent / 'fixtures/continuous_indent.txt').read_text(), assets=[])
result = json.load(post('/api/preview', payload))
assert not result['diagnostics']
blocks = result['book']['chapters'][0]['blocks']
assert [b.get('type', 'paragraph') for b in blocks] == ['indent', 'indent', 'hanging_indent', 'paragraph']
assert blocks[0]['em'] == 2 and blocks[1]['em'] == 4
assert result['block_lines'] == [1, 3, 5, 7]
with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as z:
    for name in z.namelist():
        if name.endswith(('.xml', '.opf', '.xhtml')):
            ET.fromstring(z.read(name))
print('終了省略の連続字下げ・折り返し切替・原稿行対応・EPUB XMLのGUI API検証成功')

import re
manifest = (Path(__file__).resolve().parents[1] / 'crates/soraepub-core/Cargo.toml').read_text()
version = json.load(urllib.request.urlopen(BASE + '/api/version'))['version']
assert version == re.search(r'^version\s*=\s*"([^"]+)"', manifest, re.M).group(1)
assert version in urllib.request.urlopen(BASE + '/').read().decode()
payload.update(title='', source=(Path(__file__).resolve().parent / 'fixtures/inline_headings.txt').read_text(), assets=[])
result = json.load(post('/api/preview', payload))
assert not result['diagnostics']
assert result['block_lines'] == [0, 1, 2, 3]
assert result['xhtml'].count('role="heading"') == 4
with zipfile.ZipFile(io.BytesIO(post('/api/export', payload).read())) as z:
    for name in z.namelist():
        if name.endswith(('.xml', '.opf', '.xhtml')):
            ET.fromstring(z.read(name))
print(f'版番号同期・同行/窓見出し・原稿行対応・EPUB XMLのGUI API検証成功: {version}')
