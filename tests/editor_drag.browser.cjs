// 実ChromeのマウスドラッグとCodeMirrorの編集履歴を検査する。通常アプリ・OSクリップボードは操作しない。
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),http=require('node:http');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const root=process.cwd(),out=path.join(root,'target/editor-drag-review');
(async()=>{
 fs.mkdirSync(out,{recursive:true});
 await require(path.join(root,'desktop/node_modules/esbuild')).build({stdin:{contents:`
 import {createEditor,resetDoc} from './desktop/app/src/editor.ts';
 import {protectFileDrops} from './desktop/app/src/editor-drag.ts';
 protectFileDrops(window);
 let changes=0;
 const view=createEditor(document.querySelector('#editor'),{onChange(){changes++},onCursor(){}},[]);
 window.editorTest={view,reset(text){resetDoc(view,text,20);changes=0;view.focus()},get changes(){return changes}};
 `,resolveDir:root},bundle:true,format:'esm',outfile:path.join(out,'harness.js')});
 const server=http.createServer((req,res)=>{
  if(req.url==='/harness.js'){res.setHeader('Content-Type','text/javascript');return res.end(fs.readFileSync(path.join(out,'harness.js')))}
  res.setHeader('Content-Type','text/html');res.end('<!doctype html><meta charset="utf-8"><style>body{margin:30px}#editor{width:760px;height:360px;border:1px solid #888}.cm-editor{height:100%}.cm-content{font-family:monospace;line-height:1.8}.cm-scroller{overflow:auto}</style><div id="find-panel-host"></div><div id="editor"></div><div id="outside">外側</div><script type="module" src="/harness.js"></script>');
 });
 await new Promise(r=>server.listen(0,'127.0.0.1',r));
 let browser;
 try{
  const launch={headless:true,args:['--disable-gpu']};if(process.env.CHROME_PATH)launch.executablePath=process.env.CHROME_PATH;else if(process.platform==='darwin')launch.executablePath='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';else launch.channel='chrome';
  browser=await chromium.launch(launch);const page=await browser.newPage({viewport:{width:1100,height:700}});const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);await page.waitForFunction(()=>window.editorTest);
  const mod=process.platform==='darwin'?'Meta':'Control',copyMod=process.platform==='darwin'?'Alt':'Control';
  await page.evaluate(()=>{window.dragTrace=[];for(const type of ['mousedown','dragstart','dragover','drop','dragend'])window.addEventListener(type,e=>window.dragTrace.push({type,types:e.dataTransfer?[...e.dataTransfer.types]:[],selected:getSelection()?.toString()}),true)});
  const text=()=>page.evaluate(()=>editorTest.view.state.doc.toString());
  async function reset(source){await page.evaluate(s=>editorTest.reset(s),source);await page.waitForTimeout(60)}
  async function drag(source,from,to,target,copy=false){
   await reset(source);
   await page.evaluate(({from,to})=>editorTest.view.dispatch({selection:{anchor:from,head:to}}),{from,to});await page.waitForTimeout(60);
   const coords=await page.evaluate(({from,target})=>{const v=editorTest.view,a=v.coordsAtPos(from+1),b=v.coordsAtPos(target);return {x:a.left+2,y:(a.top+a.bottom)/2,tx:b.left+1,ty:(b.top+b.bottom)/2}},{from,target});
   await page.mouse.move(coords.x,coords.y);await page.mouse.down();await page.waitForTimeout(250); // 選択文字を保持してからネイティブのドラッグを開始する。
if(copy)await page.keyboard.down(copyMod);
   await page.mouse.move(coords.x+6,coords.y,{steps:3});await page.mouse.move(coords.tx,coords.ty,{steps:15});await page.mouse.move(coords.tx,coords.ty);
   try{await page.waitForSelector('.cm-dropCursor',{state:'attached',timeout:3000})}catch(e){console.error(JSON.stringify(await page.evaluate(()=>({trace:window.dragTrace,text:editorTest.view.state.doc.toString(),selection:editorTest.view.state.selection.main})),null,2));throw e}await page.mouse.up();if(copy)await page.keyboard.up(copyMod);
   await page.waitForTimeout(60);
   const selected=source.slice(from,to),removed=source.slice(0,from)+source.slice(to),pos=target>to?target-(to-from):target;
   const expected=copy?source.slice(0,target)+selected+source.slice(target):removed.slice(0,pos)+selected+removed.slice(pos);
   assert.equal(await text(),expected,'ドラッグ結果');assert.equal(await page.evaluate(()=>editorTest.changes),1,'移動/コピーは1回の編集');
   assert.equal(await page.evaluate(()=>{const v=editorTest.view;return v.state.sliceDoc(v.state.selection.main.from,v.state.selection.main.to)}),selected,'挿入先の選択');
   await page.keyboard.press(mod+'+z');assert.equal(await text(),source,'Undoで一度に戻す');
   await page.keyboard.press(process.platform==='darwin'?'Meta+Shift+z':'Control+y');assert.equal(await text(),expected,'標準キーでRedo');
   if(process.platform==='win32'){await page.keyboard.press('Control+z');assert.equal(await text(),source);await page.keyboard.press('Control+Shift+z');assert.equal(await text(),expected,'Ctrl+Shift+ZでもRedo')}
  }
  const source='あいうえお\nかきくけこ\nさしすせそ';
  await drag(source,1,4,source.length);await drag(source,8,11,0);await drag(source,2,10,source.length);await drag(source,1,4,source.length,true);
  const unicode='青空\n星😀と月\n終わり';await drag(unicode,unicode.indexOf('星'),unicode.indexOf('星')+'星😀'.length,unicode.length);
  await reset(source);await page.keyboard.press(mod+'+a');assert.equal(await page.evaluate(()=>editorTest.view.state.selection.main.to),source.length);await page.keyboard.press('Backspace');assert.equal(await text(),'');await page.keyboard.press(mod+'+z');assert.equal(await text(),source);
  const clipboard=await page.evaluate(()=>{const v=editorTest.view;v.dispatch({selection:{anchor:1,head:4}});const data=new DataTransfer();v.contentDOM.dispatchEvent(new ClipboardEvent('copy',{clipboardData:data,bubbles:true,cancelable:true}));return data.getData('text/plain')});assert.equal(clipboard,source.slice(1,4));assert.equal(await text(),source);
  await page.evaluate(()=>{const v=editorTest.view,data=new DataTransfer();v.contentDOM.dispatchEvent(new ClipboardEvent('cut',{clipboardData:data,bubbles:true,cancelable:true}));window.cutText=data.getData('text/plain')});assert.equal(await text(),source.slice(0,1)+source.slice(4));await page.keyboard.press(mod+'+z');assert.equal(await text(),source);
  await page.evaluate(()=>{const v=editorTest.view;v.dispatch({selection:{anchor:v.state.doc.length}});const data=new DataTransfer();data.setData('text/plain',window.cutText);v.contentDOM.dispatchEvent(new ClipboardEvent('paste',{clipboardData:data,bubbles:true,cancelable:true}))});assert.equal(await text(),source+source.slice(1,4));await page.keyboard.press(mod+'+z');assert.equal(await text(),source);
  for(const target of ['.cm-content','#outside']){
   const prevented=await page.evaluate(target=>{const data=new DataTransfer();data.items.add(new File(['意図しない内容'],'sample.txt',{type:'text/plain'}));const event=new DragEvent('drop',{dataTransfer:data,bubbles:true,cancelable:true});document.querySelector(target).dispatchEvent(event);return event.defaultPrevented},target);assert.ok(prevented);assert.equal(await text(),source);
  }
  assert.deepEqual(errors,[]);fs.writeFileSync(path.join(out,'result.json'),JSON.stringify({ok:true,realMouseDrags:5,undoRedo:true,unicode:true,selectAllDelete:true,clipboardEvents:true,fileDropsBlocked:true},null,2)+'\n');console.log('文字のドラッグ移動/コピー5例、Undo/Redo、Unicode、全選択/削除、コピー/切取/貼付イベント、ファイル誤挿入防止が成功');
 }finally{await browser?.close();await new Promise(r=>server.close(r))}
})().catch(e=>{console.error(e);process.exitCode=1});
