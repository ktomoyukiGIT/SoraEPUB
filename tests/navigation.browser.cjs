const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1500,height:1000}}),errors=[];page.on('pageerror',e=>errors.push(e.message));await page.goto(base);
  const source=fs.readFileSync(path.join(__dirname,'fixtures/navigation_ruby.txt'),'utf8');assert.ok(!source.includes('｜'));
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
   await page.locator('#source').fill(source);assert.deepEqual((await (await response).json()).diagnostics,[]);
   await page.waitForFunction(cls=>document.querySelector('#preview').contentDocument?.body?.classList.contains(cls)&&document.querySelector('#pageCount').textContent==='/ 4ページ',mode.replaceAll('_','-'));
   await page.locator('#outlinePanel').evaluate(e=>{e.open=true;});
   assert.equal(await page.locator('#outlineCount').innerText(),'（11件）');
   assert.deepEqual(await page.locator('#outline button').allTextContents(),['青空','第一章','第一節','同名','同名','山川','窓','かな','記録','第二章','letter']);
   for(const [label,which,expected,line] of [['同名',1,'同名［＃「同名」は中見出し］',6],['山川',0,'［＃同行中見出し］山《やま》川《かわ》',7],['かな',0,'［＃中見出し］かな《カナ》',10],['letter',0,'letter《レター》',14]]){
    await page.locator('#outline button').filter({hasText:new RegExp('^'+label+'$')}).nth(which).click();
    const offset=source.split('\n').slice(0,line).join('\n').length+1;
    await page.waitForFunction(offset=>document.querySelector('#source').selectionStart===offset,offset);
    await page.waitForFunction(line=>document.querySelector('#preview').contentDocument?.querySelector(`[data-source-line="${line}"]`),line);
    assert.ok((await page.locator('#source').evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd))).startsWith(expected));
   }
   await page.locator('#outline button').filter({hasText:/^青空$/}).click();
   await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('あおぞら'));
   assert.deepEqual(await page.locator('#preview').contentFrame().locator('rt').allTextContents(),['あおぞら','やま','かわ']);
   await page.screenshot({path:path.join(__dirname,`../target/navigation-${mode}.png`)});
   assert.equal(await page.locator('#source').inputValue(),source);
  }
  assert.deepEqual(errors,[]);console.log('目次/ルビブラウザ成功: 縦横・章節/中見出し11項目・同名の別行・4ページ移動・縦棒なしルビ・原稿保持');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
