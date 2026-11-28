const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1600,height:1100}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto((process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317')+'/');
  const manifest=fs.readFileSync(path.join(__dirname,'../crates/soraepub-core/Cargo.toml'),'utf8');
  assert.equal(await page.locator('#appVersion').innerText(),manifest.match(/^version\s*=\s*"([^"]+)"/m)[1]);
  const source='序《じょ》［＃「序」は同行大見出し］　ここから同じ段落で本文が続きます。\n窓の見出し題［＃「窓の見出し題」は窓中見出し］　'+ '見出しの後にも本文が続き、窓の周囲に回り込みます。'.repeat(12)+'\n［＃同行小見出し］小さい題［＃同行小見出し終わり］　続きの本文。';
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);await page.locator('#source').fill(source);
   await page.waitForFunction(mode=>{const body=document.querySelector('#preview').contentDocument?.body;return body?.classList.contains(mode)&&body.querySelectorAll('[role="heading"]').length===3;},mode==='vertical_rl'?'vertical-rl':'horizontal-tb');
   assert.equal(await page.locator('#pageCount').innerText(),'/ 1ページ');
   const info=await page.locator('#preview').contentFrame().locator('.window-heading').evaluate(el=>({float:getComputedStyle(el).float,width:el.getBoundingClientRect().width,height:el.getBoundingClientRect().height,parent:el.parentElement.tagName,text:el.parentElement.textContent,font:parseFloat(getComputedStyle(el).fontSize)}));
   assert.ok((mode==='vertical_rl'?info.width:info.height)>=info.font*2.3);assert.equal(info.parent,'P');assert.ok(info.float!=='none');assert.ok(info.width>0&&info.height>0);assert.ok(info.text.includes('見出しの後にも本文が続き'));
   await page.screenshot({path:path.join(__dirname,`../target/inline-headings-${mode}.png`)});
  }
  await page.locator('#preview').contentFrame().locator('.run-in-heading').first().click();
  assert.ok((await page.locator('#source').evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd))).startsWith('序《じょ》'));
  assert.deepEqual(errors,[]);console.log('同行・窓見出しブラウザ試験成功: 縦横の表示・本文保持・ルビ・float・原稿移動・版番号表示');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
