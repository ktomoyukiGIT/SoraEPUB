// 明示参照先/リンク入力・章移動・外部ブラウザ呼出・保存再開を実Rustで確認。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const root=process.cwd(),api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318);
const server=http.createServer((req,res)=>{const f=path.resolve(root,'target/desktop-ui','.'+(req.url==='/'?'/index.html':req.url));if(!f.startsWith(root+'/target/desktop-ui/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',f.endsWith('.js')?'text/javascript':f.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(f))}catch{res.writeHead(404).end()}});
(async()=>{await new Promise(r=>server.listen(0,'127.0.0.1',r));const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});try{
 const p=await browser.newPage({viewport:{width:1440,height:1000}}),errors=[],opened=[];let saved;p.setDefaultTimeout(10000);p.on('pageerror',e=>errors.push(e.message));
 await p.exposeFunction('nativeInvoke',async(cmd,args)=>{
  if(cmd==='preview'){const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});assert.ok(r.ok);return r.json()}
  if(cmd==='book_css')return(await fetch(api+'/book.css')).text();if(cmd==='image_warnings')return [];if(cmd==='current_image_folder')return null;
  if(cmd==='open_external'){opened.push(args.url);return true}if(cmd==='save_file'){saved=JSON.parse(new TextDecoder().decode(new Uint8Array(args.data)));return true}return true;
 });
 await p.addInitScript(()=>window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
 await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');await p.locator('#pv-auto').uncheck();await p.locator('#palette-list summary').filter({hasText:'リンク・参照'}).click();
 const text=()=>p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source});
 const project={format:'soraepub-project',version:4,title:'リンク試験',creator:'',identifier:'urn:test:links',writing_mode:'vertical_rl',source:'前後\n説明\n［＃章：二］\n末尾',assets:[]};
 await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'試験.sora',project});w.editor.dispatch({selection:{anchor:project.source.indexOf('末尾')}})},project);
 await p.locator('[data-annotation=referenceTarget]').click();await p.locator('[name=id]').fill('dest');await p.locator('#annotation-dialog button[type=submit]').click();
 const target=project.source.replace('末尾','［＃参照先：dest］\n末尾');assert.equal(await text(),target);
 await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'})));assert.equal(await text(),project.source);await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'})));assert.equal(await text(),target);
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');const from=w.input().source.indexOf('説明');w.editor.dispatch({selection:{anchor:from,head:from+2}})});
 await p.locator('[data-annotation=crossReference]').click();assert.equal(await p.locator('[name=label]').inputValue(),'説明');await p.locator('[name=id]').fill('dest');await p.locator('#annotation-dialog button[type=submit]').click();
 const internal=target.replace('説明','［＃参照（dest）：説明］');assert.equal(await text(),internal);
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.editor.dispatch({selection:{anchor:0,head:1}})});
 await p.locator('[data-annotation=externalLink]').click();await p.locator('[name=url]').fill('javascript:alert(1)');assert.ok(await p.locator('#annotation-dialog button[type=submit]').isDisabled());await p.locator('[name=url]').fill('https://example.org/?a=1&b=2#xref-dest');await p.locator('[name=label]').fill('外部資料');await p.locator('#annotation-dialog button[type=submit]').click();
 const expected=internal.replace('前','［＃外部リンク（https://example.org/?a=1&b=2#xref-dest）：外部資料］');assert.equal(await text(),expected);
 for(const mode of ['vertical_rl','horizontal_tb']){
  await p.locator('#mode').selectOption(mode);await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check();w.showPage(0)});await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.querySelector('a.external-link'));
  const frame=p.frameLocator('#preview');const trailing=await frame.locator('p').first().evaluate(e=>{const n=e.lastChild,r=e.ownerDocument.createRange();r.selectNodeContents(n);const b=r.getBoundingClientRect(),f=window.frameElement.getBoundingClientRect();return {x:f.x+b.x+b.width/2,y:f.y+b.y+b.height/2}});await p.mouse.click(trailing.x,trailing.y);const cursor=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.selection.main.head});const suffix=expected.indexOf('後');assert.ok(cursor>=suffix&&cursor<=suffix+1,`リンク後の原稿位置 ${cursor} / ${suffix}`);await frame.locator('a.external-link').click();assert.equal(opened.at(-1),'https://example.org/?a=1&b=2#xref-dest');assert.equal(await text(),expected);
  await frame.locator('a.cross-reference').click();await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.getElementById('xref-dest'));assert.match(await frame.locator('body').textContent(),/末尾/);assert.equal(await text(),expected);assert.equal(await p.locator('#problems-body tr').count(),0);
  const payload=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input()});fs.mkdirSync(root+'/target/link-validation',{recursive:true});fs.writeFileSync(root+'/target/link-validation/input.json',JSON.stringify(payload));const r=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});assert.ok(r.ok);fs.writeFileSync(root+`/target/link-validation/${mode}.epub`,Buffer.from(await r.arrayBuffer()));await p.screenshot({path:root+`/target/link-validation/${mode}.png`});
 }
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(saved.source,expected);saved.version=4;await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'再開.sora',project})},saved);assert.equal(await text(),expected);
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.load('［＃参照（missing）：無効］');await w.check()});assert.ok(await p.locator('#problems-body tr').count());assert.equal(await p.frameLocator('#preview').locator('a.cross-reference').count(),0);
 assert.deepEqual(errors,[]);console.log('リンク：参照先/内部/外部入力・Undo/Redo・縦横章移動・外部URL呼出・原稿維持・保存再開・不正指定を確認（外部URLは実際に開かない）');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
