const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1500,height:1000}}),errors=[];page.on('pageerror',e=>errors.push(e.message));await page.goto(base);
  const source=fs.readFileSync(path.join(__dirname,'fixtures/body_end.txt'),'utf8');
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
   await page.locator('#source').fill(source);assert.deepEqual((await (await response).json()).diagnostics,[]);
   await page.waitForFunction(cls=>document.querySelector('#preview').contentDocument?.body?.classList.contains(cls)&&document.querySelector('#pageCount').textContent==='/ 4ページ',mode.replaceAll('_','-'));
   await page.locator('#pageNumber').fill('1');await page.locator('#pageNumber').press('Tab');
   await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('入力：担当者'));
   let frame=page.locator('#preview').contentFrame();
   assert.deepEqual(await frame.locator('[data-source-line]').evaluateAll(es=>es.map(e=>Number(e.dataset.sourceLine))),[0,1,2,3]);
   assert.equal(await frame.locator('.after-text .body-end').count(),1);
   await frame.locator('.after-text p').filter({hasText:'入力：担当者'}).click();
   assert.equal(await page.locator('#source').evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd)),'入力：担当者');
   await page.screenshot({path:path.join(__dirname,`../target/body-end-${mode}.png`)});
   await page.locator('#nextPage').click();await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.querySelector('.illustration-page'));
   assert.equal(await frame.locator('body').evaluate(b=>getComputedStyle(b).writingMode),'horizontal-tb');
   assert.deepEqual(await frame.locator('[data-source-line]').evaluateAll(es=>es.map(e=>Number(e.dataset.sourceLine))),[4,5]);
   await page.locator('#nextPage').click();await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('制作記録の後半。'));
   assert.equal(await frame.locator('.after-text p').getAttribute('data-source-line'),'7');
   await page.locator('#nextPage').click();await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('次の章の記載事項。'));
   assert.equal(await frame.locator('.after-text').count(),1);assert.equal(await frame.locator('.after-text p').getAttribute('data-source-line'),'9');
   await frame.locator('p').click();assert.equal(await page.locator('#source').evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd)),'次の章の記載事項。');
   assert.equal(await page.locator('#source').inputValue(),source);
  }
  assert.deepEqual(errors,[]);console.log('本文終了ブラウザ成功: 縦横・4ページ・境界/画像/章を含む元行対応・記載事項保持・原稿クリック');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
