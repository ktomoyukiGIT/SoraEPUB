// 実Rustの出力で、見出し内の配置と割り注を縦横・書体・文字サイズで確認する。
const assert=require('node:assert/strict'),fs=require('node:fs');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4318';
(async()=>{const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});try{
 const page=await browser.newPage({viewport:{width:1600,height:1000}}),css=(await (await fetch(base+'/book.css')).text()).split('html:not([data-version-in-header])::before')[0];
 const render=async(source,mode,size=16,font='serif')=>{const response=await fetch(base+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({title:'注記試験',identifier:'urn:test:nested',source,writing_mode:mode})});assert.ok(response.ok);const result=await response.json();assert.deepEqual(result.diagnostics,[],source);await page.setContent(result.xhtml.replace(/<link[^>]*stylesheet[^>]*\/>/,`<style>${css} body{font-size:${size}px;font-family:${font};padding:32px}body.vertical-rl{height:800px}</style>`));await page.evaluate(()=>document.fonts.ready);return result};
 const supplied=fs.readFileSync('tests/fixtures/warichu_user_case.txt','utf8').trimEnd();const automatic=supplied.replace('［＃改行］','').trimStart();
 const heading=()=>page.locator('h3').evaluate(h=>{const r=document.createRange();r.selectNodeContents(h);const q=r.getBoundingClientRect();return {x:q.x,y:q.y,indent:parseFloat(getComputedStyle(h).textIndent)}});
 let geometry=0,centers=0;
 for(const mode of ['vertical_rl','horizontal_tb'])for(const font of ['serif','sans-serif'])for(const size of [12,16,24]){
  await render('序［＃中見出し］',mode,size,font);const plain=await heading();
  for(const source of ['［＃中見出し］［＃４字下げ］序［＃中見出し終わり］','［＃４字下げ］［＃中見出し］序［＃中見出し終わり］','［＃ここから中見出し］\n［＃４字下げ］序\n［＃ここで中見出し終わり］']){
   await render(source,mode,size,font);const moved=await heading(),delta=mode==='vertical_rl'?moved.y-plain.y:moved.x-plain.x;assert.ok(Math.abs(delta-4*size)<1,JSON.stringify({mode,font,size,delta,source}));assert.equal(await page.locator('h3').innerText(),'序');geometry++;
  }
  const source='本文前［＃割り注］これは注釈です。続きの説明です。［＃割り注終わり］本文後。\n本文前［＃割り注］短い［＃改行］こちらは指定した二行目です［＃割り注終わり］本文後。\n'+supplied+'\n'+automatic;await render(source,mode,size,font);
  assert.deepEqual(await page.locator('.warichu-line').allTextContents(),['これは注釈です。','続きの説明です。','短い','こちらは指定した二行目です','本書および続刊','の『見本作品』','本書および続刊','の『見本作品』']);
  const userRows=await page.locator('.warichu').last().locator('.warichu-line').evaluateAll(rows=>rows.map(row=>{const r=row.getBoundingClientRect(),font=parseFloat(getComputedStyle(row).fontSize),vertical=getComputedStyle(row).writingMode.startsWith('vertical');return {inline:vertical?r.height:r.width,block:vertical?r.width:r.height,font}}));for(const row of userRows){assert.ok(row.inline>=6*row.font);assert.ok(row.block<=2*row.font);}
  const values=await page.locator('.warichu').evaluateAll(elements=>elements.map(w=>{const range=document.createRange();range.setStart(w.closest('p').firstChild,1);range.setEnd(w.closest('p').firstChild,2);const a=range.getBoundingClientRect(),b=w.querySelector('.warichu-content').getBoundingClientRect();return getComputedStyle(w).writingMode.startsWith('vertical')?b.x+b.width/2-a.x-a.width/2:b.y+b.height/2-a.y-a.height/2}));for(const delta of values){assert.ok(Math.abs(delta)<=1,JSON.stringify({mode,font,size,delta}));centers++;}
 }
 const cases=[
  '［＃中見出し］［＃7字下げ、折り返して2字下げ］見出し［＃中見出し終わり］',
  '［＃中見出し］［＃4字下げ、折り返して1字下げ、地から3字上げ、13字詰め］見出し［＃中見出し終わり］',
  '［＃中見出し］［＃7字下げ、折り返して2字下げ］［＃１３字詰め］見出し［＃中見出し終わり］',
  '［＃中見出し］［＃４字下げ］［＃１３字詰め］｜序章《じょしょう》［＃中見出し終わり］',
  '［＃ここから罫囲み］\n［＃中見出し］［＃４字下げ］［＃太字］序［＃太字終わり］［＃中見出し終わり］\n［＃ここで罫囲み終わり］',
  '［＃１３字詰め］本文の字詰め',
  '［＃中見出し］［＃地付き揃え、13字詰め］序［＃中見出し終わり］',
 ];
 for(const mode of ['vertical_rl','horizontal_tb'])for(let i=0;i<cases.length;i++){await render(cases[i],mode);assert.equal(await page.locator('body').innerText().then(t=>t.includes('［＃')),false);if(i<3)assert.notEqual((await heading()).indent,0);}
 for(const mode of ['vertical_rl','horizontal_tb']){const source=cases.join('\n')+'\n本文前［＃割り注］これは注釈です。続きの説明です。［＃割り注終わり］本文後。\n本文前［＃割り注］［＃太字］短い［＃太字終わり］［＃改行］｜青空《あおぞら》の長い説明文［＃割り注終わり］本文後。\n'+supplied+'\n'+automatic;const response=await fetch(base+'/api/export',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({title:'入れ子と割り注',identifier:'urn:test:nested',source,writing_mode:mode})});assert.ok(response.ok);fs.writeFileSync(`target/nested-annotations-${mode}.epub`,Buffer.from(await response.arrayBuffer()));await render(source,mode);await page.screenshot({path:`target/nested-annotations-${mode}.png`});}
 console.log(`見出しの4字下げ${geometry}条件・割り注の2行/中心${centers}条件・関連入れ子14例・縦横EPUBを確認`);
 }finally{await browser.close()}})().catch(e=>{console.error(e);process.exitCode=1});
