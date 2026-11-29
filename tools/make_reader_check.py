"""実表示確認用の縦横2冊を生成。毎回別のUUID/確認コード/ファイル名を使用し、既存の本を上書きしない。"""
from pathlib import Path
from desktop_paths import cargo_cache
from datetime import datetime,timezone
import json,uuid,hashlib,subprocess,os,tomllib
from PIL import Image,ImageDraw,ImageFont
root=Path(__file__).resolve().parents[1]
version=tomllib.loads((root/'crates/soraepub-core/Cargo.toml').read_text())['package']['version']
batch=uuid.uuid4().hex[:8];out=root/'reader-check'/f'{datetime.now():%Y%m%d}-{batch}';out.mkdir(parents=True,exist_ok=False)
assets=out/'images';assets.mkdir();records=out/'validation';records.mkdir()
font_candidates = [os.environ.get('SORAEPUB_READER_FONT', ''), '/System/Library/Fonts/Supplemental/Arial.ttf', str(Path(os.environ.get('WINDIR', 'C:/Windows'))/'Fonts/arial.ttf'), '/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf']
fontpath = next((p for p in font_candidates if p and Path(p).is_file()), None)
def reader_font(size):
    return ImageFont.truetype(fontpath, size) if fontpath else ImageFont.load_default()
def diagram(name,size,title,code):
 im=Image.new('RGB',size,'#fffdf4');d=ImageDraw.Draw(im);w,h=size;unit=min(w,h);font=reader_font(max(12,unit//10));small=reader_font(max(10,unit//18));pad=max(4,unit//30)
 d.rectangle((pad,pad,w-pad-1,h-pad-1),outline='#172d3b',width=max(2,unit//80))
 for (x,y,color,n) in [(pad*2,pad*2,'#c74646','1'),(w-pad*2-unit//5,pad*2,'#247b83','2'),(pad*2,h-pad*2-unit//5,'#bd8b25','3'),(w-pad*2-unit//5,h-pad*2-unit//5,'#4c5eaf','4')]:
  d.rectangle((x,y,x+unit//5,y+unit//5),fill=color);d.text((x+pad,y),n,font=font,fill='white')
 d.text((w/2,h/2-unit/10),title,font=font,fill='#172d3b',anchor='mm');d.text((w/2,h/2+unit/10),code,font=small,fill='#172d3b',anchor='mm');d.text((w/2,h/2+unit/4),f'{w} x {h}',font=small,fill='#172d3b',anchor='mm');im.save(assets/name)
# 外部の原稿/画像を使用しない、自作の幾何学図版。
diagram('door.png',(800,500),'CHAPTER D',batch)
diagram('wide.png',(1200,400),'WIDE 3 : 1',batch)
diagram('tall.png',(400,800),'TALL 1 : 2',batch)
im=Image.new('RGB',(120,120),'white');d=ImageDraw.Draw(im);d.rectangle((4,4,115,115),outline='black',width=5);d.text((60,60),'G',font=reader_font(88),fill='black',anchor='mm');im.save(assets/'gaiji.png')
source='''［＃章：A 読み始めと識別］
A1 確認コードと使い方［＃「A1 確認コードと使い方」は中見出し］
これはSoraEPUBの実表示を確認するための自作原稿です。確認コードは「{code}」、組方向は「{direction}」、生成版は「{version}」です。
読書アプリの目次から、A〜Fの各章と「奥付」へ移動してください。ページ数や改行位置の一致は合否にしません。
図版への移動：［＃参照（wide）：横長図へ］。表への移動：［＃参照（table）：表へ］。
図版と表から戻るリンクも用意しています。［＃参照先：start］
［＃参照先：intro］
【Aの参照先】ここが図版・表からの戻り先です。
［＃章：B 文字と見出し］
［＃ここから大見出し］
B1 大見出しの先頭
ファイル分割の副題
［＃ここで大見出し終わり］
【B1本文】この見出しは2行で1つの目次項目です。次の大見出しB3からは別の章ファイルになります。
B2 文字と装飾［＃「B2 文字と装飾」は中見出し］
青空《あおぞら》と山川《やまかわ》、｜東京駅《とうきょうえき》。本文と読みが対応し、重なりや欠落がないか見ます。
［＃左にルビ付き］青空《あおぞら》［＃左に「sky」のルビ付き終わり］。左右の読みが親文字と区別できるか見ます。
［＃太字］太字の文字［＃太字終わり］、［＃斜体］斜体の文字［＃斜体終わり］、［＃傍点］傍点の文字［＃傍点終わり］。
本文の途中に［＃縦中横］12［＃縦中横終わり］と［＃横組み］ABC 123［＃横組み終わり］を置きます。本文の進行を乱さないか見ます。
割り注（［＃割り注］一列目の説明［＃改行］二列目の説明［＃割り注終わり］）の続きです。周囲の本文と重ならないか見ます。
画像外字は※［＃画像外字（gaiji.png）：Gの確認記号］です。通常の図版と違って行内に1字相当で収まるか見ます。
【N1 脚注の参照元1】脚注を開きます［＃注参照：review-foot］。注からこの位置へ戻れるか見ます。
【N2 脚注の参照元2】同じ脚注をもう一度開きます［＃注参照：review-foot］。戻り先が複数ある場合の確認です。
【N3 文末注の参照元1】文末注へ移動します［＃注参照：review-end］。
［＃ここから大見出し］
B3 別ファイルの大見出し
［＃ここで大見出し終わり］
【B3本文】目次から来たとき、この見出しと本文が欠けずに始まるか見ます。
［＃ここから2字下げ］
2字下げの段落です。長めの文章を続けて、折り返しても段落の位置が乱れないか確認します。文字サイズを大きくしてもう一度確認してください。
［＃ここで字下げ終わり］
［＃ここから罫囲み］
罫囲みの中の説明です。本文が枠からはみ出したり、次の本文まで枠が続いたりしないか見ます。
［＃ここで罫囲み終わり］
［＃区切り線、実線、10字］
【改ページ前】この次は明示的な改ページです。
［＃改ページ］
【改ページ後】前の本文とは区切られ、ここから続きます。
［＃章：C リストと表］
C1 リスト［＃「C1 リスト」は中見出し］
［＃ここから箇条書き］
一つ目の項目です。
長い項目は折り返します。折り返した本文が印の下へ入り込まず、本文の開始位置をそろえて読めるか確認します。
［＃ここで箇条書き終わり］
［＃ここから番号付きリスト］
番号1の項目です。

番号2の項目です。上の空行で番号が飛ばないか見ます。
番号3の項目です。
［＃ここで番号付きリスト終わり］
C2 表は横組み［＃「C2 表は横組み」は中見出し］
［＃参照先：table］
［＃ここから表、先頭行は見出し］
項目	説明
組方向	表は縦書きの本でも横組みです。
空セル	
折り返し	長い説明はセルの幅で折り返します。文字サイズを大きくしても隣のセルや枠からはみ出さずに読めるか確認します。
ルビ	親《おや》と子《こ》
参照	［＃参照（intro）：Aへ戻る］
［＃ここで表終わり］
【表の後】表の下または次の本文位置に、この文が続きます。
［＃章扉（door.png）：D 図版とキャプション］
［＃改ページ］
D1 横長図［＃「D1 横長図」は中見出し］
［＃参照先：wide］
［＃図（wide.png）入る］
［＃ここからキャプション］
【図1】横長図。縦横比は3対1です。
四隅の1・2・3・4と外枠が見えるか確認します。
［＃ここでキャプション終わり］
［＃改ページ］
【横長図の後】図と説明を読み終わったら、この文へ進みます。［＃参照（intro）：Aへ戻る］。
D2 縦長図［＃「D2 縦長図」は中見出し］
［＃図（tall.png）入る］
［＃ここからキャプション］
【図2】縦長図。縦横比は1対2です。
四隅の数字と外枠を確認してください。図1と同じ大きさへ引き伸ばすものではありません。
［＃ここでキャプション終わり］
【縦長図の後】この文が欠けずに続くか確認します。
［＃章：E 別の章からのリンク］
E1 章をまたぐリンク［＃「E1 章をまたぐリンク」は中見出し］
［＃参照（wide）：D1の横長図へ］、［＃参照（table）：C2の表へ］、［＃参照（intro）：Aへ戻る］。
【N4 別章の脚注参照元3】Bで使った脚注を別章から開きます［＃注参照：review-foot］。
任意の外部リンク：［＃外部リンク（https://example.org/）：外部の確認先］。リンク先の内容自体は合否に含めません。
［＃章：F 終端と文末注］
F1 文末注への参照［＃「F1 文末注への参照」は中見出し］
【N5 文末注の参照元2】同じ文末注をもう一度参照します［＃注参照：review-end］。
F2 旧式改ページの確認［＃「F2 旧式改ページの確認」は中見出し］
［＃ここから表］
旧式改ページ	表の後でページを区切ります。
［＃ここで表終わり］\f【旧式改ページの後】表の後にこの文が欠けずに続きます。
【最後の本文】ここまで読めれば本文の終端です。次に文末注、その後に生成した奥付が続きます。
［＃ここから脚注：review-foot］
【脚注N1】これは複数箇所から参照される脚注です。ルビのある説明《せつめい》も読めるか見ます。
「本文へ戻る」は一つだけです。いまこの注を開いた本文の参照元へ戻ります。
［＃ここで脚注終わり］
［＃ここから文末注：review-end］
【文末注N3】これは巻末へまとめる注です。Fの本文より後、奥付より前に置かれます。
「本文へ戻る」は一つだけです。BのN3から来たときはN3へ、FのN5から来たときはN5へ戻ります。
［＃ここで文末注終わり］
'''
# 自動採番の実表示確認。入力した数字と生成番号を区別し、3桁境界まで含める。
number_source='F3 自動番号の向き［＃「F3 自動番号の向き」は中見出し］\n'
number_source+='縦書きではリスト・注の自動番号を正立させ、三桁までは一字分の縦中横、番号の全角ピリオドは数字の右下に置きます。横書きでは通常の横向きです。\n'
number_source+='比較用の入力数字12・100は原稿のままです。明示した縦中横は［＃縦中横］12［＃縦中横終わり］です。\n［＃ここから番号付きリスト］\n'
for n in range(1,101):
 number_source+='項目の本文。'+('ここは十番目。' if n==10 else 'ここは十二番目。' if n==12 else 'ここは百番目。' if n==100 else '')+'\n'
 if n==9:number_source+='\n'
number_source+='［＃ここで番号付きリスト終わり］\n'
for n in range(9):number_source+=f'【共通脚注・追加参照{"一二三四五六七八九"[n]}】［＃注参照：review-foot］。\n'
for n in range(3,13):number_source+=f'新しい注への参照［＃注参照：review-number-{n}］。\n'
for n in range(3,13):
 kind='脚注' if n%2 else '文末注'
 number_source+=f'［＃ここから{kind}：review-number-{n}］\n自動番号の向きを確認する注です。\n［＃ここで{kind}終わり］\n'
source=source.replace('【最後の本文】',number_source+'【最後の本文】')
# 通常行に参照先を独立配置する（案内文の末尾へ紛れ込ませない）。
source=source.replace('図版と表から戻るリンクも用意しています。［＃参照先：start］','図版と表から戻るリンクも用意しています。')
files=[]
env=dict(os.environ,CARGO_HOME=cargo_cache())
for mode,direction,slug in [('vertical_rl','縦書き','Vertical'),('horizontal_tb','横書き','Horizontal')]:
 uid=uuid.uuid4();token=uid.hex[:8];name=f'SoraEPUB-ReaderCheck-{slug}-{token}';title=f'SoraEPUB 実表示確認・{direction} {token}'
 text=source.format(code=token,direction=direction,version=version)
 # 各冊で表紙にも固有コードを入れる。
 cover=f'cover-{token}.png';diagram(cover,(600,800),'SoraEPUB',token)
 images=[dict(path=name,media_type='image/png',cover=name==cover,data=list((assets/name).read_bytes())) for name in [cover,'door.png','wide.png','tall.png','gaiji.png']]
 inp=dict(title=title,creator='SoraEPUB 確認用原稿',identifier=f'urn:uuid:{uid}',writing_mode=mode,source=text,assets=images,cover_path=cover,publisher='SoraEPUB 動作確認',date=datetime.now().strftime('%Y-%m-%d'),description='自作の本文・図版を用いた読書アプリ実表示確認用。',metadata=dict(split_at_large_headings=True,languages=['ja'],rights='本文・図版はこの確認用に作成。',colophon=dict(enabled=True,heading='奥付',direction='horizontal',toc=True,edition=f'確認用 {version} / {token}',additional=f'確認コード：{token}\n生成版：{version}\n確認バッチ：{batch}',fields=dict(identifiers=True))))
 (out/f'{name}.txt').write_text(text);(out/f'{name}.sora').write_text(json.dumps(dict(format='soraepub-project',version=5,**inp),ensure_ascii=False,indent=2)+'\n')
 input_path=records/f'{name}.input.json';input_path.write_text(json.dumps(inp,ensure_ascii=False))
 subprocess.run(['cargo','run','--offline','--locked','-p','soraepub-core','--example','reader_check','--',str(input_path),str(out/f'{name}.epub')],cwd=root,env=env,check=True)
 files.append(dict(direction=direction,mode=mode,file=f'{name}.epub',project=f'{name}.sora',source=f'{name}.txt',identifier=inp['identifier'],code=token,title=title,sha256=hashlib.sha256((out/f'{name}.epub').read_bytes()).hexdigest()))
 for suffix in ['preview.xhtml','navigation.json','structure.json']:(out/f'{name}.{suffix}').rename(records/f'{name}.{suffix}')
# 各冊は自分の表紙と共通図版だけを同梱する。
manifest=dict(version=version,batch=batch,created_at=datetime.now(timezone.utc).isoformat(),books=files,reader_verification='未実施・利用者による確認待ち')
(out/'manifest.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n');(root/'target/source-review/reader-check-path.txt').write_text(str(out))
print(out)
