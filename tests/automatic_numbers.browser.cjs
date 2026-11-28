// 自動採番の1〜3桁縦中横、全角ピリオド、縦横/横組み内の配置と原稿保持。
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

 const out=root+'/target/automatic-number-punctuation';fs.mkdirSync(out,{recursive:true});
 let source='本文12・100\n［＃ここから番号付きリスト］\n';
 for(let n=1;n<=105;n++){source+=`項目${n} 本文12\n`;if(n===9)source+='\n'}source+='［＃ここで番号付きリスト終わり］\n';
 for(let n=1;n<=100;n++)source+=`参照${n}［＃注参照：auto${n}］\n`;
 for(let n=1;n<=11;n++)source+='再参照［＃注参照：auto1］\n';
 for(let n=1;n<=100;n++)source+=`［＃ここから${n%2?'脚注':'文末注'}：auto${n}］\n注本文${n}\n［＃ここで${n%2?'脚注':'文末注'}終わり］\n`;
 source+='［＃ここから横組み］\n［＃ここから番号付きリスト］\n横組みの本文12\n［＃ここで番号付きリスト終わり］\n［＃ここで横組み終わり］';
 for(const mode of ['vertical_rl','horizontal_tb']){
  await p.locator('#mode').selectOption(mode);await p.evaluate(async source=>{const {workspace:w}=await import('/app.js');w.load(source);await w.check()},source);
  await p.waitForFunction(()=>document.querySelector('#preview').contentDocument?.__sourceClickReady);
  assert.equal(await p.locator('#problems-body tr').count(),0);
  const frame=p.frameLocator('#preview');
  for(const size of [16,24,32]){
   const result=await frame.locator('body').evaluate((body,size)=>{
    body.style.fontSize=size+'px';const doc=body.ownerDocument,win=doc.defaultView,rect=e=>{const r=e.getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height}},measure=e=>{const c=win.getComputedStyle(e),digits=[];for(let n=0;n<e.firstChild.length;n++){const r=doc.createRange();r.setStart(e.firstChild,n);r.setEnd(e.firstChild,n+1);digits.push(rect(r))}return {text:e.textContent,orientation:c.textOrientation,combine:c.textCombineUpright,writing:c.writingMode,fontSize:parseFloat(c.fontSize),box:rect(e),digits}};
    const list=doc.querySelector('ol.sora-list'),items=[1,10,12,100,105].map(n=>{const li=list.querySelector(`li[value="${n}"]:not(.list-gap)`);return {n,number:measure(li.querySelector('.auto-number')),period:measure(li.querySelector('.list-marker-period')),marker:rect(li.querySelector('.list-marker')),p:rect(li.querySelector('p'))}});
    return {size,list:rect(list),items,notes:[...doc.querySelectorAll('.note-ref .auto-number')].filter(e=>['1','10','100'].includes(e.textContent)).map(measure),labels:[...doc.querySelectorAll('.note-label .auto-number')].filter(e=>['1','10','100'].includes(e.textContent)).map(measure),back:[...doc.querySelectorAll('#note-auto1 .note-backlinks a')].map(e=>e.textContent),horizontal:measure(doc.querySelector('.horizontal-block .auto-number')),body:doc.querySelector('p').textContent,markerInP:!!doc.querySelector('p .list-marker'),gap:doc.querySelector('.list-gap').textContent};
   },size);
   const check=n=>{assert.equal(n.orientation,'upright');assert.equal(n.combine,n.text.length<=3?'all':'none');const d=n.digits;if(n.writing==='vertical-rl'){assert.ok(n.text.length>3?n.box.height>=n.fontSize*3.9:n.box.height<=n.fontSize*1.1,JSON.stringify(n));if(d.length>1&&n.text.length>3){assert.ok(d[1].y>d[0].y+n.fontSize*.8);assert.ok(Math.abs(d[1].x-d[0].x)<1)}}else if(d.length>1){assert.ok(d[1].x>d[0].x);assert.ok(Math.abs(d[1].y-d[0].y)<1)}};
   result.items.forEach(item=>{check(item.number);assert.ok(mode==='vertical_rl'?item.marker.y>=result.list.y-1:item.marker.x>=result.list.x-1,JSON.stringify({item,list:result.list}));assert.equal(item.period.text,'．');assert.equal(item.period.orientation,'upright');assert.ok(mode==='vertical_rl'?item.marker.y+item.marker.height<=item.p.y+1:item.marker.x+item.marker.width<=item.p.x+1,JSON.stringify(item))});result.notes.forEach(check);result.labels.forEach(check);assert.deepEqual(result.back,['本文へ戻る']);check(result.horizontal);assert.equal(result.horizontal.writing,'horizontal-tb');assert.equal(result.body,'本文12・100');assert.equal(result.markerInP,false);assert.equal(result.gap.trim(),'');geometry.push({mode,...result});
  }
  assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source}),source);
  await frame.locator('body').evaluate(body=>body.style.fontSize='24px');await p.screenshot({path:out+`/${mode}.png`});for(const n of [12,100]){await frame.locator(`li[value="${n}"] .auto-number`).first().scrollIntoViewIfNeeded();await p.screenshot({path:out+`/${mode}-${n}.png`})}
  const payload=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input()});fs.writeFileSync(out+`/${mode}.input.json`,JSON.stringify(payload));const response=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});assert.ok(response.ok);fs.writeFileSync(out+`/${mode}.epub`,Buffer.from(await response.arrayBuffer()));
 }
 fs.writeFileSync(out+'/geometry.json',JSON.stringify(geometry,null,2));assert.deepEqual(errors,[]);console.log('自動番号：縦横3サイズ・1/10/12/100/105・脚注/文末注/戻りリンク1個・横組み内・原稿保持を確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
