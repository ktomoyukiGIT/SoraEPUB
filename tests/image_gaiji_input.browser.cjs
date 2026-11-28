// 専用画面の画像外字入力。ファイル操作は模擬、注記の解釈/EPUBは実Rust API。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const root=process.cwd(),api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318),reads=[];
const image=Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==','base64');
const server=http.createServer((req,res)=>{const file=path.resolve(root,'target/desktop-ui','.'+(req.url==='/'?'/index.html':req.url));if(!file.startsWith(root+'/target/desktop-ui/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',file.endsWith('.js')?'text/javascript':file.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(file))}catch{res.writeHead(404).end()}});
(async()=>{await new Promise(r=>server.listen(0,'127.0.0.1',r));const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});try{
 const p=await browser.newPage({viewport:{width:1100,height:800}}),errors=[];p.setDefaultTimeout(10000);p.on('pageerror',e=>errors.push(e.message));
 await p.exposeFunction('nativeInvoke',async(cmd,args)=>{
  if(cmd==='preview'){const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});assert.ok(r.ok);return r.json()}
  if(cmd==='book_css')return (await fetch(api+'/book.css')).text();
  if(cmd==='list_project_images')return {files:['art.gif','broken.gif','slow.gif'].map(path=>({path})),skipped:0};
  if(cmd==='current_image_folder')return '/試験画像';if(cmd==='image_warnings')return [];
  if(cmd==='read_project_image'){reads.push(args.path);if(args.path==='slow.gif')await new Promise(r=>setTimeout(r,250));if(args.path==='broken.gif')return [...Buffer.from('broken')];return [...image]}
  return true;
 });
 await p.addInitScript(()=>window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
 await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');await p.locator('#pv-auto').uncheck();
 const load=(text,from=0,to=from)=>p.evaluate(async({text,from,to})=>{const {workspace:w}=await import('/app.js');w.load(text);w.editor.dispatch({selection:{anchor:from,head:to}})},{text,from,to});
 const text=()=>p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source});
 const open=()=>p.locator('[data-annotation=image-gaiji]').click(),apply=()=>p.locator('#image-gaiji-dialog button[type=submit]').click();
 const shown=()=>p.waitForFunction(()=>!document.getElementById('cover-preview').hidden);
 await load('前😀後',3);await open();await p.locator('#cover-images option[value="art.gif"]').waitFor({state:'attached'});assert.equal(reads.length,0);
 await p.locator('#cover-images').selectOption('art.gif');await shown();await p.locator('[name=gaiji-alt]').fill('記号');await p.locator('[name=gaiji-reading]').fill('しるし');
 const markup='｜※［＃画像外字（art.gif）：記号］《しるし》';assert.equal(await p.locator('#image-gaiji-markup').innerText(),markup);
 await p.screenshot({path:root+'/target/image-gaiji-input.png'});await p.getByRole('button',{name:'戻る',exact:true}).click();assert.equal(await text(),'前😀後');
 await open();await p.locator('#cover-images option[value="art.gif"]').waitFor({state:'attached'});await p.locator('#cover-images').selectOption('art.gif');await shown();await p.locator('[name=gaiji-alt]').fill('記号');await p.locator('[name=gaiji-reading]').fill('しるし');await apply();assert.equal(await text(),'前😀'+markup+'後');
 await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'})));assert.equal(await text(),'前😀後');await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'})));assert.equal(await text(),'前😀'+markup+'後');
 const old='［＃記号（art.gif、横20×縦40）入る］《しるし》',original='前'+old+'後'+old;
 await load(original,1,1+old.length);await open();await shown();assert.equal(await p.locator('[name=gaiji-alt]').inputValue(),'記号');assert.equal(await p.locator('[name=gaiji-reading]').inputValue(),'しるし');await apply();assert.equal(await text(),'前'+markup+'後'+old);
 await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'})));assert.equal(await text(),original);
 await load(old,0,old.indexOf('《'));await open();assert.equal(await p.locator('#image-gaiji-dialog').count(),0);assert.equal(await text(),old);
 await load('本文');await open();await p.locator('#cover-images option[value="broken.gif"]').waitFor({state:'attached'});await p.locator('#cover-images').selectOption('broken.gif');await p.waitForFunction(()=>document.getElementById('cover-info').textContent.includes('読み込めません'));await p.locator('[name=gaiji-alt]').fill('記号');await apply();assert.equal(await text(),'本文');assert.ok(await p.locator('#image-gaiji-dialog').isVisible());
 await p.locator('#cover-images').selectOption('slow.gif');assert.ok(await p.locator('#image-gaiji-dialog button[type=submit]').isDisabled());await p.locator('#cover-images').selectOption('art.gif');await shown();await p.waitForTimeout(300);assert.match(await p.locator('#cover-info').innerText(),/^art.gif/);
 await p.locator('[name=gaiji-alt]').fill('説明］');await apply();assert.equal(await text(),'本文');await p.locator('[name=gaiji-alt]').fill('記号');
 await p.setViewportSize({width:600,height:700});await p.emulateMedia({colorScheme:'dark'});await p.locator('[name=gaiji-alt]').scrollIntoViewIfNeeded();const bounds=await p.locator('#image-gaiji-dialog button[type=submit]').boundingBox();assert.ok(bounds.y>=0&&bounds.y+bounds.height<=700);await p.screenshot({path:root+'/target/image-gaiji-input-dark.png'});
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.load('切替後')});await apply();assert.equal(await text(),'切替後');
 console.log('入力・置換・取消・Undo・原稿切替まで確認');
 // 読込済みの壊れた初期画像も、変更がないという理由で挿入を許可しない。
 await p.setViewportSize({width:1100,height:800});
 const broken='※［＃画像外字（broken.gif）：記号］';await load(broken,0,broken.length);await open();await p.waitForFunction(()=>document.getElementById('cover-info').textContent.includes('読み込めません'));await apply();assert.ok(await p.locator('#image-gaiji-dialog').isVisible());await p.keyboard.press('Escape');
 console.log('初期画像破損の拒否を確認');
 for(const writing_mode of ['vertical_rl','horizontal_tb']){
  const input={source:'前'+markup+'後',title:'画像外字入力試験',identifier:'urn:test:gaiji-input',writing_mode,assets:[{path:'art.gif',media_type:'image/gif',data:[...image]}]};
  const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(input)});const result=await r.json();assert.deepEqual(result.diagnostics,[]);assert.match(result.xhtml,/class="gaiji"/);assert.match(result.xhtml,/<rt[^>]*>しるし<\/rt>/);assert.doesNotMatch(result.xhtml,/<figure/);
  const output=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(input)});assert.ok(output.ok);fs.writeFileSync(root+`/target/image-gaiji-input-${writing_mode}.epub`,Buffer.from(await output.arrayBuffer()));
 }
 assert.deepEqual(errors,[]);console.log('画像外字入力：取消・画像選択/破損/競合・読み・1箇所置換・Undo/Redo・部分選択拒否・原稿切替保護・縦横Rust解釈/EPUBを確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
