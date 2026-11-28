import test from 'node:test';import assert from 'node:assert/strict';
import {tableGrid,tableSelection,tableMarkup,tableEdit} from '../desktop/app/src/table-model.mjs';
test('タブ区切りと空セル・末尾の改行を保ち、列数を確認する',()=>{
 assert.deepEqual(tableGrid('項目\t内容\r\n甲\t\r\n\t\r\n',true),[['項目','内容'],['甲',''],['','']]);
 assert.deepEqual(tableGrid('甲\t乙\n'),[['甲','乙']]);
 for(const value of ['甲\t乙\n丙','\t','甲\u000c\t乙','甲\n乙\t丙'])assert.throws(()=>tableGrid(value));
 assert.throws(()=>tableGrid('見出し\t見出し',true));assert.throws(()=>tableGrid('見出し\t見出し\n\t',true));
 assert.match(tableMarkup('甲\t乙'),/^［＃ここから表］\n甲\t乙\n［＃ここで表終わり］$/);
});
test('選択した行だけを表にし、CRLFと隣の本文を保持する',()=>{
 const source='前\r\n甲\t乙\r\n丙\t丁\r\n後';const from=source.indexOf('甲'),to=source.indexOf('後');const selected=tableSelection(source,from+1,to);assert.equal(selected.data,'甲\t乙\n丙\t丁');
 const edit=tableEdit(source,from+1,to,selected.data,true);const text=source.slice(0,edit.from)+edit.insert+source.slice(edit.to);assert.equal(text,'前\r\n［＃ここから表、先頭行は見出し］\r\n甲\t乙\r\n丙\t丁\r\n［＃ここで表終わり］\r\n後');
});
test('未選択では現在行を置き換えず、その前に表を挿入する',()=>{
 const source='前\n本文\n後',s=tableSelection(source,3,3);assert.equal(s.inserting,true);assert.equal(s.from,2);assert.equal(s.to,2);
 const edit=tableEdit(source,3,3,'項目\t内容\n甲\t乙',true);assert.equal(source.slice(0,edit.from)+edit.insert+source.slice(edit.to),'前\n［＃ここから表、先頭行は見出し］\n項目\t内容\n甲\t乙\n［＃ここで表終わり］\n本文\n後');
});
