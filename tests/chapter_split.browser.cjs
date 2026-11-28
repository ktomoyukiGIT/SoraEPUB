// 専用版の分割切替・目次移動・設定保存/再開・原稿不変を実Rust APIで確認。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const root=process.cwd(),api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318);
const server=http.createServer((req,res)=>{const f=path.resolve(root,'target/desktop-ui','.'+(req.url==='/'?'/index.html':req.url));if(!f.startsWith(root+'/target/desktop-ui/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',f.endsWith('.js')?'text/javascript':f.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(f))}catch{res.writeHead(404).end()}});
(async()=>{await new Promise(r=>server.listen(4324,'127.0.0.1',r));const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});try{
 const p=await browser.newPage({viewport:{width:1440,height:1000}}),errors=[];let saved;
 p.on('pageerror',e=>errors.push(e.message));
 await p.exposeFunction('nativeInvoke',async(cmd,args)=>{if(cmd==='book_css')return(await fetch(api+'/book.css')).text();if(cmd==='image_warnings')return [];if(cmd==='current_image_folder')return null;if(cmd==='preview'){const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});if(!r.ok)throw Error(await r.text());return r.json()}if(cmd==='save_file'){saved=JSON.parse(new TextDecoder().decode(new Uint8Array(args.data)));return true}return true});
 await p.addInitScript(()=>window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
 await p.goto('http://127.0.0.1:4324/');await p.waitForSelector('.cm-content');
 const source='［＃章：第一部］\n序文\n第一章［＃大見出し］\n節［＃中見出し］\n本文\n第二章［＃大見出し］\n結び';
 await p.evaluate(async source=>{const {workspace:w}=await import('/app.js');w.load(source);await w.check()},source);
 assert.equal(await p.locator('#chapter-split').isChecked(),false);
 const before=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.length});
 await p.locator('#chapter-split').check();await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check()});
 assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.length}),before+2);
 assert.equal(await p.locator('#outline option').allTextContents().then(a=>a.filter(x=>x.includes('第二章')).length),1);
 await p.locator('#outline').selectOption({label:'　第二章'});await p.frameLocator('#preview').getByRole('heading',{name:'第二章',exact:true}).waitFor();
 assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number}),6);
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(saved.source,source);assert.equal(saved.metadata.split_at_large_headings,true);
 saved.version=5;await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'再開.sora',project});await w.check()},saved);assert.equal(await p.locator('#chapter-split').isChecked(),true);
 await p.locator('#chapter-split').uncheck();await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check();await w.save()});
 assert.equal(saved.source,source);assert.equal(Object.hasOwn(saved.metadata,'split_at_large_headings'),false);
 assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.length}),before);assert.deepEqual(errors,[]);
 await p.screenshot({path:root+'/target/chapter-split/desktop.png'});console.log('初期オフ・通常大見出し分割・既存章/中見出し目次・移動・保存/世代5再開・解除・原稿不変を確認');
 }finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
