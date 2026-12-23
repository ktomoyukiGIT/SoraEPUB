import {test} from 'node:test';
import assert from 'node:assert/strict';
import {build} from '../desktop/node_modules/esbuild/lib/main.js';

const bundle = await build({entryPoints:['desktop/app/src/project-controller.ts'],bundle:true,platform:'node',format:'esm',write:false});
const {createProjectController} = await import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));
const source = '\n　｜青空《あおぞら》𠮷\n\n［＃未対応の注記］\n［＃挿絵（missing.png）入る］\n';
function setup(reply = true, title = '青空の本') {
 const state = {book:{title},dirty:true,editRevision:7,saving:false,opening:false};
 const calls = [], messages = [];
 const controller = createProjectController(state, {
  ready:async()=>{}, editor:{state:{doc:{toString:()=>source}}},
  invoke:async(command,args)=>{calls.push({command,args});if(reply instanceof Error)throw reply;return await reply;},
  status:message=>messages.push(message),
  check:()=>{throw Error('テキスト書き出しにEPUB検査は不要');},
  input:()=>{throw Error('本文以外の書誌・画像を含めない');}
 });
 return {state,calls,messages,controller};
}
test('本文全体をUTF-8で書き出し、ルビ・注記・空行・未保存状態を保つ',async()=>{
 const {state,calls,messages,controller} = setup();
 await controller.exportText();
 assert.deepEqual(calls,[{command:'save_file',args:{kind:'text',title:'青空の本',data:[...new TextEncoder().encode(source)]}}]);
 assert.equal(new TextDecoder().decode(new Uint8Array(calls[0].args.data)),source);
 assert.equal(state.dirty,true);assert.equal(state.editRevision,7);assert.equal(state.saving,false);
 assert.match(messages.at(-1),/保存しました（UTF-8）/);
});
test('書名は本文から推測せず、未設定や保存名に使えない文字もRustへ渡す',async()=>{
 for(const title of ['', '別の本', '../a:b?', 'CON']) {
  const {calls,controller} = setup(true,title);
  await controller.exportText();
  assert.equal(calls[0].args.title,title);
  assert.equal(new TextDecoder().decode(new Uint8Array(calls[0].args.data)),source);
 }
});
test('キャンセルと保存失敗でも編集状態と処理ロックを保つ',async()=>{
 for(const [reply,message] of [[false,/取り消しました/],[new Error('容量不足'),/書き出せませんでした.*容量不足/]]) {
  const {state,messages,controller} = setup(reply);
  await controller.exportText();
  assert.equal(state.dirty,true);assert.equal(state.saving,false);assert.match(messages.at(-1),message);
 }
});
test('保存中は重複書き出し・ファイル切替を抑止する',async()=>{
 let finish;
 const {state,calls,controller} = setup(new Promise(resolve=>{finish=resolve;}));
 const pending=controller.exportText();
 await new Promise(resolve=>setImmediate(resolve));
 assert.equal(state.saving,true);
 await controller.exportText();await controller.newBook();
 assert.equal(calls.length,1);
 finish(true);await pending;
 assert.equal(state.saving,false);
});
test('読込・復旧中は書き出さない',async()=>{
 for(const busy of [{opening:true},{recovery:{busy:true}}]) {
  const {state,calls,controller} = setup();Object.assign(state,busy);
  await controller.exportText();assert.equal(calls.length,0);
 }
});
