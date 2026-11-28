// 文章中の横組みの文字中心と段落字下げの継承を専用Chromeで検証する。
// SORAEPUB_TEST_BASE=... PLAYWRIGHT_MODULE=... node tests/horizontal.browser.cjs
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1600,height:1100}}),errors=[],report=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.goto(base);
  const version=fs.readFileSync(path.join(__dirname,'../crates/soraepub-core/Cargo.toml'),'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1];
  assert.equal(await page.locator('#appVersion').innerText(),version);
  const source=[
   '本文前［＃横組み］ABC 123［＃横組み終わり］本文後。',
   '本文前スハフ［＃「スハフ」は横組み］本文後。',
   '本文前［＃ここから横組み］2026-11-10［＃ここで横組み終わり］本文後。',
   '［＃３字下げ］本文前［＃横組み］日本語ABC［＃横組み終わり］本文後。',
   '［＃ここから２字下げ、折り返して３字下げ、地から１字上げ］',
   '本文前［＃横組み］A+B=123［＃横組み終わり］本文後。',
   '［＃ここで字下げ終わり］',
   '本文前［＃横組み］〔E\'tude〕［＃横組み終わり］本文後。',
   '［＃ここから横組み］',
   '本文前［＃横組み］ABC123［＃横組み終わり］本文後。',
   '［＃ここで横組み終わり］',
  ].join('\n');
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
   await page.locator('#source').fill(source);
   assert.deepEqual((await (await response).json()).diagnostics,[]);
   await page.waitForFunction(cls=>{const b=document.querySelector('#preview').contentDocument?.body;return b?.classList.contains(cls)&&b.querySelectorAll('.inline-horizontal').length===7;},mode.replaceAll('_','-'));
   for(const font of ['serif','sans-serif'])for(const size of [16,24,32]){
    const values=await page.locator('#preview').contentFrame().locator('body').evaluate((body,{font,size})=>{
     body.style.fontFamily=font;body.style.fontSize=size+'px';
     return [...body.querySelectorAll('.inline-horizontal')].map(w=>{
      const p=w.closest('p'),r=document.createRange();r.setStart(p.firstChild,2);r.setEnd(p.firstChild,3);
      const a=r.getBoundingClientRect();r.selectNodeContents(w);const text=r.getBoundingClientRect(),box=w.getBoundingClientRect();
      const vertical=getComputedStyle(p).writingMode.startsWith('vertical');
      return {text:w.textContent,delta:vertical?text.x+text.width/2-a.x-a.width/2:text.y+text.height/2-a.y-a.height/2,
       indent:getComputedStyle(w).textIndent,paragraphIndent:getComputedStyle(p).textIndent,
       gap:box.width-text.width,writingMode:getComputedStyle(w).writingMode};
     });
    },{font,size});
    assert.equal(values.length,7);
    for(const value of values){
     assert.equal(value.indent,'0px',JSON.stringify({mode,font,size,...value}));
     assert.equal(value.writingMode,'horizontal-tb');
     assert.ok(Math.abs(value.delta)<=1,JSON.stringify({mode,font,size,...value}));
     assert.ok(Math.abs(value.gap)<=1,JSON.stringify({mode,font,size,...value}));
    }
    assert.ok(values.some(v=>v.paragraphIndent!=='0px'),'段落の字下げは維持する');
    assert.ok(values.some(v=>v.text==='Étude'),'アクセントとの併用を維持する');
    report.push({mode,font,size,maxDelta:Math.max(...values.map(v=>Math.abs(v.delta))),values});
   }
   assert.equal(await page.locator('#source').inputValue(),source);
   await page.screenshot({path:path.join(__dirname,`../target/horizontal-centered-${mode}.png`)});
  }
  assert.deepEqual(errors,[]);
  fs.writeFileSync(path.join(__dirname,'../target/horizontal-browser.json'),JSON.stringify({version,report},null,2));
  console.log(JSON.stringify({version,centers:report.map(({values,...r})=>r)}));
  console.log('行内横組みブラウザ試験成功: 縦横・2書体・3文字サイズ・7例の文字中心、段落字下げの維持、原稿保持');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
