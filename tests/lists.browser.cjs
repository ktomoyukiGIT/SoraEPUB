// 明示リストの挿入/Undo・縦横の折り返し・番号/空行・元行・保存再開を実Rustで確認。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const root=process.cwd(),api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318);
const server=http.createServer((req,res)=>{const f=path.resolve(root,'target/desktop-ui','.'+(req.url==='/'?'/index.html':req.url));if(!f.startsWith(root+'/target/desktop-ui/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',f.endsWith('.js')?'text/javascript':f.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(f))}catch{res.writeHead(404).end()}});
(async()=>{await new Promise(r=>server.listen(0,'127.0.0.1',r));const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});try{
 const p=await browser.newPage({viewport:{width:1440,height:1000}}),errors=[],geometry=[];let saved;p.setDefaultTimeout(10000);p.on('pageerror',e=>errors.push(e.message));
 await p.exposeFunction('nativeInvoke',async(cmd,args)=>{
  if(cmd==='preview'){const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});assert.ok(r.ok);return r.json()}
  if(cmd==='book_css')return(await fetch(api+'/book.css')).text();if(cmd==='image_warnings')return [];if(cmd==='current_image_folder')return null;
  if(cmd==='save_file'){saved=JSON.parse(new TextDecoder().decode(new Uint8Array(args.data)));return true}return true;
 });
 await p.addInitScript(()=>window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
 await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');await p.locator('#pv-auto').uncheck();await p.locator('#palette-list summary').filter({hasText:'箇条書き・リスト'}).click();
 const body='親《おや》😀\n'+'長い項目が折り返しても本文の開始位置を揃えて読み進められます。'.repeat(5)+'\n\n［＃太字］末尾［＃太字終わり］※［＃画像外字（g.gif）：印］［＃注参照：n］';
 const raw='前\n'+body+'\n後\n［＃ここから文末注：n］\n注本文\n［＃ここで文末注終わり］';
 const gif=[...Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==','base64')];
 const project={format:'soraepub-project',version:4,title:'リスト試験',creator:'',identifier:'urn:test:lists',writing_mode:'vertical_rl',source:raw,assets:[{path:'g.gif',media_type:'image/gif',data:gif}]};
 const text=()=>p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source});
 fs.mkdirSync(root+'/target/list-validation',{recursive:true});
 for(const [label,name,tag] of [['箇条書き（番号なし）','箇条書き','ul'],['番号付きリスト','番号付きリスト','ol']]){
  await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'試験.sora',project});const from=project.source.indexOf('親');w.editor.dispatch({selection:{anchor:from,head:from+project.source.slice(from,project.source.indexOf('\n後')).length}})},project);
  await p.getByRole('button',{name:label,exact:false}).click();const expected=raw.replace(body,`［＃ここから${name}］\n${body}\n［＃ここで${name}終わり］`);assert.equal(await text(),expected);
  await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'})));assert.equal(await text(),raw);await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'})));assert.equal(await text(),expected);
  for(const mode of ['vertical_rl','horizontal_tb']){
   await p.locator('#mode').selectOption(mode);await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check()});await p.waitForFunction(()=>{const d=document.querySelector('#preview').contentDocument;return d?.querySelector('.sora-list')&&d.__sourceClickReady&&[...d.images].every(i=>i.complete&&i.naturalWidth)});
   assert.equal(await p.locator('#problems-body tr').count(),0);const frame=p.frameLocator('#preview');assert.equal(await frame.locator(tag+'.sora-list').count(),1);assert.equal(await frame.locator('.sora-list>li').count(),4);
   if(tag==='ol'){assert.deepEqual(await frame.locator('.sora-list>li').evaluateAll(es=>es.map(e=>e.value)),[1,2,2,3]);assert.deepEqual(await frame.locator('.list-marker').allTextContents(),['1．','2．','3．']);assert.equal(await frame.locator('ol.sora-list').getAttribute('role'),'list');}assert.equal(await frame.locator('.list-gap').count(),1);
   for(const size of [16,24,32]){
    const measured=await frame.locator('body').evaluate((body,size)=>{body.style.fontSize=size+'px';const list=body.querySelector('.sora-list'),p=list.children[1].querySelector('p'),range=document.createRange();range.selectNodeContents(p);const rects=[...range.getClientRects()].filter(r=>r.width&&r.height);return {size,writing:getComputedStyle(p).writingMode,css:body.ownerDocument.querySelector('style').textContent.slice(-900),indent:getComputedStyle(p).textIndent,marker:getComputedStyle(list.children[0]).listStyleType,rects:rects.map(r=>({x:r.x,y:r.y,width:r.width,height:r.height}))}},size);
    assert.equal(measured.indent,'0px',JSON.stringify(measured));assert.ok(measured.rects.length>=2,JSON.stringify(measured));assert.ok(measured.rects.every(r=>Math.abs((mode==='vertical_rl'?r.y:r.x)-(mode==='vertical_rl'?measured.rects[0].y:measured.rects[0].x))<1.1),JSON.stringify(measured));assert.equal(measured.marker,tag==='ol'?'none':'disc');geometry.push({tag,mode,...measured});
   }
   await frame.locator('.sora-list>li>p').nth(1).click();assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number}),4);
   const payload=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input()});fs.writeFileSync(root+'/target/list-validation/input.json',JSON.stringify(payload));const r=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});assert.ok(r.ok);fs.writeFileSync(root+`/target/list-validation/${tag}-${mode}.epub`,Buffer.from(await r.arrayBuffer()));await frame.locator('body').evaluate(body=>{body.style.fontSize='16px';body.ownerDocument.scrollingElement.scrollTo(0,0)});await p.screenshot({path:root+`/target/list-validation/${tag}-${mode}.png`});
  }
  await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(saved.source,expected);saved.version=4;await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'再開.sora',project});await w.check()},saved);assert.equal(await text(),expected);
 }
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.load('《《</style><script>window.__listProbe=1</script>》》');await w.check()});await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('window.__listProbe'));assert.equal(await p.frameLocator('#preview').locator('script').count(),0);
 fs.writeFileSync(root+'/target/list-validation/geometry.json',JSON.stringify(geometry,null,2));assert.deepEqual(errors,[]);console.log('リスト：両形式の範囲挿入/Undo/Redo・縦横3サイズの折り返し・空行/番号・ルビ/装飾/外字/注・元行移動・保存再開・EPUBを確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
