// 行中地付きの行末・字上げ・折り返し・浮動要素の段落内収容を実ブラウザで検証する。
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1600,height:1100}}),errors=[],report=[];
  page.on('pageerror',e=>errors.push(e.message));await page.goto(base);
  const version=fs.readFileSync(path.join(__dirname,'../crates/soraepub-core/Cargo.toml'),'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1];
  assert.equal(await page.locator('#appVersion').innerText(),version);
  const source=fs.readFileSync(path.join(__dirname,'fixtures/inline_end.txt'),'utf8');
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
   await page.locator('#source').fill(source);const result=await (await response).json();assert.deepEqual(result.diagnostics,[]);
   await page.waitForFunction(cls=>{const b=document.querySelector('#preview').contentDocument?.body;return b?.classList.contains(cls)&&b.querySelectorAll('.inline-end').length===6;},mode.replaceAll('_','-'));
   for(const font of ['serif','sans-serif'])for(const size of [16,24,32]){
    const values=await page.locator('#preview').contentFrame().locator('body').evaluate((body,{font,size})=>{
     body.style.fontFamily=font;body.style.fontSize=size+'px';
     const vertical=getComputedStyle(body).writingMode.startsWith('vertical');
     const ps=[...body.querySelectorAll('.has-inline-end')];for(const p of ps)p.style.inlineSize='20em';
     const center=r=>vertical?r.x+r.width/2:r.y+r.height/2;
     return ps.map((p,index)=>{
      const e=p.querySelector('.inline-end'),a=p.getBoundingClientRect(),b=e.getBoundingClientRect(),r=document.createRange();
      const walker=document.createTreeWalker(p,NodeFilter.SHOW_TEXT);let node,first,last;
      while((node=walker.nextNode()))if(node.textContent&&!node.parentElement.closest('.inline-end,rt,.kunten')){first??=node;last=node;}
      r.setStart(first,0);r.setEnd(first,1);const f=r.getBoundingClientRect();
      r.setStart(last,last.length-1);r.setEnd(last,last.length);const l=r.getBoundingClientRect();
      const next=p.nextElementSibling?.getBoundingClientRect();
      return {index,delta:center(b)-center(l),shortDelta:center(b)-center(f),
       gap:vertical?a.bottom-b.bottom:a.right-b.right,margin:parseFloat(getComputedStyle(e).marginInlineEnd),
       contained:b.left>=a.left-.5&&b.right<=a.right+.5&&b.top>=a.top-.5&&b.bottom<=a.bottom+.5,
       nextClear:!next||(vertical?next.right<=a.left+1:next.top>=a.bottom-1),float:getComputedStyle(e).float,
       paragraphs:p.querySelectorAll('p').length,flow:getComputedStyle(p).display};
     });
    },{font,size});
    assert.equal(values.length,6);
    for(const v of values){assert.equal(v.float,'inline-end');assert.equal(v.flow,'flow-root');assert.equal(v.paragraphs,0);assert.ok(v.contained,JSON.stringify({mode,font,size,...v}));assert.ok(v.nextClear,JSON.stringify({mode,font,size,...v}));assert.ok(Math.abs(v.gap-v.margin)<=1,JSON.stringify(v));}
    for(const i of [0,1,2])assert.ok(Math.abs(values[i].delta)<=1,JSON.stringify({mode,font,size,...values[i]}));
    assert.ok(Math.abs(values[0].shortDelta)<=1);assert.ok(Math.abs(values[1].gap-2*size)<=1);assert.ok(Math.abs(values[5].gap-size)<=1);
    report.push({mode,font,size,maxGapError:Math.max(...values.map(v=>Math.abs(v.gap-v.margin))),lastLineDeltas:values.slice(0,3).map(v=>v.delta)});
   }
   assert.equal(await page.locator('#source').inputValue(),source);assert.equal(await page.locator('#pageCount').innerText(),'/ 1ページ');
   await page.screenshot({path:path.join(__dirname,`../target/inline-end-${mode}.png`)});
   const doc=await page.locator('#preview').contentFrame().locator('body').innerText();assert.ok(doc.includes('次の段落。'));
  }
  assert.deepEqual(errors,[]);fs.writeFileSync(path.join(__dirname,'../target/inline-end-browser.json'),JSON.stringify({version,report},null,2));
  console.log(JSON.stringify({version,report}));console.log('行中地付きブラウザ試験成功: 縦横・2書体・3サイズ・同一段落/最終行・字上げ余白・長い署名の収容・原稿保持');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
