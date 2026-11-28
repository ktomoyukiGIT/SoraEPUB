// Chrome上の模擬Tauriで保存状態遷移を試験。実Tauriの試験はdesktop/smoke.mjsで別に行う。
const assert=require('node:assert/strict'),path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1500,height:1000}});const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>{
   window.__nativeCalls=[];window.__saveResult=false;window.__openResult=null;window.__confirm=false;
   window.__TAURI__={window:{getCurrentWindow:()=>({onCloseRequested:async handler=>{window.__closeHandler=handler;}})},core:{invoke:async(command,args)=>{
    window.__nativeCalls.push({command,args});
    if(['document_title','publish_preview','accept_project','reset_save_path'].includes(command))return true;
    if(command==='book_css')return (await fetch('/book.css')).text();
    if(command==='preview'){const r=await fetch('/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)});const data=await r.json();data.xhtml=data.xhtml.replace('href="/book.css"','href="../styles/book.css"');return data;}
    if(command==='save_file'){if(window.__saveResult==='error')throw new Error('試験用の保存失敗');if(window.__saveResult==='pending')return new Promise(resolve=>{window.__completeSave=resolve;});return window.__saveResult;}
    if(command==='confirm_discard'||command==='confirm_replace')return window.__confirm;
    if(command==='exit_confirmed')return true;
    if(command==='open_file')return window.__openResult;
    throw new Error('未対応試験呼出: '+command);
   }}};
  });
  await page.goto(base);await page.waitForFunction(()=>document.querySelector('#runtimeLabel').textContent==='デスクトップ試作');
  const source='青空《あおぞら》［＃「青空」は中見出し］';await page.locator('#source').fill(source);
  await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.querySelector('rt'));
  await page.locator('#save').click();await page.waitForFunction(()=>document.querySelector('#status').textContent==='保存をキャンセルしました');
  await page.waitForTimeout(20);await page.evaluate(async()=>{window.__nativeCalls=[];await window.__closeHandler({preventDefault(){}});});
  assert.deepEqual(await page.evaluate(()=>__nativeCalls.map(c=>c.command).filter(c=>!['document_title','publish_preview'].includes(c))),['confirm_discard']);
  await page.evaluate(()=>{__saveResult=true;});await page.locator('#save').click();await page.waitForFunction(()=>document.querySelector('#status').textContent==='制作データを保存しました');
  await page.waitForTimeout(20);await page.evaluate(async()=>{window.__nativeCalls=[];await window.__closeHandler({preventDefault(){}});});
  assert.deepEqual(await page.evaluate(()=>__nativeCalls.map(c=>c.command).filter(c=>!['document_title','publish_preview'].includes(c))),['exit_confirmed']);
  await page.locator('#source').fill('保存失敗の本文');await page.evaluate(()=>{__saveResult='error';});await page.locator('#save').click();await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('保存エラー: 試験用の保存失敗'));
  await page.waitForTimeout(20);await page.evaluate(async()=>{window.__nativeCalls=[];await window.__closeHandler({preventDefault(){}});});assert.deepEqual(await page.evaluate(()=>__nativeCalls.map(c=>c.command).filter(c=>!['document_title','publish_preview'].includes(c))),['confirm_discard']);
  await page.locator('#source').fill('保存中の本文');await page.evaluate(()=>{__saveResult='pending';__completeSave=null;});await page.locator('#save').click();await page.waitForFunction(()=>typeof __completeSave==='function');
  await page.locator('#source').fill('保存中の本文変更');await page.evaluate(()=>__completeSave(true));await page.waitForFunction(()=>document.querySelector('#status').textContent==='保存後に編集された変更があります');
  const saved=await page.evaluate(()=>JSON.parse(new TextDecoder().decode(new Uint8Array(__nativeCalls.filter(c=>c.command==='save_file').at(-1).args.data))));assert.equal(saved.source,'保存中の本文');assert.equal(saved.version,1);
  await page.waitForTimeout(20);await page.evaluate(async()=>{window.__nativeCalls=[];await window.__closeHandler({preventDefault(){}});});assert.deepEqual(await page.evaluate(()=>__nativeCalls.map(c=>c.command).filter(c=>!['document_title','publish_preview'].includes(c))),['confirm_discard']);
  await page.locator('#openProjectButton').click();assert.equal(await page.locator('#source').inputValue(),'保存中の本文変更');
  await page.evaluate(()=>{__openResult={name:'text.txt',data:Array.from(new TextEncoder().encode('置換しない本文'))};});await page.locator('#openText').dispatchEvent('click');assert.equal(await page.locator('#source').inputValue(),'保存中の本文変更');
  assert.deepEqual(errors,[]);console.log('専用保存UI試験成功（模擬invoke）: 保存成功/取消/失敗・保存中編集・未保存終了/置換の保持・制作データversion1');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
