import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createDesktopPlatform,createPlatform} from '../ui/platform.mjs';
const env=()=>({URL:{createObjectURL:()=> 'blob:book-style'},document:{body:{inert:false}},addEventListener(){}});
test('専用接続はCSSを保持し保存の成功/キャンセル/失敗を返す',async()=>{
 let result=true;const calls=[];const platform=await createDesktopPlatform({env:env(),windowApi:{},invoke:async(command,args)=>{calls.push([command,args]);if(command==='book_css')return 'p{}';if(result instanceof Error)throw result;return result;}});
 assert.equal(await platform.saveBlob(new Blob(['原稿']),'book.json'),true);assert.deepEqual(calls[1][1],{kind:'project',data:[...new TextEncoder().encode('原稿')]});
 result=false;assert.equal(await platform.saveBlob(new Blob(['x']),'book.epub'),false);assert.equal(calls[2][1].kind,'epub');
 result=new Error('容量不足');await assert.rejects(platform.saveBlob(new Blob(['x']),'book.json'),/容量不足/);
});
test('本文テキストは制作データと区別してUTF-8のまま保存する',async()=>{
 const calls=[];
 const platform=await createDesktopPlatform({env:env(),windowApi:{},invoke:async(command,args)=>{calls.push([command,args]);return command==='book_css'?'p{}':true;}});
 const source='｜空《そら》\n\n［＃改ページ］\n𠮷';
 assert.equal(await platform.saveBlob(new Blob([source],{type:'text/plain;charset=utf-8'}),'SoraEPUB.txt'),true);
 assert.deepEqual(calls.at(-1),['save_file',{kind:'text',data:[...new TextEncoder().encode(source)]}]);
});
test('画像フォルダは一覧のみ受け取り参照時に画像を読む',async()=>{
 const calls=[];const platform=await createDesktopPlatform({env:env(),windowApi:{},invoke:async(command,args)=>{calls.push([command,args]);return command==='book_css'?'p{}':command==='image_folder'?{files:[{path:'art/a.png',size:3}],skipped:1}:[1,2,3];}});
 const result=await platform.imageFolder();assert.equal(result.skipped,1);assert.equal(calls.some(c=>c[0]==='read_image'),false);
 assert.deepEqual([...new Uint8Array(await result.files[0].file.arrayBuffer())],[1,2,3]);assert.deepEqual(calls.at(-1),['read_image',{path:'art/a.png'}]);
});
test('未保存終了は確認を待ちキャンセル時は終了しない',async()=>{
 let handler,quit,allowed=false,dirty=true;const calls=[];const environment=env();environment.addEventListener=(name,callback)=>{assert.equal(name,'soraepub-quit-requested');quit=callback;};
 const platform=await createDesktopPlatform({env:environment,windowApi:{getCurrentWindow:()=>({onCloseRequested:async h=>{handler=h;}})},invoke:async command=>{calls.push(command);return command==='book_css'?'p{}':allowed;}});
 await platform.installCloseGuard(()=>dirty,error=>{throw error;});let prevented=false;await handler({preventDefault(){prevented=true;}});assert.equal(prevented,true);assert.ok(!calls.includes('exit_confirmed'));
 await quit();assert.ok(calls.includes('cancel_quit'));assert.equal(environment.document.body.inert,false);allowed=true;await quit();assert.equal(environment.document.body.inert,true);assert.equal(calls.at(-1),'exit_confirmed');
 calls.length=0;dirty=false;await handler({preventDefault(){}});assert.deepEqual(calls,['exit_confirmed']);
});
test('ブラウザは既存のダウンロードと置換確認を使用する',async()=>{
 let clicked=false,revoked=false;
 const platform=await createPlatform({fetch(){},URL:{createObjectURL:()=> 'blob:test',revokeObjectURL:()=>{revoked=true;}},document:{createElement:()=>({click(){clicked=true;}})},setTimeout:fn=>fn(),confirm:()=>false});
 assert.equal(platform.kind,'browser');assert.equal(await platform.saveBlob(new Blob(['x']),'book.json'),true);assert.ok(clicked&&revoked);assert.equal(await platform.confirmReplace('text'),false);
});
