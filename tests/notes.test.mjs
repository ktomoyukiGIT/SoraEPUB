import {test} from 'node:test';
import assert from 'node:assert/strict';
import {noteEdit} from '../desktop/app/src/notes-model.mjs';
function apply(source,changes){for(const c of [...changes].reverse())source=source.slice(0,c.from)+c.insert+source.slice(c.from);return source}
test('注挿入は選択文字を残し、IDを衝突させず原稿末尾に定義を追加する',()=>{const source='選択文字と本文。\n［＃注参照：n001］';const e=noteEdit(source,4,'脚注','説明');assert.equal(e.id,'n002');const out=apply(source,e.changes);assert.ok(out.startsWith('選択文字［＃注参照：n002］と本文。'));assert.ok(out.endsWith('［＃ここから脚注：n002］\n説明\n［＃ここで脚注終わり］\n'))});
test('原稿末尾への挿入は同じ位置の変更を一本にし、本文と定義を分ける',()=>{const e=noteEdit('本文',2,'文末注','説明');assert.equal(e.changes.length,1);assert.equal(apply('本文',e.changes),'本文［＃注参照：n001］\n［＃ここから文末注：n001］\n説明\n［＃ここで文末注終わり］\n')});
test('注挿入は空本文と注の入れ子を受け付けない',()=>{assert.throws(()=>noteEdit('',0,'脚注',' '));assert.throws(()=>noteEdit('',0,'脚注','［＃注参照：x］'));assert.throws(()=>noteEdit('',0,'不明','注'))});

test('改行直後の末尾へ参照を足しても注定義は独立行にする',()=>{const e=noteEdit('本文\n',3,'脚注','説明');assert.equal(apply('本文\n',e.changes),'本文\n［＃注参照：n001］\n［＃ここから脚注：n001］\n説明\n［＃ここで脚注終わり］\n')});
