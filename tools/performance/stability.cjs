// 任意実行の有限な連続操作試験。通常の*.browser.cjs一覧へ含めない。
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),http=require('node:http');
const {spawn,execFileSync}=require('node:child_process');
const {performance}=require('node:perf_hooks');
const {chromium}=require(path.resolve('tools/quality/node_modules/playwright-core'));
const fixtures=path.resolve(process.argv[2]),out=path.resolve(process.argv[3]),seconds=Number(process.argv[4]||600);
assert.ok(Number.isFinite(seconds)&&seconds>=30&&seconds<=3600);
fs.mkdirSync(out,{recursive:false});
const cases=Object.fromEntries(['normal','large','images'].map(n=>[n,JSON.parse(fs.readFileSync(path.join(fixtures,n+'.input.json')))]));
let active='normal',saveMode='ok',saved,backup,token=0,api,browser,server,backend;
const rows=[],errors=[],calls=[],sourceHashes={};let imageVisits=0;
const hash=bytes=>require('node:crypto').createHash('sha256').update(bytes).digest('hex');
for(const [name,item] of Object.entries(cases))sourceHashes[name]=hash(item.source);
function snapshot(name,input){return {...input,format:'soraepub-project',version:4,assets:cases[name].assets};}
function writeAtomic(filename,data){const temporary=filename+'.pending';fs.writeFileSync(temporary,data);fs.renameSync(temporary,filename);}
async function core(command,input){const response=await fetch(api+'/api/'+command,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(input)});if(!response.ok)throw Error(await response.text());return command==='export'?Buffer.from(await response.arrayBuffer()):response.json();}
async function memory(page){
 const pageSession=await page.context().newCDPSession(page);await pageSession.send('Performance.enable');
 const metrics=Object.fromEntries((await pageSession.send('Performance.getMetrics')).metrics.map(x=>[x.name,x.value]));await pageSession.detach();
 const session=await browser.newBrowserCDPSession();const processes=await session.send('SystemInfo.getProcessInfo');await session.detach();
 const ids=processes.processInfo.map(p=>Number(p.id)).filter(Number.isInteger);let browserRss=0;
 const rss=execFileSync('ps',['-o','pid=,rss=','-p',ids.join(',')],{encoding:'utf8'});
 for(const line of rss.trim().split('\n'))browserRss+=Number(line.trim().split(/\s+/)[1]||0)*1024;
 const backendRss=Number(execFileSync('ps',['-o','rss=','-p',String(backend.pid)],{encoding:'utf8'}).trim())*1024;
 return {browser_group_rss_bytes:browserRss,backend_rss_bytes:backendRss,js_heap_used:metrics.JSHeapUsedSize??null,documents:metrics.Documents??null,nodes:metrics.Nodes??null};
}
async function frameReady(page){await page.waitForFunction(()=>{const d=document.querySelector('#preview').contentDocument;return d!==window.__beforePerfDoc&&d?.__sourceClickReady&&[...d.images].every(i=>i.complete&&i.naturalWidth)},null,{timeout:60000});await page.evaluate(()=>document.querySelector('#preview').contentDocument.fonts.ready);assert.equal(await page.locator('#problems-body tr').count(),0);}
async function open(page,name,project){active=name;const start=performance.now();await page.evaluate(async ({p,paths})=>{const {workspace:w}=await import('/app.js');window.__beforePerfDoc=document.querySelector('#preview').contentDocument;await w.open({name:'自作試験.sora',project:{format:'soraepub-project',version:4,...p,assets:[]},asset_paths:paths});}, {p:{...project,assets:[]},paths:cases[name].assets.map(a=>a.path)});await frameReady(page);return performance.now()-start;}
async function check(page){const start=performance.now();await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');window.__beforePerfDoc=document.querySelector('#preview').contentDocument;await w.check()});await frameReady(page);return performance.now()-start;}
async function verify(page,expected){const data=await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');const i=w.input();return {source:i.source,title:i.title,identifier:i.identifier,metadata:i.metadata,assets:i.assets.length,dirty:w.dirty}});assert.equal(data.source,expected);assert.equal(data.title,cases[active].title);assert.equal(data.identifier,cases[active].identifier);assert.deepEqual(data.metadata,cases[active].metadata);assert.equal(data.assets,0);return data;}
(async()=>{
 backend=spawn(path.resolve('target/release/examples/gui'),['--port','0'],{stdio:['ignore','pipe','pipe']});
 api=await new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(Error('専用API起動時間切れ')),15000);backend.stdout.on('data',b=>{const url=String(b).match(/http:\/\/127\.0\.0\.1:\d+/);if(url){clearTimeout(timer);resolve(url[0])}});backend.on('error',reject);backend.once('exit',code=>reject(Error('API終了 '+code)))});
 const ui=path.resolve('target/desktop-ui');server=http.createServer((req,res)=>{const f=path.resolve(ui,'.'+(req.url==='/'?'/index.html':req.url));if(!f.startsWith(ui+path.sep))return res.writeHead(403).end();try{res.setHeader('Content-Type',f.endsWith('.js')?'text/javascript':f.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(f))}catch{res.writeHead(404).end()}});await new Promise(r=>server.listen(0,'127.0.0.1',r));
 browser=await chromium.launch({executablePath:process.env.SORAEPUB_CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});
 const page=await browser.newPage({viewport:{width:1440,height:1000}});page.setDefaultTimeout(60000);page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('nativeInvoke',async(cmd,args)=>{
  const start=performance.now();try{
   if(cmd==='preview')return await core('preview',args.input);
   if(cmd==='book_css')return(await fetch(api+'/book.css')).text();
   if(cmd==='current_image_folder')return null;
   if(cmd==='image_warnings')return [];
   if(cmd==='list_project_images')return {files:[],skipped:0};
   if(cmd==='read_project_image'){const a=cases[active].assets.find(a=>a.path===args.path);if(!a)throw Error('試験画像不足');return a.data;}
   if(cmd==='save_file'){
    if(saveMode==='cancel')return false;if(saveMode==='fail')throw Error('試験用の保存失敗');
    const input=JSON.parse(Buffer.from(args.data).toString());saved=snapshot(active,input);writeAtomic(path.join(out,'saved.sora'),JSON.stringify(saved));return true;
   }
   if(cmd==='export_file'){
    const input={...args.input,assets:cases[active].assets};const bytes=await core('export',input);writeAtomic(path.join(out,'browser-'+active+'.epub'),bytes);return true;
   }
   if(cmd==='recovery_init')return {enabled:true,token:'own-'+(++token),warnings:[]};
   if(cmd==='recovery_begin')return 'own-'+(++token);
   if(cmd==='recovery_prompt')return null;
   if(cmd==='recovery_save'){backup=snapshot(active,args.input);writeAtomic(path.join(out,'recovery.json'),JSON.stringify(backup));return Date.now();}
   if(cmd==='get_appearance')return null;
   if(cmd==='list_fonts')return [];
   return true;
  }finally{if(['preview','save_file','export_file','recovery_save'].includes(cmd))calls.push({cmd,case:active,ms:performance.now()-start});}
 });
 await page.addInitScript(()=>{window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}};const live=new Set();const create=URL.createObjectURL.bind(URL),revoke=URL.revokeObjectURL.bind(URL);URL.createObjectURL=b=>{const u=create(b);live.add(u);return u};URL.revokeObjectURL=u=>{live.delete(u);return revoke(u)};window.__liveTestUrls=live;});
 const launchStart=performance.now();await page.goto(`http://127.0.0.1:${server.address().port}/`);await page.waitForFunction(async()=>{const {workspace:w}=await import('/app.js');await w.ready;return true});
 await page.locator('#pv-auto').uncheck();await page.locator('#pv-follow').uncheck();
 const launchMs=performance.now()-launchStart,caseLoads=[];
 for(const name of ['normal','large','images']){const load_ms=await open(page,name,cases[name]);await verify(page,cases[name].source);caseLoads.push({name,load_ms,...await memory(page)});console.log('原稿読込 '+name+' '+Math.round(load_ms)+'ms');}
 const begin=performance.now();let n=0;
 while(performance.now()-begin<seconds*1000){
  const cycleStart=performance.now(),name=['large','large','images','large','normal','large'][n%6];let loadMs=null;
  if(active!==name)loadMs=await open(page,name,cases[name]);
  const before=await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source});
  const addition=`\n連続操作の確認${n}。`,expected=before+addition;
  const editMs=await page.evaluate(async addition=>{const {workspace:w}=await import('/app.js');const t=performance.now();w.editor.dispatch({selection:{anchor:w.editor.state.doc.length}});w.insert(addition);window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'}));window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'}));return performance.now()-t},addition);
  await verify(page,expected);
  // Undo/Redoをそれぞれ単独でも照合する。
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'})));await verify(page,before);
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'})));await verify(page,expected);
  const previewMs=await check(page);
  if(name==='images'){
   const count=await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.map((p,i)=>p.doc.querySelector('img')?i:-1).filter(i=>i>=0)});
   for(const i of count){await page.evaluate(async i=>{const {workspace:w}=await import('/app.js');window.__beforePerfDoc=document.querySelector('#preview').contentDocument;w.showPage(i)},i);await frameReady(page);imageVisits++;}
   assert.equal(count.length,20);
  }
  if(n%3===0){await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(saved.source,expected);assert.deepEqual(saved.assets,cases[name].assets);await open(page,name,saved);await verify(page,expected);}
  if(n%6===2){await page.locator('#btn-export').click();await page.waitForFunction(()=>document.querySelector('#status-msg').textContent==='EPUBを保存しました');}
  const live=await page.evaluate(()=>window.__liveTestUrls.size);assert.equal(live,cases[name].assets.length);
  const usage=await memory(page);assert.ok(usage.browser_group_rss_bytes<3*1024**3,'ブラウザRSSの安全上限3GiB');
  rows.push({cycle:n,name,elapsed_seconds:(performance.now()-begin)/1000,load_ms:loadMs,edit_ms:editMs,preview_ms:previewMs,cycle_ms:performance.now()-cycleStart,live_blob_urls:live,...usage});
  fs.writeFileSync(path.join(out,'progress.json'),JSON.stringify({launchMs,caseLoads,rows,errors,calls,imageVisits},null,2));
  console.log('連続操作 '+n+' '+name+' '+Math.round(rows.at(-1).elapsed_seconds)+'s RSS '+Math.round(usage.browser_group_rss_bytes/1048576)+'MiB');n++;
  await new Promise(r=>setTimeout(r,Math.max(0,10000-(performance.now()-cycleStart))));
 }
 await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});const savedHash=hash(fs.readFileSync(path.join(out,'saved.sora')));
 await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.insert('\n取消と失敗の確認。')});const pending=await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source});
 for(const mode of ['cancel','fail']){saveMode=mode;await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(hash(fs.readFileSync(path.join(out,'saved.sora'))),savedHash);assert.ok((await verify(page,pending)).dirty);}
 await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.flushBackup()});assert.equal(backup.source,pending);assert.deepEqual(backup.assets,cases[active].assets);saveMode='ok';await page.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});await open(page,active,saved);await verify(page,pending);assert.deepEqual(errors,[]);
 fs.writeFileSync(path.join(out,'result.json'),JSON.stringify({ok:true,seconds:(performance.now()-begin)/1000,launchMs,caseLoads,rows,errors,calls,imageVisits,sourceHashes,cancel_and_failure_preserved:true,backup_snapshot_preserved:true,native_storage:'simulated bridge with real Node file IO; Rust API used for preview/export'},null,2));
})().catch(e=>{fs.writeFileSync(path.join(out,'failure.json'),JSON.stringify({error:e.stack,rows,errors,calls},null,2));console.error(e);process.exitCode=1}).finally(async()=>{await browser?.close();server?.close();backend?.kill();});
