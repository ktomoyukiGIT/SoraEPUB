import {test} from 'node:test';
import assert from 'node:assert/strict';
import {decodeText,safeImagePath,imageReferences} from '../ui/helpers.mjs';
test('UTF-8とShift-JISを読み分け、手動指定と不正データを扱う',()=>{
 assert.equal(decodeText(new TextEncoder().encode('青空')).text,'青空');
 const sjis=new Uint8Array([0x93,0xfa,0x96,0x7b,0x8c,0xea]);
 assert.deepEqual(decodeText(sjis),{text:'日本語',encoding:'shift-jis'});
 assert.equal(decodeText(sjis,'shift-jis').text,'日本語');
 assert.throws(()=>decodeText(sjis,'utf-8'));
 assert.throws(()=>decodeText(new Uint8Array([0x81]),'shift-jis'));
});
test('フォルダ配下の安全な画像パスを保持する',()=>{
 assert.ok(safeImagePath('art/cat.png'));
 for(const p of ['../cat.png','/cat.png','art//a.png','猫.png','art/../a.png'])assert.equal(safeImagePath(p),false);
});

test('原稿の画像参照を字下げ内も含めて集め重複を除く',()=>{
 const image=path=>({type:'illustration',path});
 assert.deepEqual(imageReferences({chapters:[{blocks:[image('cat.png'),{type:'indent',blocks:[image('art/map.png'),image('cat.png')]}]}]}),['cat.png','art/map.png']);
});

test('原稿行の選択範囲はUTF-16位置とCRLF・空行を保持する',async()=>{
 const {lineRange}=await import('../ui/helpers.mjs');
 assert.deepEqual(lineRange('猫😀\r\n\r\n本文',0),{start:0,end:3});
 assert.deepEqual(lineRange('猫😀\r\n\r\n本文',1),{start:5,end:5});
 assert.deepEqual(lineRange('猫😀\r\n\r\n本文',2),{start:7,end:9});
 assert.deepEqual(lineRange('',20),{start:0,end:0});
});
test('原稿行に対応する表示要素を選び、構造注記行は次の表示へ移動する',async()=>{
 const {previewLineIndex}=await import('../ui/helpers.mjs');
 assert.equal(previewLineIndex([0,2,2,5],2),1);
 assert.equal(previewLineIndex([0,2,2,5],3),3);
 assert.equal(previewLineIndex([0,2,2,5],9),3);
 assert.equal(previewLineIndex([],0),-1);
});

test('章扉画像の参照と全章の目次を原稿行の順に収集する',async()=>{
 const {sectionReferences}=await import('../ui/helpers.mjs');
 const book={chapters:[{blocks:[{text:'前書き'},{type:'section_start',path:['章','節'],image:'door.jpg'}]},{blocks:[{type:'section_start',path:['次章'],image:null},{text:'本文'}]}]};
 assert.deepEqual(imageReferences(book),['door.jpg']);
 assert.deepEqual(sectionReferences(book),[{path:['章','節'],index:1},{path:['次章'],index:2}]);
});

test('地付きや折り返し字下げ内の目次行と画像参照も再帰的に収集する',async()=>{
 const {sectionReferences}=await import('../ui/helpers.mjs');
 const book={chapters:[{blocks:[{type:'end_aligned',blocks:[{type:'hanging_indent',blocks:[{text:'本文'},{type:'section_start',path:['章'],image:'door.png'}]}]}]}]};
 assert.deepEqual(sectionReferences(book),[{path:['章'],index:1}]);
 assert.deepEqual(imageReferences(book),['door.png']);
});

test('目次は共通の親を一度だけ表示し、暗黙の親・明示の親・深い節を原稿へ結ぶ',async()=>{
 const {sectionTree}=await import('../ui/helpers.mjs');
 const note=(...path)=>({type:'section_start',path});
 const tree=sectionTree({chapters:[{blocks:[{text:'前文'},note('原稿','第1節'),{type:'paragraph_layout',blocks:[{text:'本文1'},note('原稿','第2節'),note('原稿','第2節','項')]},note('原稿'),note('原稿','第1節')]},{blocks:[note('原稿','再登場')]}]});
 assert.equal(tree.length,2);
 assert.equal(tree[0].title,'原稿');assert.equal(tree[0].index,5);
 assert.deepEqual(tree[0].children.map(n=>[n.title,n.index]),[['第1節',1],['第2節',3]]);
 assert.equal(tree[0].children[1].children[0].title,'項');
 assert.equal(tree[1].index,7);
 const implicit=sectionTree({chapters:[{blocks:[note('原稿','第1節'),{text:'本文1'},note('原稿','第2節')]}]});
 assert.equal(implicit.length,1);assert.equal(implicit[0].index,0);
 assert.deepEqual(implicit[0].children.map(n=>n.title),['第1節','第2節']);
});

test('画像外字は段落・見出し・配置内から収集し挿絵と重複を除く',()=>{
 const ranges=[{kind:{gaiji_image:{path:'gaiji/mark.png',alt:'説明',source:'元注記'}}}];
 const book={chapters:[{blocks:[{text:'※',ranges},{type:'indent',blocks:[{type:'heading',content:{text:'※',ranges}}]},{type:'illustration',path:'gaiji/mark.png'}]}]};
 assert.deepEqual(imageReferences(book),['gaiji/mark.png']);
});

test('単独行キャプション内の画像外字も参照画像へ含める',()=>{
 const book={chapters:[{blocks:[{type:'caption',content:{text:'※',ranges:[{kind:{gaiji_image:{path:'g.png',alt:'字',source:'原注記'}}}]}}]}]};
 assert.deepEqual(imageReferences(book),['g.png']);
});

test('本文終了以後の画像と章も元の葉ブロック位置で収集する',async()=>{
 const {sectionReferences}=await import('../ui/helpers.mjs');
 const book={chapters:[{blocks:[{text:'本文'},{type:'after_text',blocks:[{type:'body_end'},{type:'section_start',path:['記録'],image:'a.png'},{text:'※',ranges:[{kind:{gaiji_image:{path:'g.png'}}}]}]}]}]};
 assert.deepEqual(imageReferences(book),['a.png','g.png']);
 assert.deepEqual(sectionReferences(book),[{path:['記録'],index:2}]);
});
