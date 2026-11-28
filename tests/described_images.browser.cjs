// described_images_api.pyで生成した制作データを専用ブラウザへ読み込み、画像とキャプションを検証する。
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});
 try{
  const page=await browser.newPage({viewport:{width:1600,height:1100}}),errors=[],report=[];
  page.on('pageerror',e=>errors.push(e.message));page.on('dialog',d=>d.accept());await page.goto(base);
  const version=fs.readFileSync(path.join(__dirname,'../crates/soraepub-core/Cargo.toml'),'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1];assert.equal(await page.locator('#appVersion').innerText(),version);
  const project=JSON.parse(fs.readFileSync(path.join(__dirname,'../target/described-images-project.json')));
  let response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===project.source);
  await page.locator('#openProject').setInputFiles({name:'test.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(project))});
  assert.deepEqual((await (await response).json()).diagnostics,[]);
  const jump=async n=>{await page.locator('#pageNumber').fill(String(n+1));await page.locator('#pageNumber').dispatchEvent('change');await page.waitForFunction(n=>{const d=document.querySelector('#preview').contentDocument;return d?.body?.dataset.previewPageIndex===String(n)&&[...d.images].every(i=>i.complete&&i.naturalWidth)},n)};
  for(const mode of ['vertical_rl','horizontal_tb']){
   if(await page.locator('#mode').inputValue()!==mode){response=page.waitForResponse(r=>r.url()===base+'/api/preview');await page.locator('#mode').selectOption(mode);await response;}
   await jump(3);
   await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.querySelectorAll('p.caption').length===2);
   assert.equal(await page.locator('#pageCount').innerText(),'/ 6ページ');
   const frame=page.locator('#preview').contentFrame();
   assert.deepEqual(await frame.locator('p.caption').evaluateAll(es=>es.map(e=>Number(e.dataset.sourceLine))),[4,5]);
   assert.equal(await page.locator('#assetCount').innerText(),'（3枚）');
   for(const font of ['serif','sans-serif'])for(const size of [16,24,32]){
    const values=await frame.locator('body').evaluate((body,{font,size})=>{
     body.style.fontFamily=font;body.style.fontSize=size+'px';
     const captions=[...body.querySelectorAll('p.caption')];
     return {captions:captions.map(e=>({mode:getComputedStyle(e).writingMode,indent:getComputedStyle(e).textIndent,font:parseFloat(getComputedStyle(e).fontSize),text:e.textContent,below:!e.previousElementSibling?.matches('figure')||e.getBoundingClientRect().top>=e.previousElementSibling.getBoundingClientRect().bottom-.5})),images:[...body.querySelectorAll('figure img')].map(e=>({natural:[e.naturalWidth,e.naturalHeight],rect:[e.getBoundingClientRect().width,e.getBoundingClientRect().height]})),overlap:captions.some(e=>[...body.querySelectorAll('figure')].some(f=>{const a=e.getBoundingClientRect(),b=f.getBoundingClientRect();return Math.min(a.right,b.right)-Math.max(a.left,b.left)>1&&Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top)>1;}))};
    },{font,size});
    assert.equal(values.overlap,false);
    for(const c of values.captions){assert.equal(c.mode,'horizontal-tb');assert.equal(c.indent,'0px');assert.ok(Math.abs(c.font-size*.85)<.01);assert.ok(!c.text.includes('キャプション'));if(mode==='horizontal_tb')assert.equal(c.below,true);}
    assert.deepEqual(values.images.map(i=>i.natural),[[400,260]]);
    for(const i of values.images)assert.ok(Math.abs(i.rect[0]/i.rect[1]-i.natural[0]/i.natural[1])<.02);
    report.push({mode,font,size,...values});
   }
   await frame.locator('p.caption').first().click();assert.equal(await page.locator('#source').evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd)),'円と四角［＃「円と四角」はキャプション］');
   await page.screenshot({path:path.join(__dirname,`../target/described-images-${mode}.png`)});
   await jump(5);await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('次のページ。'));
   assert.equal(await frame.locator('p').getAttribute('data-source-line'),'8');
   await jump(1);assert.deepEqual(await frame.locator('figure img').evaluateAll(es=>es.map(i=>[i.naturalWidth,i.naturalHeight])),[[320,240]]);
   await jump(3);await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.querySelectorAll('p.caption').length===2);
   assert.equal(await page.locator('#source').inputValue(),project.source);
  }
  const layout='［＃ここから２字下げ、折り返して１字下げ、地から１字上げ］\n説明［＃「説明」はキャプション］\n［＃ここで字下げ終わり］';
  response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===layout);
  await page.locator('#source').fill(layout);assert.deepEqual((await (await response).json()).diagnostics,[]);
  await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.querySelector('.paragraph-layout p.caption'));
  assert.equal(await page.locator('#preview').contentFrame().locator('p.caption').evaluate(e=>getComputedStyle(e).textIndent),'0px');
  assert.deepEqual(errors,[]);fs.writeFileSync(path.join(__dirname,'../target/described-images-browser.json'),JSON.stringify({version,report},null,2));
  console.log('説明付き画像/キャプションブラウザ成功: 縦横・2書体・3サイズ・画像実寸/比率・非重複・横組み・原稿行移動・ページ・原稿保持');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
