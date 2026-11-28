// 実Rust出力を使い、縦横の線の長さ/方向・揃え位置・元行対応を測る。
const assert=require('node:assert/strict'),fs=require('node:fs');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const api='http://127.0.0.1:'+(process.env.SORAEPUB_TEST_API_PORT||4318);
(async()=>{const browser=await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--disable-gpu']});try{
 const css=await(await fetch(api+'/book.css')).text();
 for(const mode of ['vertical_rl','horizontal_tb']){
  const source=['［＃区切り線、実線、１０字］','［＃区切り線、破線、６字］','［＃区切り線、点線、１２字］',...['左揃え','右揃え','中央揃え','両端揃え'].map(a=>`［＃${a}］文字揃え`),'後の本文'].join('\n');
  const res=await fetch(api+'/api/preview',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({title:'',identifier:'urn:test:separators',writing_mode:mode,source})});assert.ok(res.ok);const result=await res.json();assert.deepEqual(result.diagnostics,[]);assert.deepEqual(result.block_lines,[0,1,2,3,4,5,6,7]);
  const page=await browser.newPage({viewport:{width:1050,height:800}});await page.setContent(result.xhtml.replace(/<link[^>]+\/>/,`<style>${css}html{height:100%}body{box-sizing:border-box;height:100%;width:100%;padding:30px}</style>`));
  const metrics=await page.evaluate(()=>{const v=getComputedStyle(document.body).writingMode==='vertical-rl';return {vertical:v,lines:[...document.querySelectorAll('hr')].map(el=>{const r=el.getBoundingClientRect(),c=getComputedStyle(el);return {inline:v?r.height:r.width,block:v?r.width:r.height,font:parseFloat(c.fontSize),style:c.borderBlockStartStyle}}),align:[...document.querySelectorAll('.text-aligned')].map(el=>{const p=el.querySelector('p'),r=p.getBoundingClientRect(),range=document.createRange();range.selectNodeContents(p);const t=range.getBoundingClientRect();return {align:getComputedStyle(p).textAlign,start:v?t.top-r.top:t.left-r.left,end:v?r.bottom-t.bottom:r.right-t.right}}),leaves:document.querySelectorAll('p,h2,h3,h4,h5,h6,figure,hr.separator,div.page-break,div.section-start').length}});
  assert.equal(metrics.leaves,8);assert.equal(metrics.vertical,mode==='vertical_rl');for(const [i,l] of metrics.lines.entries()){assert.ok(Math.abs(l.inline-[10,6,12][i]*l.font)<2,JSON.stringify(l));assert.ok(l.block<=2,JSON.stringify(l));assert.equal(l.style,['solid','dashed','dotted'][i])}
  assert.deepEqual(metrics.align.map(a=>a.align),['start','end','center','justify']);assert.ok(Math.abs(metrics.align[0].start)<2,JSON.stringify(metrics));assert.ok(Math.abs(metrics.align[1].end)<2,JSON.stringify(metrics));assert.ok(Math.abs(metrics.align[2].start-metrics.align[2].end)<2,JSON.stringify(metrics));
  await page.screenshot({path:`target/separators-${mode}-dev31.png`});console.log(mode,JSON.stringify(metrics));await page.close();
 }
 }finally{await browser.close()}})().catch(e=>{console.error(e);process.exitCode=1});
