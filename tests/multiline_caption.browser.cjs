// 専用画面の範囲挿入/Undo・図版との配置・元行・保存再開。変換は実Rust。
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
 await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');await p.locator('#pv-auto').uncheck();
 const png=await p.evaluate(()=>{const c=document.createElement('canvas');c.width=800;c.height=500;const g=c.getContext('2d');g.fillStyle='#267c83';g.fillRect(0,0,800,500);g.strokeStyle='#fff';g.lineWidth=12;g.strokeRect(30,30,740,440);g.fillStyle='#fff';g.font='50px sans-serif';g.fillText('図版と複数行の説明',100,270);return c.toDataURL('image/png').split(',')[1]});
 const assets=[{path:'a.png',media_type:'image/png',data:[...Buffer.from(png,'base64')]},{path:'g.png',media_type:'image/png',data:[...Buffer.from(png,'base64')]}];
 const body='港《みなと》😀\n\n［＃太字］撮影記録［＃太字終わり］。※［＃画像外字（g.png）：記号］の説明［＃注参照：n］';
 const raw='前の本文\n［＃図（a.png）入る］\n'+body+'\n後の本文\n［＃ここから文末注：n］\n注本文\n［＃ここで文末注終わり］';
 const project={format:'soraepub-project',version:4,title:'試験',creator:'',identifier:'urn:test:multiline-caption',writing_mode:'vertical_rl',source:raw,assets};
 await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'試験.sora',project});const from=project.source.indexOf('港'),to=project.source.indexOf('\n後の本文');w.editor.dispatch({selection:{anchor:from,head:to}})},project);
 await p.getByRole('button',{name:'キャプション（複数行）',exact:false}).click();
 const expected=raw.replace(body,'［＃ここからキャプション］\n'+body+'\n［＃ここでキャプション終わり］');
 const text=()=>p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source});assert.equal(await text(),expected);
 await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'})));assert.equal(await text(),raw);await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'})));assert.equal(await text(),expected);
 const show=async()=>{await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check();w.showPage(1)});await p.waitForFunction(()=>{const d=document.querySelector('#preview').contentDocument;return d?.querySelector('.caption-group')&&d.__sourceClickReady&&[...d.images].every(i=>i.complete&&i.naturalWidth)})};
 fs.mkdirSync(root+'/target/multiline-caption-validation',{recursive:true});
 for(const mode of ['vertical_rl','horizontal_tb']){
  await p.locator('#mode').selectOption(mode);await show();assert.equal(await p.locator('#problems-body tr').count(),0);assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.length}),3);
  const frame=p.frameLocator('#preview');assert.equal(await frame.locator('.caption-group').count(),1);assert.equal(await frame.locator('.caption-group>p.caption').count(),3);
  for(const size of [16,24,32]){
   const measured=await frame.locator('body').evaluate((body,size)=>{body.style.fontSize=size+'px';const image=body.querySelector('figure img'),group=body.querySelector('.caption-group'),r=image.getBoundingClientRect(),c=group.getBoundingClientRect();return {size,mode:getComputedStyle(group).writingMode,below:c.top>=r.bottom-1,image:[r.width,r.height],group:[c.top,c.bottom],height:innerHeight,rows:[...group.querySelectorAll('p.caption')].map(e=>({font:parseFloat(getComputedStyle(e).fontSize),indent:getComputedStyle(e).textIndent,line:e.dataset.sourceLine}))} },size);
   assert.equal(measured.mode,'horizontal-tb');assert.ok(measured.below,JSON.stringify(measured));assert.ok(measured.group[1]<=measured.height+1,JSON.stringify(measured));assert.ok(Math.abs(measured.image[0]/measured.image[1]-1.6)<.02);assert.ok(measured.rows.every(r=>Math.abs(r.font-size*.85)<.01&&r.indent==='0px'));assert.deepEqual(measured.rows.map(r=>Number(r.line)),[3,4,5]);geometry.push({mode,...measured});
  }
  await frame.locator('.caption-group p.caption').last().click();assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number}),6);
  const payload=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input()});fs.writeFileSync(root+'/target/multiline-caption-validation/input.json',JSON.stringify(payload));const r=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});assert.ok(r.ok);fs.writeFileSync(root+`/target/multiline-caption-validation/${mode}.epub`,Buffer.from(await r.arrayBuffer()));
  await p.screenshot({path:root+`/target/multiline-caption-validation/${mode}.png`});
 }
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(saved.source,expected);await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');project.version=4;await w.open({name:'再開.sora',project})},saved);await show();assert.equal(await text(),expected);
 fs.writeFileSync(root+'/target/multiline-caption-validation/geometry.json',JSON.stringify(geometry,null,2));assert.deepEqual(errors,[]);console.log('複数行キャプション：範囲挿入/Undo/Redo・縦横3サイズ・図版と同じページ/非重複・空行/ルビ/外字/注・元行移動・保存再開・EPUBを確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
