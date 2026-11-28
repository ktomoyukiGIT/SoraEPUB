import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createBrowserTransport,createInvokeTransport} from '../ui/transport.mjs';
test('ブラウザ接続は原稿契約・API経路・HTTPエラーを維持する',async()=>{
 const payload={source:'青空《あおぞら》',assets:[]};let call;
 const request=createBrowserTransport(async(...args)=>{call=args;return new Response('{"navigation":[]}');});
 assert.deepEqual(await (await request('/api/preview',payload)).json(),{navigation:[]});
 assert.equal(call[0],'/api/preview');assert.deepEqual(JSON.parse(call[1].body),payload);
 await assert.rejects(createBrowserTransport(async()=>new Response('画像不足',{status:400}))('/api/export',payload),/画像不足/);
 await assert.rejects(request('/api/other',payload),/未対応/);
});
test('invoke接続は共有処理のJSONとEPUBを画面の応答形式へ変換する',async()=>{
 const payload={source:'本文',assets:[{path:'a.png',data:[1]}]};const calls=[];
 const request=createInvokeTransport({stylesheetUrl:'book.css',invoke:async(command,args)=>{calls.push([command,args]);return command==='preview'?{version:'test',xhtml:'<link href="../styles/book.css"/>',navigation:[{title:'節',index:0,children:[]}]}:[80,75,3,4];}});
 const preview=await (await request('/api/preview',payload)).json();assert.equal(preview.xhtml,'<link href="book.css"/>');assert.equal(preview.navigation[0].title,'節');
 assert.deepEqual([...new Uint8Array(await (await request('/api/export',payload)).arrayBuffer())],[80,75,3,4]);
 assert.deepEqual(calls,[['preview',{input:payload}],['export',{input:payload}]]);
 assert.equal(payload.source,'本文');
});
test('invokeの失敗と不正応答を通常の画面エラーとして扱う',async()=>{
 assert.throws(()=>createInvokeTransport({invoke(){}}),/CSS/);
 await assert.rejects(createInvokeTransport({stylesheetUrl:'book.css',invoke:async()=>{throw '保存不可';}})('/api/export',{}),/保存不可/);
 await assert.rejects(createInvokeTransport({stylesheetUrl:'book.css',invoke:async()=>[256]})('/api/export',{}),/不正/);
 await assert.rejects(createInvokeTransport({stylesheetUrl:'book.css',invoke:async()=>({})})('/api/preview',{}),/不正/);
});
