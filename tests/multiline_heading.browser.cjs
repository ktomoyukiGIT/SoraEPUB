// 複数行見出しの目次/元位置/章分割/保存再開。ファイル選択は模擬、変換は実Rust。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const root=process.cwd(),api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318);
const server=http.createServer((req,res)=>{const f=path.resolve(root,'target/desktop-ui','.'+(req.url==='/'?'/index.html':req.url));if(!f.startsWith(root+'/target/desktop-ui/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',f.endsWith('.js')?'text/javascript':f.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(f))}catch{res.writeHead(404).end()}});
(async()=>{await new Promise(r=>server.listen(0,'127.0.0.1',r));const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});try{
 const p=await browser.newPage({viewport:{width:1440,height:1000}}),errors=[];let saved;p.setDefaultTimeout(10000);p.on('pageerror',e=>errors.push(e.message));
 await p.exposeFunction('nativeInvoke',async(cmd,args)=>{
  if(cmd==='book_css')return(await fetch(api+'/book.css')).text();if(cmd==='image_warnings')return [];if(cmd==='current_image_folder')return null;
  if(cmd==='preview'){const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});assert.ok(r.ok);return r.json()}
  if(cmd==='save_file'){saved=JSON.parse(new TextDecoder().decode(new Uint8Array(args.data)));return true}return true;
 });
 await p.addInitScript(()=>window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
 await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');await p.locator('#pv-auto').uncheck();
 const source='前書\n［＃ここから中見出し］\n見本《みほん》の詩集\n　副題\n［＃ここで中見出し終わり］\n別［＃中見出し］\n［＃ここから大見出し］\n第一章\n副題\n［＃ここで大見出し終わり］\n本文［＃注参照：n］\n［＃ここから大見出し］\n第二章\n副題\n［＃ここで大見出し終わり］\n後半\n［＃ここから文末注：n］\n注本文\n［＃ここで文末注終わり］';
 await p.evaluate(async source=>{const {workspace:w}=await import('/app.js');w.load(source);await w.check()},source);
 assert.deepEqual(await p.locator('#outline option').allTextContents(),['目次','見本の詩集 副題','別']);assert.equal(await p.locator('#problems-body tr').count(),0);
 const row=()=>p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number});
 await p.locator('#outline').selectOption({label:'見本の詩集 副題'});assert.equal(await row(),3);
 await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.__sourceClickReady);
 await p.frameLocator('#preview').locator('h3').filter({hasText:'副題'}).click();assert.equal(await row(),4,'続行も元の原稿行へ移動できる');
 await p.locator('#chapter-split').check();await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check()});
 assert.deepEqual(await p.locator('#outline option').allTextContents(),['目次','見本の詩集 副題','別','第一章 副題','第二章 副題']);
 assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.length}),3);
 await p.locator('#outline').selectOption({label:'第二章 副題'});assert.equal(await row(),13);
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(saved.source,source);assert.equal(saved.metadata.split_at_large_headings,true);
 saved.version=5;await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'試験.sora',project});await w.check()},saved);
 assert.equal(await p.locator('#outline option').count(),5);assert.equal(await p.locator('#chapter-split').isChecked(),true);
 const input=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input()});
 fs.mkdirSync(root+'/target/multiline-heading-validation',{recursive:true});
 for(const writing_mode of ['vertical_rl','horizontal_tb']){
  const r=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({...input,writing_mode,identifier:'urn:test:multiline-headings'})});assert.ok(r.ok);fs.writeFileSync(root+`/target/multiline-heading-validation/${writing_mode}.epub`,Buffer.from(await r.arrayBuffer()));
 }
 await p.locator('#chapter-split').uncheck();await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check();await w.save()});assert.equal(saved.source,source);assert.equal(Object.hasOwn(saved.metadata,'split_at_large_headings'),false);assert.equal(await p.locator('#outline option').count(),3);
 await p.screenshot({path:root+'/target/multiline-heading-validation/desktop.png'});assert.deepEqual(errors,[]);
 console.log('複数行見出し：目次結合・先頭/続行の原稿移動・大見出し1範囲1分割・保存再開・解除・原稿不変・縦横EPUBを確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
