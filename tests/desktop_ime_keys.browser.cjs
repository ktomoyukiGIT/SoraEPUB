// 合成キーイベントで検索操作との競合を検査する。実OSのIME変換試験ではない。
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const {chromium} = require(process.env.PLAYWRIGHT_MODULE || '/tmp/soraepub-browser-tests/node_modules/playwright-core');
const root = path.resolve('target/desktop-ui');
const api = process.env.SORAEPUB_TEST_BASE || 'http://127.0.0.1:4318';
const server = http.createServer((req, res) => {
  const file = path.resolve(root, '.' + (req.url === '/' ? '/index.html' : req.url));
  if (!file.startsWith(root + path.sep)) return res.writeHead(403).end();
  try {
    res.setHeader('Content-Type', ({'.html':'text/html','.js':'text/javascript','.css':'text/css'})[path.extname(file)] || 'application/octet-stream');
    res.end(fs.readFileSync(file));
  } catch { res.writeHead(404).end(); }
});

(async () => {
  await new Promise((resolve, reject) => {server.once('error', reject); server.listen(0, '127.0.0.1', resolve);});
  let browser;
  try {
    browser = await chromium.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.exposeFunction('nativeInvoke', async (cmd, args) => {
      if (cmd === 'preview') return (await fetch(api + '/api/preview', {method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args.input)})).json();
      if (cmd === 'book_css') return (await fetch(api + '/book.css')).text();
      if (cmd === 'image_warnings') return [];
      if (cmd === 'current_image_folder') return null;
      return true;
    });
    await page.addInitScript(() => window.__TAURI__ = {core:{invoke:(c,a)=>window.nativeInvoke(c,a)},window:{getCurrentWindow:()=>({onCloseRequested:async()=>{}})}});
    await page.goto('http://127.0.0.1:' + server.address().port);
    await page.waitForSelector('.cm-content');
    await page.locator('#pv-auto').uncheck();
    await page.evaluate(async () => {
      const {workspace:w} = await import('/app.js');
      w.load('前文。青空。末尾の青空。');
      w.editor.dispatch({selection:{anchor:0}});
    });
    await page.locator('#btn-find').click();
    const search = page.locator('.cm-search [name=search]');
    await search.fill('青空');
    await page.waitForFunction(() => document.querySelector('#search-result').textContent.startsWith('2件'));
    const snapshot = () => page.evaluate(async () => {
      const {workspace:w} = await import('/app.js');
      const s = w.editor.state.selection.main;
      return {source:w.editor.state.doc.toString(),from:s.from,to:s.to};
    });
    const before = await snapshot();
    for (const field of [search, page.locator('.cm-search input[name=replace]')]) {
      await field.focus();
      for (const key of ['Enter', 'Escape']) {
        for (const flags of [{isComposing:true}, {keyCode:229}]) {
          const prevented = await field.evaluate((el, init) => {
            const event = new KeyboardEvent('keydown', {key:init.key,bubbles:true,cancelable:true,...init.flags});
            el.dispatchEvent(event);
            return event.defaultPrevented;
          }, {key,flags});
          assert.equal(prevented, false, key + 'をアプリ操作で消費しない: ' + JSON.stringify(flags));
          await page.waitForTimeout(30);
          assert.deepEqual(await snapshot(), before, '変換中は原稿と選択位置を保つ');
          assert.ok(await page.locator('#find-window').isVisible(), '変換の取消で検索窓を閉じない');
          assert.ok(await field.evaluate(el => document.activeElement === el), '変換中の検索欄からフォーカスを奪わない');
        }
      }
    }
    await search.press('Enter');
    await page.waitForFunction(async () => {
      const {workspace:w} = await import('/app.js');
      return w.editor.state.selection.main.from === 3 && w.editor.state.selection.main.to === 5;
    });
    await search.press('Shift+Enter');
    await page.waitForFunction(async () => (await import('/app.js')).workspace.editor.state.selection.main.from === 9);
    await search.press('Escape');
    assert.ok(await page.locator('#find-window').isHidden());
    assert.equal((await snapshot()).source, before.source);
    assert.deepEqual(errors, []);
    console.log('合成イベント: IME変換中のEnter/Escapeと229を検索操作から除外、通常の前後検索/閉じるを確認。実IMEは別確認。');
  } finally {
    if (browser) await browser.close();
    await new Promise(resolve => server.close(resolve));
  }
})().catch(error => {console.error(error); process.exitCode = 1;});
