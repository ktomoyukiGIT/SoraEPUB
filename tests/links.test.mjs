import test from 'node:test';
import assert from 'node:assert/strict';
import {annotationSpec,annotationEdit,validExternalUrl} from '../desktop/app/src/annotation-model.mjs';
test('参照先は独立行、リンクは選択文字を置換し原稿を二重にしない',()=>{
 const source='前\r\n説明\r\n後';
 assert.deepEqual(annotationEdit(source,3,5,annotationSpec('referenceTarget',{id:'fig-1'})),{from:3,to:3,insert:'［＃参照先：fig-1］\r\n'});
 const s=annotationSpec('crossReference',{id:'fig-1',label:'図の説明'});assert.deepEqual(annotationEdit(source,3,5,s),{from:3,to:5,insert:'［＃参照（fig-1）：図の説明］'});
 assert.throws(()=>annotationEdit('二\n行',0,3,s));
});
test('リンク入力はASCIIのHTTP(S)・ID・単純な表示文字に限定する',()=>{
 for(const url of ['https://example.org','http://localhost:4318/a?q=1&b=2#x','https://[::1]:8080/%E6%9C%AC',"https://example.org/a(b)'c"])assert.ok(validExternalUrl(url),url);
 for(const url of ['javascript:x','data:text/html,x','file:///tmp/a','mailto:a@example.org','https://','https:///path','https://a@b/','https://x\\y/','https://a b/','https://a/%xx','https://日本語/','https://-bad/','https://bad./','https://x:0/','https://x:65536/','https://x:/','https://example.org/a[b]','https://example.org/a#b#c','https://[broken]/','https://x/\n'])assert.equal(validExternalUrl(url),false,url);
 for(const id of ['','a b','../x','日本語','a'.repeat(65)])assert.throws(()=>annotationSpec('referenceTarget',{id}));
 for(const label of ['','読み《よみ》','［＃太字］','x\u0001'])assert.throws(()=>annotationSpec('crossReference',{id:'d',label}));
 assert.equal(annotationSpec('externalLink',{url:'https://example.org/?a=1&b=2',label:'資料 & 説明'}).before,'［＃外部リンク（https://example.org/?a=1&b=2）：資料 & 説明］');
});
