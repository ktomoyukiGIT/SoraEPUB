// 明示リストの挿入/Undo・縦横の折り返し・番号/空行・元行・保存再開を実Rustで確認。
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
 await p.goto(`http://127.0.0.1:${server.address().port}/`);await p.waitForSelector('.cm-content');await p.locator('#pv-auto').uncheck();await p.locator('#palette-list summary').filter({hasText:'表',exact:true}).click();
 const body='項目\t説明\n親《おや》😀\t'+('LongTextWithoutSpaces'.repeat(12))+'［＃太字］説明［＃太字終わり］※［＃画像外字（g.gif）：印］［＃注参照：n］［＃参照（d）：戻る］\n\t';
 const raw='前\n'+body+'\n後\n［＃参照先：d］\n末尾\n［＃ここから文末注：n］\n注本文\n［＃ここで文末注終わり］';
 const gif=[...Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==','base64')];
 const project={format:'soraepub-project',version:4,title:'表組み試験',creator:'',identifier:'urn:test:tables',writing_mode:'vertical_rl',source:raw,assets:[{path:'g.gif',media_type:'image/gif',data:gif}]};
 const text=()=>p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input().source});
 const load=async()=>p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'試験.sora',project});const from=project.source.indexOf('項目');w.editor.dispatch({selection:{anchor:from,head:project.source.indexOf('\n後')}})},project);
 fs.mkdirSync(root+'/target/table-validation',{recursive:true});
 for(const header of [true,false]){
  await load();await p.locator('[data-annotation=table]').click();assert.equal(await p.locator('#table-data').inputValue(),body);await p.locator('#table-header').setChecked(header);
  await p.locator('#table-data').fill('甲\t乙\n丙');assert.ok(await p.locator('#table-dialog button[type=submit]').isDisabled());await p.locator('#table-data').fill(body);await p.locator('#table-dialog button[type=submit]').click();
  const expected=raw.replace(body,`［＃ここから表${header?'、先頭行は見出し':''}］\n${body}\n［＃ここで表終わり］`);assert.equal(await text(),expected);
  await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'})));assert.equal(await text(),raw);await p.evaluate(()=>window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'})));assert.equal(await text(),expected);
  for(const mode of ['vertical_rl','horizontal_tb']){
   await p.locator('#mode').selectOption(mode);await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.check();w.showPage(0)});await p.waitForFunction(()=>{const d=document.querySelector('#preview').contentDocument;return d?.querySelector('table.sora-table')&&d.__sourceClickReady&&[...d.images].every(i=>i.complete&&i.naturalWidth)});
   const frame=p.frameLocator('#preview');assert.equal(await p.locator('#problems-body tr').count(),0);assert.equal(await frame.locator('.sora-table tr').count(),3);assert.equal(await frame.locator('.sora-table th[scope=col]').count(),header?2:0);assert.equal(await frame.locator('.sora-table td,.sora-table th').count(),6);
   for(const width of [320,700])for(const size of [16,24,32]){
    const measured=await p.evaluate(({width,size})=>{const f=document.querySelector('#preview');f.style.width=width+'px';const d=f.contentDocument;d.body.style.fontSize=size+'px';const table=d.querySelector('.table-block'),cell=d.querySelector('.sora-table tr:nth-child(1) td:last-child')||d.querySelector('.sora-table tbody td:last-child');const all=[...d.querySelectorAll('.sora-table td,.sora-table th')],r=table.getBoundingClientRect();return {width,size,actualWidth:f.contentWindow.innerWidth,table:{x:r.x,y:r.y,width:r.width,height:r.height},writing:getComputedStyle(table).writingMode,indent:getComputedStyle(all[0].querySelector('p')).textIndent,cells:all.map(e=>{const r=e.getBoundingClientRect();return {width:r.width,height:r.height,scroll:e.scrollWidth,client:e.clientWidth}})}},{width,size});
    assert.equal(measured.writing,'horizontal-tb');assert.equal(measured.indent,'0px');assert.ok(measured.table.width<=measured.actualWidth-20,JSON.stringify(measured));assert.ok(measured.cells.every(c=>c.scroll<=c.client+2),JSON.stringify(measured));geometry.push({header,mode,...measured});
   }
   await p.evaluate(()=>{const f=document.querySelector('#preview');f.style.width='';f.contentDocument.body.style.fontSize='16px'});
   await frame.locator('.sora-table tr').nth(1).locator('p').first().click();const cursor=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.selection.main.head});assert.ok(cursor>=expected.indexOf('親')&&cursor<=expected.indexOf('親')+8,'表セルの元位置 '+cursor);
   await frame.locator('.sora-table tr').nth(2).locator('p').nth(1).click();assert.equal(await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.editor.state.selection.main.head}),expected.indexOf('\n\t\n')+2);
   const payload=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.input()});fs.writeFileSync(root+'/target/table-validation/input.json',JSON.stringify(payload));const response=await fetch(api+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});assert.ok(response.ok);fs.writeFileSync(root+`/target/table-validation/${header?'header':'plain'}-${mode}.epub`,Buffer.from(await response.arrayBuffer()));await p.screenshot({path:root+`/target/table-validation/${header?'header':'plain'}-${mode}.png`});
  }
  await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');await w.save()});assert.equal(saved.source,expected);saved.version=4;await p.evaluate(async project=>{const {workspace:w}=await import('/app.js');await w.open({name:'再開.sora',project})},saved);assert.equal(await text(),expected);
 }
 // 前の章の末尾に表の断片を残さず、次章が表から始まる場合も一体で移す。
 const chapterSource='前章\n［＃章：二］\n［＃ここから表、先頭行は見出し］\n見出しA\t見出しB\n甲\t乙\n［＃ここで表終わり］';
 await p.evaluate(async source=>{const {workspace:w}=await import('/app.js');w.load(source);await w.check()},chapterSource);const pages=await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');return w.pages.map(p=>({tables:p.doc.querySelectorAll('table').length,text:p.doc.body.textContent,rows:p.doc.querySelectorAll('.sora-table tr').length}))});assert.equal(pages.filter(p=>p.tables).length,1);assert.equal(pages.find(p=>p.tables).rows,2);assert.ok(!pages.find(p=>p.text.includes('前章')).tables,JSON.stringify(pages));
 await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.load('そのままの本文');w.editor.dispatch({selection:{anchor:2}})});await p.locator('[data-annotation=table]').click();await p.locator('#table-data').fill('甲乙');await p.locator('#table-data').evaluate(e=>e.setSelectionRange(1,1));await p.locator('#table-data').press('Tab');assert.equal(await p.locator('#table-data').inputValue(),'甲\t乙');await p.locator('#table-dialog button').filter({hasText:'戻る'}).click();assert.equal(await text(),'そのままの本文');
 await p.locator('[data-annotation=table]').click();await p.evaluate(async()=>{const {workspace:w}=await import('/app.js');w.editor.dispatch({changes:{from:0,insert:'追加'}})});await p.locator('#table-dialog button[type=submit]').click();assert.equal(await text(),'追加そのままの本文');assert.match(await p.locator('#status-msg').textContent(),/原稿が変わりました/);
 fs.writeFileSync(root+'/target/table-validation/geometry.json',JSON.stringify(geometry,null,2));assert.deepEqual(errors,[]);console.log('表：見出し有無/矩形/空セル・入力/Undo/Redo/取消/原稿変更・縦横/狭幅/3文字サイズ・元位置・章境界・保存再開・EPUBを確認');
}finally{await browser.close();server.close()}})().catch(e=>{console.error(e);server.close();process.exitCode=1});
