const assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1500,height:1100}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));await page.goto((process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317')+'/');
  const source='猫12\n犬34\n😀56';await page.locator('#source').fill(source);
  await page.locator('#searchButton').click();await page.locator('#useRegex').check();
  await page.locator('#findText').fill('^(?<name>.+?)(\\d+)$');
  assert.equal(await page.locator('#searchStatus').innerText(),'3件の一致');
  await page.locator('#replaceText').fill('$2:$<name>\\n');await page.locator('#replaceAll').click();
  assert.equal(await page.locator('#source').inputValue(),'12:猫\n\n34:犬\n\n56:😀\n');
  await page.locator('#undo').click();assert.equal(await page.locator('#source').inputValue(),source);
  await page.locator('#replaceText').fill('$<name>=$2');await page.locator('#replaceOne').click();
  assert.ok((await page.locator('#source').inputValue()).includes('猫=12'));
  await page.locator('#findText').fill('[');assert.ok((await page.locator('#searchStatus').innerText()).startsWith('正規表現が不正です:'));
  assert.equal(await page.locator('#replaceAll').isDisabled(),true);
  await page.locator('#source').fill('猫\n犬');assert.equal(await page.locator('#source').inputValue(),'猫\n犬');
  await page.locator('#findText').fill('^');
  await page.locator('#source').evaluate(t=>t.setSelectionRange(0,0));
  await page.locator('#findNext').click();const first=await page.locator('#source').evaluate(t=>t.selectionStart);
  await page.locator('#findNext').click();const second=await page.locator('#source').evaluate(t=>t.selectionStart);
  assert.equal(first,0);assert.equal(second,2);
  await page.locator('#useRegex').uncheck();await page.locator('#findText').fill('a+b');
  await page.locator('#source').fill('a+b aab');assert.equal(await page.locator('#searchStatus').innerText(),'1件の一致');
  await page.locator('#replaceText').fill('$1');await page.locator('#replaceAll').click();
  assert.equal(await page.locator('#source').inputValue(),'$1 aab');
  assert.deepEqual(errors,[]);console.log('正規表現ブラウザ試験成功: 名前付きキャプチャ・一括/単一置換・Undo・不正式からの復帰・ゼロ幅の次検索・通常検索互換');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
