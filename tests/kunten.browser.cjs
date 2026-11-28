// 訓点の左右/上下・字間の共有・本文/原稿保持を専用Chromeで検証する。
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
  const source=fs.readFileSync(path.join(__dirname,'fixtures/kunten.txt'),'utf8');
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
   await page.locator('#source').fill(source);
   const result=await (await response).json();assert.deepEqual(result.diagnostics,[]);
   assert.equal(result.book.chapters[0].blocks[0].text,'自女王國東度海千餘里。');
   await page.waitForFunction(cls=>{const b=document.querySelector('#preview').contentDocument?.body;return b?.classList.contains(cls)&&b.querySelectorAll('.kaeriten').length===11&&b.querySelectorAll('.okurigana').length===11;},mode.replaceAll('_','-'));
   for(const font of ['serif','sans-serif'])for(const size of [16,24,32]){
    const data=await page.locator('#preview').contentFrame().locator('body').evaluate((body,{font,size})=>{
     body.style.fontFamily=font;body.style.fontSize=size+'px';
     const vertical=getComputedStyle(body).writingMode.startsWith('vertical');
     return [...body.querySelectorAll('.kunten')].map(w=>{
      const a=w.getBoundingClientRect(),p=w.closest('p'),walker=document.createTreeWalker(p,NodeFilter.SHOW_TEXT);
      let node,base;
      while((node=walker.nextNode()))if(node.textContent&&!node.parentElement.closest('.kunten,rt')&&(node.compareDocumentPosition(w)&Node.DOCUMENT_POSITION_FOLLOWING))base=node;
      if(!base)throw Error('訓点の親文字が見つからない');
      const range=document.createRange(),last=[...base.textContent].at(-1);
      range.setStart(base,base.length-last.length);range.setEnd(base,base.length);
      const parent=range.getBoundingClientRect();
      const delta=vertical?a.x+a.width/2-parent.x-parent.width/2:a.y+a.height/2-parent.y-parent.height/2;
      const children=[...w.children].map(c=>{
       const r=document.createRange();r.selectNodeContents(c);const b=r.getBoundingClientRect();
       return {kind:c.className,value:c.textContent,font:parseFloat(getComputedStyle(c).fontSize),
        cross:vertical?b.x+b.width/2-a.x-a.width/2:b.y+b.height/2-a.y-a.height/2,
        start:vertical?b.y:b.x,inlineSize:vertical?b.height:b.width};
      });
      return {children,inlineSize:vertical?a.height:a.width,vertical,delta};
     });
    },{font,size});
    assert.equal(data.length,18);
    for(const group of data){
     assert.ok(Math.abs(group.delta)<=1,JSON.stringify({mode,font,size,...group}));
     for(const c of group.children){
      assert.equal(c.font,size/2);
      assert.ok(c.kind==='okurigana'?(group.vertical?c.cross>0:c.cross<0):(group.vertical?c.cross<0:c.cross>0),JSON.stringify({mode,font,size,...c}));
     }
     if(group.children.length===2){
      assert.ok(Math.abs(group.children[0].start-group.children[1].start)<=1,JSON.stringify(group));
      assert.ok(group.inlineSize<=Math.max(...group.children.map(c=>c.inlineSize))+1,JSON.stringify(group));
     }
    }
    report.push({mode,font,size,groups:data.length,marks:data.reduce((n,g)=>n+g.children.length,0),sharedGaps:data.filter(g=>g.children.length===2).length,maxCenterDelta:Math.max(...data.map(g=>Math.abs(g.delta)))});
   }
   assert.equal(await page.locator('#source').inputValue(),source);
   assert.equal(await page.locator('#diagnostics button').count(),0);
   await page.screenshot({path:path.join(__dirname,`../target/kunten-${mode}.png`)});
  }
  assert.deepEqual(errors,[]);
  fs.writeFileSync(path.join(__dirname,'../target/kunten-browser.json'),JSON.stringify({version,report},null,2));
  console.log(JSON.stringify({version,report}));
  console.log('訓点ブラウザ試験成功: 縦横・2書体・3文字サイズ・左右/上下配置・同字間併記・本文/原稿保持');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
