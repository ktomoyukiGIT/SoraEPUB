// Rustの実変換とEPUB内のXHTML/CSSで、窓見出しの行取り・回り込みを検査する。
const assert = require('node:assert/strict'), fs = require('node:fs'), path = require('node:path'), { pathToFileURL } = require('node:url');
const { spawn, execFileSync } = require('node:child_process');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright-core');
const out = path.resolve(process.env.SORAEPUB_WINDOW_REPORT_DIR || 'target/window-heading-092/browser');
const api = process.env.SORAEPUB_TEST_API || 'http://127.0.0.1:4394';
let backend, browser;
(async () => {
  fs.mkdirSync(out, { recursive: true });
  if (!process.env.SORAEPUB_TEST_API) {
    const binary = path.resolve(process.env.CARGO_TARGET_DIR || 'target', 'debug/examples/gui' + (process.platform === 'win32' ? '.exe' : ''));
    backend = spawn(binary, ['--port', '4394'], { stdio: ['ignore', 'pipe', 'pipe'] });
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error('専用変換サービスの起動待ち')), 10000);
      const ready = bytes => { if (String(bytes).includes('GUI: http://127.0.0.1:4394')) { clearTimeout(timer); resolve(); } };
      backend.stdout.on('data', ready); backend.stderr.on('data', ready);
      backend.once('error', e => { clearTimeout(timer); reject(e); });
      backend.once('exit', code => { clearTimeout(timer); reject(Error('変換サービス終了: ' + code)); });
    });
  }
  const { measureWindowHeading } = await import(pathToFileURL(path.resolve('desktop/app/window-heading-native-test.mjs')));
  const launch = { headless: true, args: ['--disable-gpu'] };
  if (process.env.CHROME_PATH) launch.executablePath = process.env.CHROME_PATH;
  else if (process.platform === 'darwin') launch.executablePath = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
  else launch.channel = 'chrome';
  browser = await chromium.launch(launch);
  const page = await browser.newPage({ viewport: { width: 1150, height: 900 } });
  const report = [], css = fs.readFileSync('crates/soraepub-core/src/render/book.css', 'utf8');
  assert.ok((await (await fetch(api + '/book.css')).text()).startsWith(css));
  const body = '本文は窓を避けて流れ、窓を過ぎると行頭へ戻ります。'.repeat(12);
  for (const mode of ['vertical_rl', 'horizontal_tb']) for (const lines of [2, 3]) for (const level of ['大', '中', '小']) for (const title of ['朝の庭園', '朝《あさ》の庭園', 'ABCと星😀の庭']) {
    const prefix = lines === 3 ? '3行取り' : '', name = `${prefix}窓${level}見出し`;
    const source = `［＃${name}］${title}［＃${name}終わり］${body}\n次の段落。`;
    const input = { title: '窓見出し確認', identifier: 'urn:uuid:' + require('node:crypto').randomUUID(), source, writing_mode: mode };
    const response = await fetch(api + '/api/preview', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(input) });
    assert.equal(response.status, 200);
    const preview = await response.json(); assert.deepEqual(preview.diagnostics, []);
    const html = preview.xhtml.replace(/<link\b[^>]*>/g, '') + `<style>${css}p.has-window-heading{inline-size:20em}</style>`;
    await page.goto('about:blank');
    for (const size of [16, 24, 32]) {
      await page.setContent(html + `<style>body{font-size:${size}px}</style>`); await page.evaluate(() => document.fonts.ready);
      report.push({ mode, lines, level, title, size, kind: 'preview', ...await page.evaluate(measureWindowHeading, undefined) });
    }
    if (level === '中' && title === '朝の庭園') {
      await page.screenshot({ path: path.join(out, `${mode}-${lines}.png`) });
      const bytes = Buffer.from(await (await fetch(api + '/api/export', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(input) })).arrayBuffer());
      const epub = path.join(out, `${mode}-${lines}.epub`), directory = path.join(out, `${mode}-${lines}`); fs.writeFileSync(epub, bytes);
      execFileSync(process.platform === 'win32' ? 'python' : 'python3', ['-c', 'import zipfile,sys; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])', epub, directory]);
      assert.equal(fs.readFileSync(path.join(directory, 'OEBPS/styles/book.css'), 'utf8'), css);
      await page.goto(pathToFileURL(path.join(directory, 'OEBPS/text/chapter1.xhtml')).href);
      await page.addStyleTag({ content: 'body{font-size:24px}p.has-window-heading{inline-size:20em}' });
      report.push({ mode, lines, kind: 'epub', ...await page.evaluate(measureWindowHeading, undefined) });
      const paragraph = await page.locator('p.has-window-heading').textContent(); assert.ok(paragraph.includes(body));
    }
  }
  fs.writeFileSync(path.join(out, 'result.json'), JSON.stringify({ ok: true, cases: report.length, report }, null, 2));
  console.log(`窓見出し試験成功: ${report.length}配置（縦横・2/3行・大中小・ルビ・混植・文字サイズ・EPUB）`);
})().catch(e => { console.error(e); process.exitCode = 1; }).finally(async () => { await browser?.close(); backend?.kill(); });
