// 実ブラウザ試験。GUIを起動し、PLAYWRIGHT_MODULEにplaywright-coreの場所を指定して実行する。
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const zlib=require('node:zlib');
const crypto=require('node:crypto');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'playwright-core');

function crc32(bytes){let crc=0xffffffff;for(const byte of bytes){crc^=byte;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}return (crc^0xffffffff)>>>0;}
function chunk(name,data){const type=Buffer.from(name),size=Buffer.alloc(4),crc=Buffer.alloc(4);size.writeUInt32BE(data.length);crc.writeUInt32BE(crc32(Buffer.concat([type,data])));return Buffer.concat([size,type,data,crc]);}
function samplePng(){const size=512,header=Buffer.alloc(13);header.writeUInt32BE(size,0);header.writeUInt32BE(size,4);header[8]=8;header[9]=2;const rows=[];for(let i=0;i<size;i++)rows.push(Buffer.from([0]),crypto.randomBytes(size*3));return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',header),chunk('IDAT',zlib.deflateSync(Buffer.concat(rows))),chunk('IEND',Buffer.alloc(0))]);}

(async()=>{
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'soraepub-preview-'));
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1500,height:1000}});
  const errors=[],requests=[];page.on('pageerror',e=>errors.push(e.message));
  page.on('request',r=>{if(r.url().endsWith('/api/preview'))requests.push(JSON.parse(r.postData()));});
  await page.goto((process.env.SORAEPUB_TEST_BASE||'http://127.0.0.1:4317')+'/');
  const source='［＃章：第一章］\n第一ページ。'+ '長い本文です。'.repeat(2000)+'\n［＃改ページ］\n第二ページ。\n［＃章：第二章］\n第三ページ。\n［＃ページの左右中央］\n中央の扉。\n［＃改ページ］\n第五ページ。';
  for(const mode of ['vertical_rl','horizontal_tb']){
   await page.locator('#mode').selectOption(mode);
   await page.locator('#source').fill(source);
   await page.waitForFunction(()=>document.querySelector('#pageCount').textContent==='/ 5ページ');
   await page.waitForFunction(mode=>document.querySelector('#preview').contentDocument?.body?.classList.contains(mode),mode==='vertical_rl'?'vertical-rl':'horizontal-tb');
   await page.locator('#pageNumber').fill('1');await page.locator('#pageNumber').press('Tab');
   await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('第一ページ。'));
   assert.equal(await page.locator('#preview').contentFrame().locator('body').innerText().then(s=>s.includes('第二ページ。')),false);
   await page.locator('#nextPage').click();
   await page.waitForFunction(()=>document.querySelector('#preview').contentDocument?.body?.textContent.includes('第二ページ。'));
   await page.screenshot({path:path.join(__dirname,`../target/preview-${mode}.png`)});
   await page.locator('#preview').contentFrame().locator('p').click();
   assert.equal(await page.locator('#source').evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd)),'第二ページ。');
   await page.locator('#source').evaluate(t=>{const at=t.value.indexOf('第三ページ。');t.setSelectionRange(at,at);t.dispatchEvent(new MouseEvent('click',{bubbles:true}));});
   await page.waitForFunction(()=>document.querySelector('#pageNumber').value==='3'&&document.querySelector('#preview').contentDocument?.body?.textContent.includes('第三ページ。'));
   await page.setViewportSize({width:1250,height:780});assert.equal(await page.locator('#pageCount').innerText(),'/ 5ページ');
   await page.setViewportSize({width:1500,height:1000});
  }
  // 章扉の前後は独立ページにし、隣接する自動境界と改ページで余分な空ページを作らない。
  const splits=await page.evaluate(async()=>{
   const {splitPreviewPages}=await import('/preview.mjs');
   const doc=new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"><head><title>試験</title></head><body><p>前</p><div class="illustration-page"><figure class="chapter-title-page"><img src="x" /></figure></div><div class="page-break"/><p>後</p></body></html>','application/xhtml+xml');
   return splitPreviewPages(doc,{chapters:[{blocks:[{text:'前'},{type:'section_start'},{type:'page_break'},{text:'後'}]}]}).map(p=>p.doc.querySelector('body').textContent);
   });assert.deepEqual(splits,['前','','後']);
  const nested=await page.evaluate(async()=>{
   const {splitPreviewPages}=await import('/preview.mjs');
   const doc=new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"><head><title>試験</title></head><body><div class="indent" style="margin-inline-start:2em"><p>前半</p><div class="page-break"/><p>後半</p></div></body></html>','application/xhtml+xml');
   return splitPreviewPages(doc,{chapters:[{blocks:[{type:'indent',blocks:[{text:'前半'},{type:'page_break'},{text:'後半'}]}]}]}).map(p=>({text:p.doc.querySelector('body').textContent,style:p.doc.querySelector('.indent').getAttribute('style')}));
  });assert.deepEqual(nested,[{text:'前半',style:'margin-inline-start:2em'},{text:'後半',style:'margin-inline-start:2em'}]);
  const imageDir=path.join(dir,'images');fs.mkdirSync(imageDir);const png=samplePng();
  assert.ok(JSON.stringify([...png]).length*14>32*1024*1024);
  const names=Array.from({length:14},(_,i)=>`image_${String(i).padStart(2,'0')}.png`);
  for(const name of names)fs.writeFileSync(path.join(imageDir,name),png);
  await page.locator('#source').fill(names.map(name=>`［＃挿絵（${name}）入る］`).join('\n［＃改ページ］\n'));
  await page.locator('#images').setInputFiles(imageDir);
  await page.waitForFunction(()=>document.querySelector('#assetCount').textContent==='（14枚）',{},{timeout:60000});
  for(let i=0;i<2;i++){
   const response=page.waitForResponse(r=>r.url().endsWith('/api/preview'));
   await page.locator('#refresh').click();assert.equal((await response).status(),200);
  }
  await page.waitForFunction(()=>document.querySelector('#pageCount').textContent==='/ 14ページ');
  await page.locator('#pageNumber').fill('1');await page.locator('#pageNumber').press('Tab');
  await page.waitForFunction(()=>{const images=[...(document.querySelector('#preview').contentDocument?.images||[])];return images.length===1&&images[0].naturalWidth===512;});
  await page.locator('#nextPage').click();
  await page.waitForFunction(()=>{const images=[...(document.querySelector('#preview').contentDocument?.images||[])];return images.length===1&&images[0].naturalWidth===512;});
  assert.ok(requests.every(r=>!Object.hasOwn(r,'assets')));
  assert.ok(requests.every(r=>Buffer.byteLength(JSON.stringify(r))<200000));
  assert.deepEqual(errors,[]);
  console.log('ブラウザ試験成功: 指定ページの縦横表示・長文非分割・ページ移動・相互移動・画面サイズ非依存・32MB超の画像群での軽量プレビュー・画像のページ切替');
 }finally{await browser.close();fs.rmSync(dir,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
