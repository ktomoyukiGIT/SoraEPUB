// 注の単一戻り先と外字の中心を、共有原稿・分割ページ上で実測する。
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

 const out=root+'/target/final-polish';fs.mkdirSync(out,{recursive:true});
 const gaiji='※［＃画像外字（g.png）：G］';
 const source=`［＃章：前］\n漢${gaiji}字\n｜漢${gaiji}字《かんじ》\n［＃ここから横組み］\n漢${gaiji}字\n［＃ここで横組み終わり］\n［＃ここから表］\n漢${gaiji}字\t表\n［＃ここで表終わり］\n前の参照［＃注参照：f］［＃注参照：e］\n［＃章：後］\n後の参照［＃注参照：f］［＃注参照：e］\n［＃ここから脚注：f］\n脚注の説明《せつめい》\n［＃ここで脚注終わり］\n［＃ここから文末注：e］\n文末の説明\n［＃ここで文末注終わり］`;
 const project={format:'soraepub-project',version:4,title:'注と外字の仕上げ',creator:'',identifier:'urn:test:final-polish',writing_mode:'vertical_rl',source,assets:[{path:'g.png',media_type:'image/png',data:[...fs.readFileSync(root+'/tests/fixtures/gaiji.png')]}]};
 for(const mode of ['vertical_rl','horizontal_tb']){
  project.writing_mode=mode;await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'試験.sora',project});await w.check();w.showPage(0)},project);
  await p.waitForFunction(()=>{const d=document.querySelector('#preview').contentDocument;return d?.__sourceClickReady&&[...d.images].every(i=>i.complete&&i.naturalWidth)});assert.equal(await p.locator('#problems-body tr').count(),0);
  const frame=p.frameLocator('#preview');
  for(const size of [16,24,32])for(const font of ['"Hiragino Mincho ProN",serif','sans-serif']){
   const measured=await frame.locator('body').evaluate((body,{size,font})=>{body.style.fontSize=size+'px';body.style.fontFamily=font;return [...body.querySelectorAll('img.gaiji')].map(img=>{const doc=body.ownerDocument,w=doc.defaultView,r=img.getBoundingClientRect(),n=img.previousSibling;const range=doc.createRange();range.setStart(n,n.textContent.length-1);range.setEnd(n,n.textContent.length);const t=range.getBoundingClientRect(),css=w.getComputedStyle(img);return {writing:css.writingMode,align:css.verticalAlign,dx:r.x+r.width/2-t.x-t.width/2,dy:r.y+r.height/2-t.y-t.height/2,width:r.width,height:r.height}})}, {size,font});
   assert.equal(measured.length,4);for(const item of measured){if(item.writing==='vertical-rl'){assert.equal(item.align,'baseline');assert.ok(Math.abs(item.dx)<.65,JSON.stringify({size,font,item}))}else assert.equal(item.align,'middle');assert.ok(Math.abs(item.width-size)<.1);assert.ok(Math.abs(item.height-size)<.1)}geometry.push({mode,size,font,measured});
  }
  await frame.locator('body').evaluate(body=>{body.style.fontSize='32px';body.style.fontFamily='"Hiragino Mincho ProN",serif'});await p.screenshot({path:out+`/gaiji-${mode}.png`});
  // 別章の2つの参照から同じ文末注へ移動し、その都度一つのリンクで元へ戻る。
  for(const [page,reference] of [[0,2],[1,4],[0,2]]){
   await p.evaluate(async page=>{const {workspace:w}=await import('/app.js');w.showPage(page)},page);await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.__sourceClickReady);
   await frame.locator(`#note-ref-${reference}`).click();await p.waitForFunction(()=>!!document.querySelector('#preview').contentDocument?.getElementById('note-e'));
   const back=frame.locator('#note-e .note-backlinks a');assert.equal(await back.count(),1);assert.equal(await back.innerText(),'本文へ戻る');assert.equal(await back.getAttribute('href'),`#note-ref-${reference}`);await back.click();await p.waitForFunction(page=>document.querySelector('#preview').contentDocument?.body?.getAttribute('data-preview-page-index')===String(page),page);
  }
  for(const [page,reference] of [[0,1],[1,3]]){await p.evaluate(async page=>{const {workspace:w}=await import('/app.js');w.showPage(page)},page);await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.__sourceClickReady);await frame.locator(`#note-ref-${reference}`).click();await p.waitForSelector('#note-popup');assert.equal(await p.locator('#note-popup ruby rt').innerText(),'せつめい');await p.getByRole('button',{name:'閉じる',exact:true}).click();}
  assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source}),source);
  const payload=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input()});fs.writeFileSync(out+`/${mode}.input.json`,JSON.stringify(payload));const response=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});assert.ok(response.ok);fs.writeFileSync(out+`/${mode}.epub`,Buffer.from(await response.arrayBuffer()));
 }
 fs.writeFileSync(out+'/geometry.json',JSON.stringify(geometry,null,2));assert.deepEqual(errors,[]);console.log('注と外字：縦横3サイズ/2書体・ルビ/横組み/表・別章の参照元へ単一リンクで往復・脚注表示・原稿保持を確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
