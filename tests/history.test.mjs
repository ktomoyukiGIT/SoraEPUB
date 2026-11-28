import {test} from 'node:test';
import assert from 'node:assert/strict';
import {EditHistory} from '../ui/history.mjs';
const state=(text,start=text.length,end=start)=>({text,start,end,scrollTop:24});
test('注記挿入を選択範囲ごと戻し通常入力と共にやり直す',()=>{
 const h=new EditHistory();
 h.record(state('猫',0,1),state('｜猫《よみ》'));
 h.record(state('｜猫《よみ》'),state('｜猫《よみ》次'),'insertText',1000);
 assert.equal(h.undo().text,'｜猫《よみ》');
 assert.deepEqual(h.undo(),state('猫',0,1));
 assert.equal(h.redo().text,'｜猫《よみ》');
 assert.equal(h.redo().text,'｜猫《よみ》次');
});
test('連続入力はまとめ、カーソル移動・新しい編集・履歴上限を扱う',()=>{
 const h=new EditHistory(2);
 h.record(state(''),state('あ'),'insertText',100);
 h.record(state('あ'),state('あい'),'insertText',200);
 assert.equal(h.past.length,1);
 h.record(state('あい',0),state('うあい',1),'insertText',300);
 assert.equal(h.past.length,2);
 assert.equal(h.undo().text,'あい');
 h.record(state('あい'),state('あいえ'));
 assert.equal(h.redo(),null);
 h.record(state('あいえ'),state('あいえお'));
 assert.equal(h.past.length,2);
 h.clear();assert.equal(h.undo(),null);
});
test('IME入力の確定で履歴を区切れる',()=>{
 const h=new EditHistory();h.record(state(''),state('に'),'insertCompositionText',100);
 h.record(state('に'),state('日本'),'insertCompositionText',200);h.breakGroup();
 h.record(state('日本'),state('日本語'),'insertCompositionText',300);
 assert.equal(h.undo().text,'日本');assert.equal(h.undo().text,'');
});
