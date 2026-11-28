// 実Rust API＋専用画面で独立図版、縦横比、位置対応、注の往復を確認する。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318),root=process.cwd();
const server=http.createServer((req,res)=>{const file=path.resolve(root,'target/desktop-ui','.'+(req.url==='/'?'/index.html':req.url));if(!file.startsWith(root+'/target/desktop-ui/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',({'.html':'text/html','.js':'text/javascript','.css':'text/css'})[path.extname(file)]||'application/octet-stream');res.end(fs.readFileSync(file))}catch{res.writeHead(404).end()}});
(async()=>{await new Promise(r=>server.listen(4320,'127.0.0.1',r));const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});try{
 const page=await browser.newPage({viewport:{width:1500,height:1000}}),errors=[],report=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('nativeInvoke',async(cmd,args)=>{if(cmd==='preview'){const r=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});assert.ok(r.ok);return r.json()}if(cmd==='book_css')return (await fetch(api+'/book.css')).text();if(cmd==='image_warnings')return [];if(cmd==='current_image_folder')return null;return true});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
 await page.goto('http://127.0.0.1:4320/');await page.waitForSelector('.cm-content');await page.locator('#pv-auto').uncheck();
 const project=JSON.parse(fs.readFileSync('target/illustrations/project.json','utf8'));
 const show=async(index)=>{await page.evaluate(async i=>{const {workspace:w}=await import('/app.js');w.showPage(i)},index);await page.waitForFunction(i=>{const d=document.querySelector('#preview').contentDocument;return d?.__sourceClickReady&&d.body.dataset.previewPageIndex===String(i)&&[...d.images].every(img=>img.complete&&img.naturalWidth>0)},index)};
 for(const mode of ['vertical_rl','horizontal_tb']){
  await page.evaluate(async p=>{const {workspace:w}=await import('/app.js');await w.open({name:'図版.sora',project:p})},{...project,writing_mode:mode});
  const state=await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');return {pages:w.pages.map(p=>({image:!!p.doc.querySelector('.illustration-page'),lines:p.lines,html:p.doc.body.outerHTML})),source:w.editor.state.doc.toString()}});
  assert.equal(state.source,project.source);assert.deepEqual(state.pages.map(p=>p.image),[false,true,true,false]);
  const expected=JSON.parse(fs.readFileSync(`target/illustrations/${mode}.preview.json`));assert.deepEqual(state.pages.flatMap(p=>p.lines),expected.block_lines);
  for(const index of [1,2]){
   await show(index);const frame=page.locator('#preview').contentFrame();
   const metric=await frame.locator('body').evaluate(body=>{const holder=body.querySelector('.illustration-page'),image=holder.querySelector('figure img'),r=image.getBoundingClientRect(),h=holder.getBoundingClientRect();return {mode:getComputedStyle(body).writingMode,natural:[image.naturalWidth,image.naturalHeight],rect:[r.x,r.y,r.width,r.height],center:Math.abs((r.left+r.right)/2-(h.left+h.right)/2),viewport:[innerWidth,innerHeight],indent:!!holder.querySelector('.indent,.ground-aligned'),figures:holder.querySelectorAll('figure').length,captions:holder.querySelectorAll('p.caption').length,gaiji:holder.querySelectorAll('img.gaiji').length}});
   assert.equal(metric.mode,'horizontal-tb');assert.equal(metric.indent,false);assert.equal(metric.figures,1);assert.ok(metric.center<2,JSON.stringify(metric));
   const [x,y,w,h]=metric.rect;assert.ok(x>=-1&&y>=-1&&x+w<=metric.viewport[0]+1&&y+h<=metric.viewport[1]+1,JSON.stringify(metric));assert.ok(Math.abs(w/h-metric.natural[0]/metric.natural[1])<.01,JSON.stringify(metric));
   assert.equal(metric.captions,index===1?2:0);assert.equal(metric.gaiji,index===1?1:0);report.push({mode,index,...metric});
   if(index===1){await frame.locator('p.caption').first().click();const head=await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.selection.main.head});assert.ok(head>=project.source.indexOf('説明［')&&head<=project.source.indexOf('説明［')+2);await page.screenshot({path:`target/illustrations/${mode}-desktop.png`});}
  }
  await show(3);await page.locator('#preview').contentFrame().locator('a[data-note-id=e]').click();await page.waitForTimeout(50);await page.locator('#preview').contentFrame().locator('#note-e .note-backlinks a').click();
  await show(0);await page.locator('#preview').contentFrame().locator('a[data-note-id=f]').click();await page.waitForSelector('#note-popup');await page.locator('#note-popup button').filter({hasText:'原稿で編集'}).click();
  assert.equal(await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.selection.main.head}),project.source.indexOf('［＃ここから脚注'));
 }
 // 図版だけの前後の空行/単独改ページは余分な区画を作らず、明示的な空白頁は残す。
 for(const [source,count] of [['［＃図（wide.png）入る］\n\n説明［＃「説明」はキャプション］',1],['\n［＃改ページ］\n［＃図（wide.png）入る］\n\n［＃改ページ］\n',1],['前\n［＃改ページ］\n［＃改ページ］\n［＃図（wide.png）入る］\n後',4]]){await page.evaluate(async({p,source})=>{const {workspace:w}=await import('/app.js');await w.open({name:'境界.sora',project:{...p,source}})},{p:project,source});assert.equal(await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.length}),count)}
 assert.deepEqual(errors,[]);fs.writeFileSync('target/illustrations/browser-result.json',JSON.stringify(report,null,2));console.log('独立図版: 縦横/横長・縦長/中央/収まり/縦横比/原稿位置/行内外字/注/改ページ: OK');
 }finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
