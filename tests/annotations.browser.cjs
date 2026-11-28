// 専用Chromeで注記の実表示と割り注の中心を検証する。利用者のタブは操作しない。
// SORAEPUB_TEST_BASE=http://127.0.0.1:4318 PLAYWRIGHT_MODULE=... node tests/annotations.browser.cjs [samplesフォルダ]
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const crypto=require('node:crypto');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const base=process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317';
const hash=data=>crypto.createHash('sha256').update(data).digest('hex');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1600,height:1100}}),errors=[],report={samples:[],centers:[]};
  page.on('pageerror',e=>errors.push(e.message));page.on('dialog',d=>d.accept());
  await page.goto(base);
  const version=fs.readFileSync(path.join(__dirname,'../crates/soraepub-core/Cargo.toml'),'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1];
  assert.equal(await page.locator('#appVersion').innerText(),version);
  async function fill(source){
   const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===source);
   await page.locator('#source').fill(source);
   const result=await (await response).json();
   await page.waitForFunction(count=>document.querySelector('#diagnostics button')?.parentElement?.parentElement?.querySelectorAll('button').length===count||(!count&&document.querySelector('#diagnostics').textContent.includes('問題はありません')),result.diagnostics.length);
   return result;
  }
  const raw='※［＃「土へん＋竒」、135-8］';
  const source='｜〔E\'tude〕《エチュード》 〔A`〕 〔O^〕\n※［＃「てへん＋劣」、第3水準1-84-77］ ※［＃「口＋世」、U+546D、135-7］ ※［＃二の字点、1-2-22］\n'+raw;
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   const result=await fill(source);
   await page.waitForFunction(cls=>document.querySelector('#preview').contentDocument?.body?.classList.contains(cls)&&document.querySelector('#preview').contentDocument.body.textContent.includes('Étude'),mode.replaceAll('_','-'));
   const frame=page.locator('#preview').contentFrame();
   const text=await frame.locator('body').innerText();
   for(const expected of ['Étude','À','Ô','挘','呭','〻',raw])assert.ok(text.includes(expected),expected);
   assert.ok(!text.includes("〔E'tude〕"));
   assert.equal(await frame.locator('rt').innerText(),'エチュード');
   assert.equal(result.diagnostics.length,1);
   assert.equal(await page.locator('#source').inputValue(),source);
  }
  if(process.argv[2]){
   const folder=path.resolve(process.argv[2]);
   const originals=fs.readdirSync(folder).filter(name=>/^\d.*\.txt$/.test(name)).map(name=>({name,file:path.join(folder,name),data:fs.readFileSync(path.join(folder,name))}));
   for(const mode of ['vertical_rl','horizontal_tb']){
    await page.locator('#mode').selectOption(mode);
    for(const original of originals){
     const text=original.data.toString('utf8').replace(/\r\n/g,'\n');
     const response=page.waitForResponse(r=>r.url()===base+'/api/preview'&&JSON.parse(r.request().postData()).source===text);
     await page.locator('#openText').setInputFiles(original.file);
     const result=await (await response).json();
     await page.waitForFunction(()=>!document.querySelector('#status').textContent.includes('更新中'));
     assert.equal(await page.locator('#source').inputValue(),text);
     assert.ok(result.diagnostics.every(d=>d.byte_offset>=0&&d.byte_offset<=original.data.length));
     if(original.name==='03_ruby_emphasis_gaiji.txt'){
      await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('Étude'));
      const body=await page.locator('#preview').contentFrame().locator('body').innerText();
      for(const expected of ['挘','呭','〻','ς','Étude','étiquette',raw])assert.ok(body.includes(expected),expected);
      assert.ok(await page.locator('#preview').contentFrame().locator('ruby').filter({hasText:'Étude'}).count());
      await page.screenshot({path:path.join(__dirname,`../target/annotations-sample-${mode}.png`)});
     }
     report.samples.push({file:original.name,mode,diagnostics:result.diagnostics.length,sha256:hash(original.data)});
    }
   }
   for(const original of originals)assert.equal(hash(fs.readFileSync(original.file)),hash(original.data),'原本は変更しない');
  }
  const lines=[
   '本文前（［＃割り注］第一説明［＃改行］第二説明［＃割り注終わり］）本文後。',
   '本文前（［＃割り注］長さの違う二行の補足です［＃割り注終わり］）本文後。',
   '本文前（［＃割り注］前半［＃改行］［＃太字］後半［＃太字終わり］［＃割り注終わり］）本文後。',
   '本文前（［＃割り注］｜漢字《かんじ》［＃改行］補足［＃割り注終わり］）本文後。',
   '本文前（［＃割り注］ABC12［＃改行］補足語［＃割り注終わり］）本文後。',
  ].join('\n');
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);await fill(lines);
   await page.waitForFunction(cls=>{const b=document.querySelector('#preview').contentDocument?.body;return b?.classList.contains(cls)&&b.querySelectorAll('.warichu-content').length===5;},mode.replaceAll('_','-'));
   for(const font of ['serif','sans-serif'])for(const size of [16,24,32]){
    const centers=await page.locator('#preview').contentFrame().locator('body').evaluate((body,{font,size})=>{
     body.style.fontFamily=font;body.style.fontSize=size+'px';
     return [...body.querySelectorAll('.warichu')].map(w=>{
      const p=w.closest('p'),range=document.createRange(),text=p.firstChild;
      range.setStart(text,2);range.setEnd(text,3);
      const r=range.getBoundingClientRect(),content=w.querySelector('.warichu-content'),wr=content.getBoundingClientRect();
      const vertical=getComputedStyle(w).writingMode.startsWith('vertical');
      return {delta:vertical?wr.x+wr.width/2-r.x-r.width/2:wr.y+wr.height/2-r.y-r.height/2,rows:content.children.length,width:wr.width,height:wr.height};
     });
    },{font,size});
    for(const value of centers){assert.equal(value.rows,2);assert.ok(Math.abs(value.delta)<=1,JSON.stringify({mode,font,size,...value}));}
    report.centers.push({mode,font,size,maxDelta:Math.max(...centers.map(v=>Math.abs(v.delta)))});
   }
   await page.screenshot({path:path.join(__dirname,`../target/warichu-centered-${mode}.png`)});
  }
  assert.deepEqual(errors,[]);
  fs.writeFileSync(path.join(__dirname,'../target/annotations-browser.json'),JSON.stringify({version,...report},null,2));
  console.log(JSON.stringify({version,...report}));
  console.log('注記ブラウザ試験成功: 外字・アクセント・未解決保持・原稿保持・縦横/書体2種/文字サイズ3種の割り注中心');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
