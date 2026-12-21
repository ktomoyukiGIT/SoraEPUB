// 待機条件を弱めず、タイマー間引き・差替え・異常系を実iframeで確認する。
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||path.resolve('tools/quality/node_modules/playwright-core'));
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.SORAEPUB_CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  const page=await browser.newPage();await page.setContent('<div id="holder"><iframe id="preview"></iframe></div>');
  const source=fs.readFileSync('tools/performance/native.mjs','utf8');const code=source.split('// BEGIN preview-event-wait\n')[1].split('// END preview-event-wait')[0];assert.ok(code);
  const result=await page.evaluate(async code=>{
   eval(code+';window.waitForPreviewDocument=waitForPreviewDocument');
   const wait=window.waitForPreviewDocument,original=setTimeout.bind(window);let fastTimers=0;
   const getFrame=()=>document.querySelector('#preview');
   const replace=(html='<p>青空の試験本文</p>',ready=true)=>{const f=document.createElement('iframe');f.id='preview';f.onload=()=>{f.contentDocument.__sourceClickReady=ready};f.srcdoc=html;getFrame().replaceWith(f);return f};
   const check=(condition,message)=>{if(!condition)throw Error(message)};
   window.setTimeout=(fn,ms,...args)=>{if(ms>0&&ms<100){fastTimers++;ms=1000}return original(fn,ms,...args)};
   let previous=getFrame().contentDocument;replace();let start=performance.now();const doc=await wait(getFrame,previous,2000);const event_ms=performance.now()-start;
   check(doc.__sourceClickReady&&doc!==previous,'新規Documentの準備');check(fastTimers===0,'短周期ポーリングを要求した');
   // 既に準備済みでも、別のフレームに差し替わっても同じ条件を保つ。
   check(await wait(getFrame,{},1000)===doc,'準備済み');
   previous=doc;replace('<p>未準備</p>',false);const replacing=wait(getFrame,previous,2000);const last=replace('<p>差替え後</p>');check(await replacing===last.contentDocument,'差替え後のDocument');check(fastTimers===0,'差替え時のポーリング');
   window.setTimeout=original;
   previous=getFrame().contentDocument;replace('<p>準備されない本文</p>',false);let error;
   try{await wait(getFrame,previous,100)}catch(e){error=e}check(error?.stage==='document','未準備を合格にした');
   previous=getFrame().contentDocument;replace('<img src="data:image/png;base64,broken">');error=null;
   try{await wait(getFrame,previous,150)}catch(e){error=e}check(error?.stage==='document','壊れた画像を合格にした');
   previous=getFrame().contentDocument;replace();const fontDoc=await wait(getFrame,previous,1000);Object.defineProperty(fontDoc.fonts,'ready',{value:new Promise(()=>{}),configurable:true});error=null;
   try{await wait(getFrame,{},100)}catch(e){error=e}check(error?.stage==='fonts','フォント未準備を合格にした');delete fontDoc.fonts.ready;
   return {ok:true,cases:6,short_timer_requests:fastTimers,event_wait_ms:event_ms};
  },code);
  assert.equal(result.ok,true);console.log(JSON.stringify(result));
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exitCode=1});
