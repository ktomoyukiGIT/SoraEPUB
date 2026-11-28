import {test} from 'node:test';
import assert from 'node:assert/strict';
import {previewPayload,previewPageForLine} from '../ui/preview.mjs';

test('プレビュー送信は画像をシリアライズせず、原稿と書誌情報を保持する',()=>{
 const assets=[{path:'art.png',data:{toJSON(){throw Error('画像を送信してはいけない');}}}];
 const original={title:'書名',source:'本文。',writing_mode:'vertical_rl',assets};
 const payload=previewPayload(original);
 assert.deepEqual(JSON.parse(JSON.stringify(payload)),{title:'書名',source:'本文。',writing_mode:'vertical_rl'});
 assert.equal(original.assets,assets);
});
test('原稿行から指定ページを選び、構造注記行は次の表示要素へ移動する',()=>{
 const pages=[{lines:[0,1]},{lines:[3,4]},{lines:[8]}];
 assert.equal(previewPageForLine(pages,1),0);
 assert.equal(previewPageForLine(pages,2),1);
 assert.equal(previewPageForLine(pages,5),2);
 assert.equal(previewPageForLine(pages,99),2);
 assert.equal(previewPageForLine([],0),0);
});
