// 分離したChromeプロファイルとRust変換APIで、表示設定の保存・復元と原稿への非干渉を検査。
const assert = require('node:assert/strict'), fs = require('node:fs'), path = require('node:path'), http = require('node:http');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright-core');
const root = process.cwd(), out = process.env.SORAEPUB_APPEARANCE_REPORT_DIR || path.join(root, 'target/appearance-092');
const api = process.env.SORAEPUB_TEST_API || 'http://127.0.0.1:4392';
let backend;
const server = http.createServer((req, res) => {
  const base = path.resolve(root, 'target/desktop-ui');
  const file = path.resolve(base, '.' + (req.url === '/' ? '/index.html' : req.url));
  const relative = path.relative(base, file);
  if (relative === '..' || relative.startsWith('..' + path.sep) || path.isAbsolute(relative)) return res.writeHead(403).end();
  try { res.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html'); res.end(fs.readFileSync(file)); }
  catch { res.writeHead(404).end(); }
});
(async () => {
  if (!process.env.SORAEPUB_TEST_API) {
    const binary = path.join(process.env.CARGO_TARGET_DIR || path.join(root, 'target'), 'debug/examples/gui' + (process.platform === 'win32' ? '.exe' : ''));
    backend = require('node:child_process').spawn(binary, ['--port', '4392'], { cwd: root, stdio: ['ignore', 'pipe', 'pipe'] });
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error('試験用の変換サービス起動待ち')), 10000);
      const ready = chunk => { if (String(chunk).includes('GUI: http://127.0.0.1:4392')) { clearTimeout(timer); resolve(); } };
      backend.stdout.on('data', ready); backend.stderr.on('data', ready);
      backend.once('error', error => { clearTimeout(timer); reject(error); });
      backend.once('exit', code => { clearTimeout(timer); reject(Error('変換サービスが終了: ' + code)); });
    });
  }
  fs.mkdirSync(out, { recursive: true }); await new Promise(r => server.listen(0, '127.0.0.1', r));
  const launch = { headless: true };
  if (process.env.CHROME_PATH) launch.executablePath = process.env.CHROME_PATH;
  else if (process.platform === 'darwin') launch.executablePath = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
  else launch.channel = 'chrome';
  const browser = await chromium.launch(launch);
  try {
    const context = await browser.newContext({ viewport: { width: 1500, height: 1000 }, colorScheme: 'light' }), errors = [];
    const savedFiles = [];
    let fontNames = ['Meiryo', '仮の明朝', 'Meiryo'], fontListFailure = false;
    await context.exposeFunction('nativeInvoke', async (command, args) => {
      if (command === 'preview' || command === 'export') {
        const response = await fetch(api + '/api/' + command, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args.input) });
        assert.ok(response.ok); return command === 'preview' ? response.json() : [...new Uint8Array(await response.arrayBuffer())];
      }
      if (command === 'application_test_mode') return false;
      if (command === 'font_families') { if (fontListFailure) throw Error('一覧取得失敗'); return fontNames; }
      if (command === 'recovery_init') return { enabled: false };
      if (command === 'book_css') return (await fetch(api + '/book.css')).text();
      if (command === 'image_warnings') return [];
      if (command === 'current_image_folder') return null;
      if (command === 'save_file') { savedFiles.push(args); return true; }
      return true;
    });
    await context.addInitScript(() => window.__TAURI__ = { core: { invoke: (c, a) => window.nativeInvoke(c, a) }, window: { getCurrentWindow: () => ({ onCloseRequested: async () => {} }) } });
    const page = await context.newPage(); page.on('pageerror', e => errors.push(e.message));
    const url = 'http://127.0.0.1:' + server.address().port;
    async function ready(p) { await p.waitForFunction(async () => { const w = (await import('/app.js')).workspace; if (!w) return false; await w.ready; return true; }); await p.locator('#pv-auto').uncheck(); }
    async function frameReady() { await page.waitForFunction(() => document.querySelector('#preview').contentDocument?.__sourceClickReady); }
    const input = () => page.evaluate(async () => (await import('/app.js')).workspace.input());
    const style = () => page.locator('.cm-content').evaluate(el => { const c = getComputedStyle(el); return { size: c.fontSize, font: c.fontFamily, ink: c.color, bg: getComputedStyle(document.querySelector('.cm-editor')).backgroundColor, lineHeight: parseFloat(c.lineHeight) / parseFloat(c.fontSize), wrap: c.whiteSpace }; });
    await page.goto(url); await ready(page);
    const source = '青空《あおぞら》と星😀。\n\n' + '長い段落を確認する。'.repeat(50) + '\n\n［＃改ページ］\n次のページの本文。';
    await page.evaluate(async source => { const w = (await import('/app.js')).workspace; w.load(source); await w.check(); await w.save(); }, source); await frameReady();
    const before = await input(), original = await style();
    await page.locator('#btn-appearance').click();
    assert.equal(await page.locator('#appearance-background').inputValue(), '#ffffff', '標準の背景色を色見本へ反映');
    await page.locator('#appearance-size').fill('28'); await page.locator('#appearance-font').selectOption('Meiryo');
    assert.equal(await page.locator('#appearance-font option').count(), 3, '端末の一覧と標準だけを表示し重複は除去');
    for (const [id, value] of [['appearance-text', '#e9e3d6'], ['appearance-background', '#16202c']]) await page.locator('#' + id).evaluate((e, value) => { e.value = value; e.dispatchEvent(new Event('input', { bubbles: true })); }, value);
    assert.equal((await style()).size, '28px'); assert.equal((await style()).ink, 'rgb(233, 227, 214)');
    await page.screenshot({ path: out + '/settings.png' });
    await page.locator('#appearance-dialog button[type=submit]').click();
    assert.equal((await style()).bg, 'rgb(22, 32, 44)'); assert.equal((await style()).lineHeight, original.lineHeight); assert.equal((await style()).wrap, original.wrap);
    assert.deepEqual(await input(), before); assert.equal(await page.evaluate(async () => (await import('/app.js')).workspace.dirty), false);
    const undoBefore = await page.evaluate(async () => { const w = (await import('/app.js')).workspace; w.editor.dispatch({ changes: { from: 0, insert: '追加' } }); return w.input().source; });
    await page.locator('#btn-appearance').click(); await page.locator('#appearance-reset').click(); assert.equal((await style()).size, '16px');
    await page.locator('#appearance-cancel').click(); assert.equal((await style()).size, '28px');
    await page.evaluate(() => window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }))); assert.deepEqual(await input(), before);
    await page.evaluate(async () => { await (await import('/app.js')).workspace.check(); }); await frameReady();
    const zooms = [];
    for (const mode of ['vertical_rl', 'horizontal_tb']) {
      await page.locator('#mode').selectOption(mode); await page.evaluate(async () => { await (await import('/app.js')).workspace.check(); }); await frameReady();
      await page.locator('#pv-zoom-reset').click();
      const fontSize = () => page.frameLocator('#preview').locator('p').first().evaluate(e => parseFloat(getComputedStyle(e).fontSize));
      const advance = () => page.frameLocator('#preview').locator('p').first().evaluate(e => {
        const d = e.ownerDocument, r = d.createRange(), node = [...e.childNodes].find(n => n.nodeType === 3 && n.textContent.trim());
        r.setStart(node, 0); r.setEnd(node, 1);
        const box = r.getBoundingClientRect();
        return getComputedStyle(e).writingMode === 'vertical-rl' ? box.height : box.width;
      });
      const baseFont = await fontSize();
      const baseAdvance = await advance();
      for (let i = 0; i < 4; i++) await page.locator('#pv-zoom-in').click();
      assert.equal(await page.locator('#pv-zoom-value').innerText(), '200%');
      assert.equal(await fontSize(), baseFont * 2, '文字自体を大きいサイズで描き直す');
      const measuredAdvance = await advance();
      assert.ok(Math.abs(measuredAdvance / baseAdvance - 2) < .05, '実際の文字位置の寸法も拡大する ' + JSON.stringify({mode,baseAdvance,measuredAdvance,font:await fontSize()}));
      assert.equal(await page.locator('#preview').evaluate(e => getComputedStyle(e).transform), 'none', 'iframeの引き伸ばしを使わない');
      await page.evaluate(async () => (await import('/app.js')).workspace.follow(2));
      await page.waitForFunction(() => !!document.querySelector('#preview').contentDocument?.querySelector('.soraepub-follow-target'));
      assert.equal(await page.frameLocator('#preview').locator('.soraepub-follow-target').innerText(), '長い段落を確認する。'.repeat(50));
      await page.waitForFunction(() => !document.querySelector('#preview').contentDocument?.querySelector('.soraepub-follow-target'));
      // 拡大中のプレビュークリックでも原稿位置へ戻れる。
      await page.frameLocator('#preview').locator('p').first().click();
      assert.equal(await page.evaluate(async () => (await import('/app.js')).workspace.editor.state.doc.lineAt((await import('/app.js')).workspace.editor.state.selection.main.head).number), 1);
      await page.evaluate(async () => (await import('/app.js')).workspace.follow(5)); await frameReady();
      assert.equal(await page.locator('#pv-zoom-value').innerText(), '200%');
      assert.equal(await fontSize(), baseFont * 2);
      await page.screenshot({ path: out + '/preview-' + mode + '.png' }); zooms.push({ mode, scale: 2 });
      await page.locator('#pv-zoom-reset').click(); assert.equal(await fontSize(), baseFont);
      // 基準サイズへ毎回戻して計算し、変更を重ねても倍率を累積させない。
      for (let i = 0; i < 8; i++) await page.locator('#pv-zoom-in').click();
      assert.equal(await fontSize(), baseFont * 3);
      for (let i = 0; i < 10; i++) await page.locator('#pv-zoom-out').click();
      assert.equal(await fontSize(), baseFont / 2);
      await page.locator('#pv-zoom-reset').click(); assert.equal(await fontSize(), baseFont);
    }
    await page.locator('#pv-zoom-in').click();
    const other = await context.newPage(); await other.goto(url); await ready(other);
    assert.equal(await other.locator('#pv-zoom-value').innerText(), '125%');
    assert.equal(await other.locator('.cm-content').evaluate(e => getComputedStyle(e).fontSize), '28px');
    await other.locator('#pv-zoom-in').click(); await page.waitForFunction(() => document.querySelector('#pv-zoom-value').textContent === '150%');
    await page.reload(); await ready(page); assert.equal((await style()).size, '28px'); assert.equal(await page.locator('#pv-zoom-value').innerText(), '150%');
    // 新規/開く/原稿差替えでアプリ設定を失わず、保存ファイルへも含めない。
    await page.evaluate(async before => { const w = (await import('/app.js')).workspace; await w.open({ name: '設定確認.sora', project: { format: 'soraepub-project', version: 5, ...before, assets: [] } }); await w.save(); }, before);
    assert.equal((await style()).size, '28px'); assert.deepEqual(await input(), before);
    const project = JSON.parse(Buffer.from(savedFiles.at(-1).data).toString()); assert.ok(!JSON.stringify(project).includes('previewZoom')); assert.deepEqual(project.source, before.source);
    // 保存不可でも原稿や保存済み設定は変えない。
    await page.evaluate(() => { Storage.prototype.setItem = () => { throw Error('保存禁止'); }; });
    await page.locator('#pv-zoom-in').click(); assert.equal(await page.locator('#pv-zoom-value').innerText(), '150%'); assert.ok((await page.locator('#status-msg').innerText()).includes('表示設定を保存できません'));
    fontNames = ['仮の明朝']; await page.reload(); await ready(page); await page.locator('#btn-appearance').click();
    await page.waitForFunction(() => document.querySelector('#appearance-font-status').textContent.includes('から選べます'));
    assert.equal(await page.locator('#appearance-font').inputValue(), 'Meiryo', '一覧から消えた保存済みフォントも保持');
    assert.ok((await page.locator('#appearance-font option:checked').innerText()).includes('一覧にありません')); await page.locator('#appearance-cancel').click();
    fontNames = ['Meiryo', '仮の明朝'];
    await page.reload(); await ready(page); await page.locator('#btn-appearance').click(); await page.locator('#appearance-reset').click(); await page.locator('#appearance-dialog button[type=submit]').click(); assert.equal((await style()).size, '16px');
    fontListFailure = true; await page.reload(); await ready(page); await page.locator('#btn-appearance').click();
    await page.waitForFunction(() => document.querySelector('#appearance-font-status').textContent.includes('取得できませんでした'));
    await page.locator('#appearance-cancel').click(); fontListFailure = false; await page.locator('#btn-appearance').click();
    await page.locator('#appearance-font').selectOption('仮の明朝'); await page.locator('#appearance-cancel').click();
    await page.emulateMedia({ colorScheme: 'dark' }); await page.screenshot({ path: out + '/dark-default.png' });
    assert.deepEqual(errors, []); fs.writeFileSync(out + '/browser-result.json', JSON.stringify({ ok: true, installedFontMenu: true, missingFontPreserved: true, fontListFailureRetry: true, zooms, reset100: true, persisted: true, crossWindow: true, documentUnchanged: true, markerTransient: true, saveFailure: true }, null, 2));
    console.log('表示設定・倍率・100%復帰・対応位置・保存復元・複数窓・原稿保持: 成功');
  } finally { await browser.close(); await new Promise(r => server.close(r)); backend?.kill(); }
})().catch(e => { console.error(e); server.close(); backend?.kill(); process.exitCode = 1; });
