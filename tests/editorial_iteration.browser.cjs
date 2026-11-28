// 訂正/ママ注記とくの字点の実表示を専用Chromeで検証する。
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
  const source=fs.readFileSync(path.join(__dirname,'fixtures/editorial_iteration.txt'),'utf8');
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
   await page.locator('#source').fill(source);
   const result=await (await response).json();assert.deepEqual(result.diagnostics,[]);
   await page.waitForFunction(cls=>{const b=document.querySelector('#preview').contentDocument?.body;return b?.classList.contains(cls)&&b.querySelectorAll('.iteration-glyph').length===7&&b.querySelectorAll('.notes').length===4;},mode.replaceAll('_','-'));
   for(const font of ['serif','sans-serif'])for(const size of [16,24,32]){
    const result=await page.locator('#preview').contentFrame().locator('body').evaluate((body,{font,size})=>{
     body.style.fontFamily=font;body.style.fontSize=size+'px';
     const marks=[...body.querySelectorAll('.iteration-glyph')].map(g=>{
      const outer=g.parentElement,a=outer.getBoundingClientRect(),p=g.closest('p'),walker=document.createTreeWalker(p,NodeFilter.SHOW_TEXT);let node,base;
      while((node=walker.nextNode()))if(node.textContent&&!node.parentElement.closest('.iteration-mark,.notes,rt')&&(node.compareDocumentPosition(outer)&Node.DOCUMENT_POSITION_FOLLOWING))base=node;
      if(!base)throw Error('前の本文文字が見つからない');
      const r=document.createRange(),last=[...base.textContent].at(-1);r.setStart(base,base.length-last.length);r.setEnd(base,base.length);const b=r.getBoundingClientRect();
      const vertical=getComputedStyle(p).writingMode.startsWith('vertical');
      const halves=[0,1].map(i=>{r.setStart(g.firstChild,i);r.setEnd(g.firstChild,i+1);const v=r.getBoundingClientRect();return {x:v.x+v.width/2,y:v.y,height:v.height};});
      return {text:g.textContent,delta:vertical?a.x+a.width/2-b.x-b.width/2:a.y+a.height/2-b.y-b.height/2,
       height:g.getBoundingClientRect().height,writing:getComputedStyle(g).writingMode,halves};
     });
     const notes=[...body.querySelectorAll('.notes')].map(n=>({text:n.textContent,size:parseFloat(getComputedStyle(n).fontSize)}));
     return {marks,notes,readings:[...body.querySelectorAll('rt')].map(n=>n.textContent)};
    },{font,size});
    assert.equal(result.marks.length,7);assert.equal(result.notes.length,4);
    assert.deepEqual(result.readings,['ママ','ざる','ゆう','わくわく']);
    for(const n of result.notes){assert.ok(n.text.startsWith('［＃'));assert.ok(Math.abs(n.size-size*.85)<.02);}
    for(const m of result.marks){
     assert.equal(m.writing,'vertical-rl');assert.ok(Math.abs(m.delta)<=1,JSON.stringify({mode,font,size,...m}));
     assert.ok(Math.abs(m.height-2*size)<=1,JSON.stringify(m));
     assert.ok(Math.abs(m.halves[0].x-m.halves[1].x)<=1);
     assert.ok(Math.abs(m.halves[1].y-m.halves[0].y-size)<=1);
    }
    report.push({mode,font,size,notes:result.notes.length,marks:result.marks.length,maxDelta:Math.max(...result.marks.map(m=>Math.abs(m.delta)))});
   }
   const gaps=await page.locator('#preview').contentFrame().locator('body').evaluate(body=>{
    const ps=[...body.querySelectorAll('p')];for(const p of ps)p.style.inlineSize='1.5em';
    const result=[...body.querySelectorAll('.iteration-glyph')].map(g=>{
     const r=document.createRange();r.setStart(g.firstChild,0);r.setEnd(g.firstChild,1);const a=r.getBoundingClientRect();r.setStart(g.firstChild,1);r.setEnd(g.firstChild,2);const b=r.getBoundingClientRect();
     return {dx:(a.x+a.width/2)-(b.x+b.width/2),dy:b.y-a.y,size:parseFloat(getComputedStyle(g).fontSize)};
    });for(const p of ps)p.style.inlineSize='';return result;
   });
   for(const g of gaps){assert.ok(Math.abs(g.dx)<=1);assert.ok(Math.abs(g.dy-g.size)<=1);}
   assert.equal(await page.locator('#source').inputValue(),source);
   assert.equal(await page.locator('#diagnostics button').count(),0);
   await page.screenshot({path:path.join(__dirname,`../target/editorial-iteration-${mode}.png`)});
  }
  assert.deepEqual(errors,[]);
  fs.writeFileSync(path.join(__dirname,'../target/editorial-iteration-browser.json'),JSON.stringify({version,report},null,2));
  console.log(JSON.stringify({version,report}));
  console.log('訂正/ママ・くの字ブラウザ試験成功: 縦横・2書体・3文字サイズ・注記/読み保持・2em記号の中心/非分割・原稿保持');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
