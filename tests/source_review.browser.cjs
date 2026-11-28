// ソース監査で見つけた非同期処理とプレビューの境界を確認。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const root=process.cwd(),api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318);
const server=http.createServer((req,res)=>{const f=path.resolve(root,'target/desktop-ui','.'+(req.url==='/'?'/index.html':req.url));if(!f.startsWith(root+'/target/desktop-ui/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',f.endsWith('.js')?'text/javascript':f.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(f))}catch{res.writeHead(404).end()}});
(async()=>{await new Promise(r=>server.listen(0,'127.0.0.1',r));const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});try{
 const p=await browser.newPage({viewport:{width:1440,height:1000}}),errors=[];let saved,releaseSave,folder=null,holdSave=false,holdImage=false,releaseImage;p.setDefaultTimeout(10000);p.on('pageerror',e=>errors.push(e.message));
 await p.exposeFunction('nativeInvoke',async(cmd,args)=>{
  if(cmd==='preview'){const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});assert.ok(r.ok);return r.json()}
  if(cmd==='book_css')return(await fetch(api+'/book.css')).text();if(cmd==='image_warnings')return [];if(cmd==='current_image_folder')return folder;if(cmd==='image_folder'){folder='/tmp/review-selected-images';return {files:[]}}
  if(cmd==='read_project_image'){if(holdImage&&args.path==='two.gif')return await new Promise(resolve=>releaseImage=resolve);return [...Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==','base64')]}
  if(cmd==='save_file'){saved=JSON.parse(new TextDecoder().decode(new Uint8Array(args.data)));if(holdSave)return await new Promise(resolve=>releaseSave=resolve);return true}return true;
 });
 await p.addInitScript(()=>{window.__liveBlobs=new Set();const make=URL.createObjectURL.bind(URL),drop=URL.revokeObjectURL.bind(URL);URL.createObjectURL=b=>{const u=make(b);window.__liveBlobs.add(u);return u};URL.revokeObjectURL=u=>{window.__liveBlobs.delete(u);drop(u)};window.__TAURI__={core:{invoke:(c,a)=>{if(c==='save_file')window.__saveRequested=true;if(c==='read_project_image'&&a.path==='two.gif')window.__secondImageRequested=true;return window.nativeInvoke(c,a)}},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}}});
 await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');await p.locator('#pv-auto').uncheck();
 const project={format:'soraepub-project',version:4,title:'確認',creator:'',identifier:'urn:test:review',writing_mode:'vertical_rl',source:'本文',assets:[]};
 await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'確認.sora',project});w.load('変更した本文')},project);
 holdSave=true;await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');window.__pendingSave=w.save()});await p.waitForFunction(()=>window.__saveRequested);
 await p.locator('#img-pick').click();await p.waitForFunction(()=>document.querySelector('#img-label').textContent==='/tmp/review-selected-images');releaseSave(true);await p.evaluate(()=>window.__pendingSave);
 assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.dirty}),true,'保存中に画像フォルダを変更した後も未保存を保持する');
 holdSave=false;await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.dirty}),false);
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.load('［＃外部リンク（https://example.org/）：資料］');await w.check()});await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.querySelector('a.external-link'));
 const prevented=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.editor.dispatch({changes:{from:0,insert:'変更'}});const link=document.querySelector('#preview').contentDocument.querySelector('a.external-link');link.setAttribute('href','#stay');const e=new MouseEvent('click',{bubbles:true,cancelable:true});link.dispatchEvent(e);return e.defaultPrevented});assert.equal(prevented,true,'古いプレビューのリンクは既定の画面遷移も止める');
 const before=await p.evaluate(()=>window.__liveBlobs.size);holdImage=true;
 await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');window.__pendingImageOpen=w.open({name:'画像.sora',project:{...project,source:'［＃図（one.gif）入る］\n［＃図（two.gif）入る］'},asset_paths:['one.gif','two.gif']})},project);await p.waitForFunction(()=>window.__secondImageRequested);
 assert.equal(await p.evaluate(()=>window.__liveBlobs.size),before+1);await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.editor.dispatch({changes:{from:0,insert:'変更'}})});releaseImage([...Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==','base64')]);await p.evaluate(()=>window.__pendingImageOpen);assert.equal(await p.evaluate(()=>window.__liveBlobs.size),before,'中止したプレビューの画像URLを解放する');
 assert.deepEqual(errors,[]);console.log('ソース監査：保存中の画像フォルダ変更の未保存状態と、古いリンクの既定遷移抑止・中止した画像URLの解放を確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
