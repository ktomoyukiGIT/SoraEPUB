// 上部の配信版表示と、旧画面のプレビュー更新による版表示を専用画面で確認する。
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1500,height:1000}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));await page.goto(base);
  const version=(await (await page.request.get(base+'/api/version')).json()).version;
  const source='本文《ほんぶん》。\n［＃改ページ］\n次のページ。';
  for(const width of [1250,1500]){
   await page.setViewportSize({width,height:1000});
   const badge=page.locator('header #appVersion');await badge.waitFor({state:'visible'});assert.equal(await badge.innerText(),version);
   const rect=await badge.boundingBox();assert.ok(rect.x>=0&&rect.y>=0&&rect.x+rect.width<=width&&rect.y+rect.height<=82);
  }
  let response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
  await page.locator('#source').fill(source);assert.equal((await (await response).json()).version,version);
  await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.documentElement.hasAttribute('data-version-in-header'));
  assert.ok(!await page.locator('#preview').contentFrame().locator('html').evaluate(e=>getComputedStyle(e,'::before').content).then(t=>t.includes('SoraEPUB')));
  // A subsequent serving-version response must update the visible header without navigation.
  await page.route('**/api/preview',async route=>{const result=await route.fetch();const json=await result.json();await route.fulfill({response:result,json:{...json,version:'0.6.0-dev.TEST'}});});
  await page.locator('#refresh').click();await page.waitForFunction(()=>document.querySelector('#appVersion').textContent==='0.6.0-dev.TEST');
  assert.equal(await page.locator('#source').inputValue(),source);await page.unroute('**/api/preview');
  await page.locator('#refresh').click();await page.waitForFunction(v=>document.querySelector('#appVersion').textContent===v,version);
  await page.screenshot({path:path.join(__dirname,'../target/version-header.png')});
  // 旧画面の比較は明示した外部資料だけを使用し、非公開Git履歴に依存しない。
  const legacyDir=process.env.SORAEPUB_LEGACY_UI;
  if(legacyDir){
  const legacy=await browser.newPage({viewport:{width:1500,height:1000}});legacy.on('pageerror',e=>errors.push(e.message));
  await legacy.route(base+'/',r=>r.fulfill({contentType:'text/html',body:fs.readFileSync(path.join(legacyDir,'index.html'),'utf8').replaceAll('__SORAEPUB_VERSION__','ancienne-version')}));
  await legacy.route(base+'/app.js',r=>r.fulfill({contentType:'text/javascript',body:fs.readFileSync(path.join(legacyDir,'app.js'),'utf8')}));
  await legacy.goto(base);response=legacy.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
  await legacy.locator('#source').fill(source);await response;
  await legacy.waitForFunction(v=>{const html=document.querySelector('#preview').contentDocument?.documentElement;return html&&getComputedStyle(html,'::before').content.includes('SoraEPUB '+v);},version);
  assert.equal(await legacy.locator('#source').inputValue(),source);assert.equal(await legacy.locator('#appVersion').innerText(),'ancienne-version');
  await legacy.locator('#refresh').click();await legacy.waitForFunction(v=>{const html=document.querySelector('#preview').contentDocument?.documentElement;return html&&getComputedStyle(html,'::before').content.includes('SoraEPUB '+v);},version);
  assert.equal(await legacy.locator('#source').inputValue(),source);await legacy.screenshot({path:path.join(__dirname,'../target/version-legacy.png')});
  }else console.log('旧画面の外部比較は未実施（SORAEPUB_LEGACY_UI未指定）');
  const payload={title:'',creator:'',identifier:'urn:test:version',writing_mode:'vertical_rl',source,assets:[]};
  const exported=await page.request.post(base+'/api/export',{data:payload});assert.equal(exported.status(),200);fs.writeFileSync(path.join(__dirname,'../target/version-test.epub'),await exported.body());
  assert.deepEqual(errors,[]);console.log(`版表示ブラウザ成功: ${version}・上部表示・配信版追随・原稿保持・ページ遷移なし`);
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
