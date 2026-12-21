// 出力EPUBそのもののXHTML/CSSで禁則・連続約物・ルビ境界を実測する。
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { execFileSync } = require('node:child_process');
const assert = require('node:assert/strict');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || '/tmp/soraepub-browser-tests/node_modules/playwright-core');

(async () => {
  const root = process.cwd();
  fs.mkdirSync(path.join(root, 'target/epub-typography'), { recursive: true });
  const out = fs.mkdtempSync(path.join(root, 'target/epub-typography/run-'));
  execFileSync('cargo', ['run', '--offline', '--locked', '--example', 'validation_samples', '--', out],
    { cwd: root, timeout: 120000, stdio: 'pipe' });
  // 自分が直前に生成したEPUBだけを展開。相対パスの逸脱も拒否する。
  execFileSync('python3', ['-c', `
from pathlib import Path
from zipfile import ZipFile
import sys
root=Path(sys.argv[1])
for name in ('structure-vertical','structure-horizontal'):
 destination=root/name
 with ZipFile(root/(name+'.epub')) as archive:
  for entry in archive.infolist():
   target=(destination/entry.filename).resolve()
   if not target.is_relative_to(destination.resolve()): raise ValueError(entry.filename)
   target.parent.mkdir(parents=True,exist_ok=True)
   target.write_bytes(archive.read(entry.filename))
`, out], { timeout: 10000 });
  const executablePath = process.env.SORAEPUB_CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
  const browser = await chromium.launch({ executablePath, headless: true, args: ['--disable-gpu'] });
  const measurements = [];
  try {
    const page = await browser.newPage();
    await page.route(/^https?:/, route => route.abort());
    for (const mode of ['vertical', 'horizontal']) {
      await page.goto(pathToFileURL(path.join(out, `structure-${mode}/OEBPS/text/chapter1.xhtml`)).href);
      for (const viewport of [{ width: 600, height: 800 }, { width: 1200, height: 900 }]) {
        await page.setViewportSize(viewport);
        for (const size of [16, 24, 32]) for (const width of [4, 5, 8]) {
          const actual = await page.evaluate(async ({ size, width }) => {
            document.body.style.fontSize = size + 'px';
            const paragraphs = [...document.querySelectorAll('p')].filter(p => p.textContent.startsWith('あいう'));
            for (const p of paragraphs) Object.assign(p.style, { inlineSize: width + 'em', textIndent: '0' });
            await document.fonts.ready;
            const rows = paragraphs.map(p => {
              const vertical = getComputedStyle(p).writingMode === 'vertical-rl';
              const walker = document.createTreeWalker(p, NodeFilter.SHOW_TEXT);
              const characters = [];
              while (walker.nextNode()) {
                const node = walker.currentNode;
                if (node.parentElement.closest('rt,rp')) continue;
                let offset = 0;
                for (const char of node.data) {
                  const range = document.createRange();
                  range.setStart(node, offset); offset += char.length; range.setEnd(node, offset);
                  const rect = range.getBoundingClientRect();
                  characters.push({ char, line: vertical ? rect.x : rect.y });
                }
              }
              const lines = [];
              for (const c of characters) {
                const last = lines.at(-1);
                if (last && Math.abs(last.position - c.line) < 1) last.text += c.char;
                else lines.push({ position: c.line, text: c.char });
              }
              return { plain: characters.map(c => c.char).join(''), lines: lines.map(l => l.text),
                writing: getComputedStyle(p).writingMode, lineBreak: getComputedStyle(p).lineBreak };
            });
            const tcy = document.querySelector('.tcy'), r = tcy.getBoundingClientRect();
            const clone = tcy.parentElement.cloneNode(true);
            clone.querySelectorAll('rt,rp').forEach(e => e.remove());
            return { rows, tcy: { text: tcy.textContent, combine: getComputedStyle(tcy).textCombineUpright,
              height: r.height, width: r.width }, mixed: clone.textContent,
              rubies: [...document.querySelectorAll('ruby')].map(e => {
                const rt = e.querySelector(':scope > rt');
                const walker = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
                let base;
                while (walker.nextNode()) if (!walker.currentNode.parentElement.closest('rt,rp')) {
                  const range = document.createRange(); range.selectNodeContents(walker.currentNode);
                  base = range.getBoundingClientRect(); break;
                }
                const r = rt.getBoundingClientRect();
                return { reading: rt.textContent, side: getComputedStyle(e).rubyPosition,
                  base: { x: base.x + base.width / 2, y: base.y + base.height / 2 },
                  readingCenter: { x: r.x + r.width / 2, y: r.y + r.height / 2 } };
              }) };
          }, { size, width });
          assert.equal(actual.rows.length, 5);
          assert.deepEqual(actual.rows.map(r => r.plain), [
            'あいう「えおかきくけこ」末。', 'あいうえ、おかきくけこ。',
            'あいう……えおかきくけこ。', 'あいう――えおかきくけこ。', 'あいう漢、えおかきくけこ。',
          ]);
          for (const row of actual.rows) {
            assert.equal(row.writing, mode === 'vertical' ? 'vertical-rl' : 'horizontal-tb');
            assert.equal(row.lineBreak, 'strict');
            assert.ok(row.lines.length > 1);
            for (const line of row.lines) {
              assert.ok(!/^[、。」）]/u.test(line), JSON.stringify({ mode, size, width, row }));
              assert.ok(!/[「（]$/u.test(line), JSON.stringify({ mode, size, width, row }));
            }
            for (const token of ['……', '――']) if (row.plain.includes(token))
              assert.ok(row.lines.some(line => line.includes(token)), JSON.stringify({ mode, size, width, row }));
          }
          assert.equal(actual.tcy.text, '12');
          assert.equal(actual.tcy.combine, 'all');
          if (mode === 'vertical') assert.ok(actual.tcy.height <= size + 1);
          assert.equal(actual.mixed, '葛\u{e0100}城、12、字、……と――。');
          for (const [reading, side] of [['sky', 'under'], ['あおぞら', 'over']]) {
            const ruby = actual.rubies.find(r => r.reading === reading);
            assert.ok(ruby, reading);
            assert.equal(ruby.side, side);
            const axis = mode === 'vertical' ? 'x' : 'y';
            const direction = (mode === 'vertical') === (side === 'over') ? 1 : -1;
            assert.ok((ruby.readingCenter[axis] - ruby.base[axis]) * direction > 1,
              JSON.stringify({ mode, size, width, ruby }));
          }
          measurements.push({ mode, viewport, size, width, ...actual });
        }
      }
    }
    fs.writeFileSync(path.join(out, 'geometry.json'), JSON.stringify(measurements, null, 2));
    await require('./epub_typography_boundaries.cjs')({ page, root, out });
    console.log(`EPUB実出力: ${measurements.length}配置、装飾/ルビ境界の禁則・連続約物・IVS・縦中横を確認: ${out}`);
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
