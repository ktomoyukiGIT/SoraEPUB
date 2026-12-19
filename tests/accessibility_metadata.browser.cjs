// 専用のChromeと一時APIだけで、書誌の取消・保存再開・未設定復帰を検証する。
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'../tools/quality/node_modules/playwright-core');
const api=process.env.SORAEPUB_TEST_API_URL;
if(!api)throw Error('SORAEPUB_TEST_API_URLに専用のGUI APIを指定してください');
const base=path.resolve('target/desktop-ui'),out=path.resolve('target/accessibility-metadata');
const server=http.createServer((req,res)=>{const file=path.resolve(base,'.'+(req.url==='/'?'/index.html':req.url));if(!file.startsWith(base+'/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',file.endsWith('.js')?'text/javascript':file.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(file));}catch{res.writeHead(404).end();}});
const expected={access_modes:['textual'],sufficient_modes:[['textual']],features:['tableOfContents'],hazards:['unknown'],summary:'危険要因と支援技術の組合せは未確認です。<&'};
async function fill(p){
 for(const [key,val] of [['access_modes','textual'],['features','tableOfContents'],['hazards','unknown']]){const c=p.locator(`[name="accessibility-${key}"][value="${val}"]`);await c.evaluate(c=>c.closest('details').open=true);await c.check();}
 await p.locator('[name=accessibility-sufficient_modes]').fill('textual');await p.locator('[name=accessibility-summary]').fill(expected.summary);
}
(async()=>{
 fs.mkdirSync(out,{recursive:true});await new Promise(r=>server.listen(0,'127.0.0.1',r));
 const browser=await chromium.launch({executablePath:process.env.SORAEPUB_CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const p=await browser.newPage({viewport:{width:1440,height:1100}}),errors=[];p.on('pageerror',e=>errors.push(e.message));let saved;
  await p.exposeFunction('nativeInvoke',async(cmd,args)=>{
   if(cmd==='book_css')return(await fetch(api+'/book.css')).text();
   if(['image_warnings','list_recovery'].includes(cmd))return [];
   if(cmd==='list_project_images')return {files:[],skipped:0};if(cmd==='current_image_folder')return null;
   if(['preview','colophon_preview'].includes(cmd)){const r=await fetch(api+(cmd==='preview'?'/api/preview':'/api/colophon'),{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});if(!r.ok)throw Error(await r.text());return r.json();}
   if(cmd==='save_file'){saved=JSON.parse(Buffer.from(args.data).toString());return true;}
   return true;
  });
  await p.addInitScript(()=>window.__TAURI__={core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
  await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');
  const original={format:'soraepub-project',version:4,title:'元の本',creator:'著者',identifier:'urn:test:accessibility',source:'山《やま》の本文。',writing_mode:'vertical_rl',assets:[],metadata:{rights:'元の権利'}};
  await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.ready;await w.open({name:'test.sora',project});},original);
  const input=()=>p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input();});
  const open=async()=>{await p.locator('#book-edit').click();await p.getByRole('tab',{name:'アクセシビリティ',exact:true}).click();};
  await open();assert.equal(await p.locator('.accessibility-pane input:checked').count(),0);assert.equal(await p.locator('[name=accessibility-summary]').inputValue(),'');await fill(p);await p.getByRole('button',{name:'戻る',exact:true}).click();assert.equal((await input()).metadata.accessibility,undefined);
  await open();await fill(p);await p.locator('[name=accessibility-hazards][value=none]').check();await p.getByRole('button',{name:'決定',exact:true}).click();assert.match(await p.locator('#metadata-dialog [role=alert]').innerText(),/併記/);await p.locator('[name=accessibility-hazards][value=none]').uncheck();await p.screenshot({path:out+'/desktop-dialog.png'});await p.getByRole('button',{name:'決定',exact:true}).click();
  assert.deepEqual((await input()).metadata.accessibility,expected);assert.equal((await input()).metadata.rights,original.metadata.rights);assert.equal((await input()).source,original.source);
  await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save();});assert.deepEqual(saved.metadata.accessibility,expected);
  saved.version=6;await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'saved.sora',project});},saved);assert.deepEqual((await input()).metadata.accessibility,expected);
  const invalid=structuredClone(saved);invalid.source='置き換えてはいけない本文';invalid.metadata.accessibility.hazards=['sound','noSoundHazard'];await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'invalid.sora',project});},invalid);assert.equal((await input()).source,original.source);assert.deepEqual((await input()).metadata.accessibility,expected);
  await open();assert.equal(await p.locator('[name=accessibility-summary]').inputValue(),expected.summary);await p.getByRole('button',{name:'戻る',exact:true}).click();
  await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'new'})));await p.waitForFunction(async()=>{const {workspace:w}=await import('/app.js');return w.input().source==='';});assert.equal((await input()).metadata.accessibility,undefined);assert.deepEqual(errors,[]);
  // ブラウザ版：制作JSONを実際にダウンロードし、再読み込みする。
  const b=await browser.newPage();const browserErrors=[];b.on('pageerror',e=>browserErrors.push(e.message));b.on('dialog',d=>d.accept());await b.goto(api);await b.locator('#source').fill(original.source);await b.locator('#metadataButton').click();await b.getByText('アクセシビリティ書誌（任意）',{exact:true}).click();assert.equal(await b.locator('.accessibility-pane input:checked').count(),0);await fill(b);await b.locator('#applyAccessibility').click();await b.getByRole('button',{name:'書誌情報を閉じる'}).click();
  async function download(){const event=b.waitForEvent('download');await b.locator('#save').click();const file=await event;return JSON.parse(fs.readFileSync(await file.path(),'utf8'));}
  const project=await download();assert.equal(project.version,6);assert.deepEqual(project.metadata.accessibility,expected);
  project.metadata.rights='元の権利';project.publisher='元の出版者';
  await b.locator('#openProject').setInputFiles({name:'saved.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(project))});await b.waitForFunction(()=>document.getElementById('status').textContent==='プレビュー更新済み');
  await b.locator('#metadataButton').click();assert.equal(await b.locator('[name=accessibility-summary]').inputValue(),expected.summary);await b.locator('.accessibility-pane input:checked').evaluateAll(items=>items.forEach(c=>c.checked=false));await b.locator('[name=accessibility-sufficient_modes]').fill('');await b.locator('[name=accessibility-summary]').fill('');await b.locator('#applyAccessibility').click();await b.getByRole('button',{name:'書誌情報を閉じる'}).click();
  const cleared=await download();assert.equal(cleared.version,1);assert.equal(cleared.metadata.accessibility,undefined);assert.equal(cleared.metadata.rights,'元の権利');assert.equal(cleared.publisher,'元の出版者');assert.equal(cleared.source,original.source);assert.deepEqual(browserErrors,[]);
  fs.writeFileSync(out+'/browser-results.json',JSON.stringify({desktop:'pass',browser:'pass',checks:['初期未設定','取消','矛盾拒否','5項目保存','世代6再開','原稿と既存書誌保持','新しい本で解除','JSON保存と再読込','未設定へ復帰']},null,2));
  console.log('専用版・ブラウザ版のアクセシビリティ書誌回帰試験：成功');
 }finally{await browser.close();server.close();}
})().catch(e=>{console.error(e);server.close();process.exitCode=1;});
