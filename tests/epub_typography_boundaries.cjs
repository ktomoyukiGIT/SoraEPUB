// 既存のEPUB実出力試験から呼ぶ。自作原稿以外のファイルは変更しない。
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { execFileSync } = require('node:child_process');
const assert = require('node:assert/strict');

module.exports = async function boundaries({ page, root, out }) {
  const source = fs.readFileSync(path.join(root, 'tests/fixtures/typography_boundaries.txt'), 'utf8') +
    [2, 3].map(lines => `［＃${lines}行取り窓中見出し］朝《あさ》の庭［＃${lines}行取り窓中見出し終わり］` +
      '本文は窓を避けて流れ、窓を過ぎると行頭へ戻ります。'.repeat(12)).join('\n') + '\n';
  const { measureWindowHeading } = await import(pathToFileURL(path.join(root, 'desktop/app/window-heading-native-test.mjs')));
  const gif = Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==', 'base64');
  const result = { source, configurations: [], failures: [], scope: 'Chrome / generated EPUB XHTML and CSS' };
  const expected = [
    '圏点青空、続く本文です。', '左圏点青空、続く本文です。',
    '両側青空文庫、長い読みと本文です。',
    '混植葛\u{e0100}城、漢字、12、本文の数字1234はそのままです。',
    '割注前文（山の説明川の説明）後の本文です。',
    '横組漢字 ABC 123の後です。',
  ];
  try {
    for (const mode of ['vertical', 'horizontal']) {
      const name = `boundaries-${mode}`, epub = path.join(out, name + '.epub');
      const input = { title: '自作の組版境界確認', identifier: `urn:soraepub:typography:${mode}`,
        source, writing_mode: mode === 'vertical' ? 'vertical_rl' : 'horizontal_tb',
        metadata: { languages: ['ja'] },
        assets: [{ path: 'art.gif', media_type: 'image/gif', data: [...gif] }] };
      const inputPath = path.join(out, name + '.input.json');
      fs.writeFileSync(inputPath, JSON.stringify(input));
      execFileSync('cargo', ['run', '--offline', '--locked', '--example', 'reader_check', '--', inputPath, epub],
        { cwd: root, timeout: 120000, stdio: 'pipe' });
      execFileSync('python3', ['-c', `
from pathlib import Path
from zipfile import ZipFile
import sys
destination=Path(sys.argv[2]).resolve()
with ZipFile(sys.argv[1]) as archive:
 for entry in archive.infolist():
  target=(destination/entry.filename).resolve()
  if not target.is_relative_to(destination): raise ValueError(entry.filename)
  target.parent.mkdir(parents=True,exist_ok=True)
  target.write_bytes(archive.read(entry.filename))
`, epub, path.join(out, name)], { timeout: 10000 });
      assert.equal(fs.readFileSync(path.join(out, name, 'OEBPS/styles/book.css'), 'utf8'),
        fs.readFileSync(path.join(root, 'crates/soraepub-core/src/render/book.css'), 'utf8'));
      for (const viewport of [{ width: 600, height: 800 }, { width: 1200, height: 900 }]) {
        await page.setViewportSize(viewport);
        for (const size of [16, 24, 32]) for (const width of [8, 12]) {
          const context = { mode, viewport, size, width };
          try {
            await page.goto(pathToFileURL(path.join(out, name, 'OEBPS/text/chapter1.xhtml')).href);
            await page.evaluate(async ({ size, width }) => {
              document.body.style.fontSize = size + 'px';
              document.body.style.padding = '16px';
              document.querySelectorAll('section > p').forEach(p => {
                p.style.inlineSize = width + 'em'; p.style.textIndent = '0';
              });
              await document.fonts.ready;
              await Promise.all([...document.images].map(i => i.decode()));
            }, { size, width });
            const actual = await page.evaluate(() => {
              const rect = e => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; };
              const plain = e => { const clone = e.cloneNode(true); clone.querySelectorAll('rt,rp').forEach(r => r.remove()); return clone.textContent; };
              const paragraphs = [...document.querySelectorAll('section > p')];
              const paired = paragraphs.find(p => p.textContent.startsWith('両側'));
              return {
                paragraphs: paragraphs.slice(0, 6).map(plain),
                marks: [...document.querySelectorAll('.emphasis')].map(e => ({ style: getComputedStyle(e).textEmphasisStyle,
                  side: getComputedStyle(e).textEmphasisPosition, ruby: e.querySelector('ruby')?.textContent || e.closest('ruby')?.textContent })),
                paired: [...paired.querySelectorAll('ruby')].map(e => {
                  const rt = e.querySelector(':scope > rt');
                  const walker = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); let base;
                  while (walker.nextNode()) if (!walker.currentNode.parentElement.closest('rt,rp')) {
                    const range = document.createRange(); range.selectNodeContents(walker.currentNode); base = rect(range); break;
                  }
                  return { reading: rt.textContent, side: getComputedStyle(e).rubyPosition, base, rt: rect(rt) };
                }),
                warichu: [...document.querySelectorAll('.warichu-line')].map(e => ({ plain: plain(e), rect: rect(e) })),
                gaiji: [...document.querySelectorAll('img.gaiji')].map(e => {
                  const r = rect(e), style = getComputedStyle(e);
                  // 横組み装飾は画像と隣接文字が別spanになる場合がある。
                  const walker = document.createTreeWalker(e.closest('p'), NodeFilter.SHOW_TEXT);
                  let node;
                  while (walker.nextNode()) {
                    const candidate = walker.currentNode;
                    if (candidate.compareDocumentPosition(e) & Node.DOCUMENT_POSITION_PRECEDING) break;
                    if (candidate.data && !candidate.parentElement.closest('rt,rp')) node = candidate;
                  }
                  const range = document.createRange(); range.setStart(node, node.length - 1); range.setEnd(node, node.length);
                  const neighbor = rect(range);
                  return { rect: r, neighbor, fontSize: parseFloat(style.fontSize), mode: style.writingMode, align: style.verticalAlign, loaded: e.complete && e.naturalWidth > 0 };
                }),
                tcy: [...document.querySelectorAll('.tcy')].map(e => ({ text: e.textContent, rect: rect(e), size: parseFloat(getComputedStyle(e).fontSize),
                  mode: getComputedStyle(e).writingMode, combine: getComputedStyle(e).textCombineUpright })),
                numbers: [...document.querySelectorAll('.auto-number')].map(e => ({ text: e.textContent, rect: rect(e),
                  size: parseFloat(getComputedStyle(e).fontSize), mode: getComputedStyle(e).writingMode,
                  combine: getComputedStyle(e).textCombineUpright })),
                table: { mode: getComputedStyle(document.querySelector('table')).writingMode,
                  rows: [...document.querySelectorAll('table tr')].map(e => [...e.children].map(c => plain(c).trim())) },
                noteLinks: [...document.querySelectorAll('a.note-ref')].map(e => ({ href: e.getAttribute('href'), text: e.textContent,
                  type: e.getAttributeNS('http://www.idpf.org/2007/ops', 'type') })),
                links: [...document.querySelectorAll('a[href]')].map(e => {
                  const url = new URL(e.getAttribute('href'), location.href);
                  return { href: e.getAttribute('href'), exists: url.pathname === location.pathname && !!document.getElementById(url.hash.slice(1)) };
                }),
              };
            });
            result.configurations.push({ ...context, ...actual });
            assert.deepEqual(actual.paragraphs, expected);
            assert.equal(actual.marks[0].style, 'sesame');
            assert.equal(actual.marks[0].side, 'over');
            assert.equal(actual.marks[1].style, 'open circle');
            assert.equal(actual.marks[1].side, 'under left');
            assert.ok(actual.marks.slice(0, 2).every(m => m.ruby?.includes('あおぞら')));
            for (const [reading, side] of [['あおぞらぶんこのとしょしつ', 'over'], ['blue sky public library', 'under']]) {
              const ruby = actual.paired.find(r => r.reading === reading && r.side === side); assert.ok(ruby, reading);
              const axis = mode === 'vertical' ? 'x' : 'y', extent = mode === 'vertical' ? 'w' : 'h';
              const direction = (mode === 'vertical') === (side === 'over') ? 1 : -1;
              assert.ok((ruby.rt[axis] + ruby.rt[extent] / 2 - ruby.base[axis] - ruby.base[extent] / 2) * direction > 1);
            }
            assert.deepEqual(actual.warichu.map(l => l.plain), ['山の説明', '川の説明']);
            const [a, b] = actual.warichu.map(l => l.rect);
            assert.ok(mode === 'vertical' ? Math.abs(a.y - b.y) < 1 && a.x > b.x : Math.abs(a.x - b.x) < 1 && a.y < b.y);
            assert.equal(actual.gaiji.length, 3);
            for (const g of actual.gaiji) {
              assert.ok(g.loaded); assert.ok(Math.abs(g.rect.w - g.fontSize) < .1 && Math.abs(g.rect.h - g.fontSize) < .1);
              if (g.mode === 'vertical-rl') {
                assert.equal(g.align, 'baseline');
                assert.ok(Math.abs(g.rect.x + g.rect.w / 2 - g.neighbor.x - g.neighbor.w / 2) < .65, JSON.stringify(g));
              } else assert.equal(g.align, 'middle');
            }
            assert.equal(actual.tcy.length, 3);
            for (const t of actual.tcy) {
              assert.equal(t.text, '12'); assert.equal(t.combine, 'all');
              if (t.mode === 'vertical-rl') assert.ok(t.rect.h <= t.size + 1);
            }
            assert.equal(actual.table.mode, 'horizontal-tb');
            assert.deepEqual(actual.table.rows, [['項目', '説明'], ['ルビ', '青空'], ['外字', '漢字']]);
            assert.deepEqual(actual.numbers.map(n => n.text), ['1', '2', '1', '2']);
            for (const n of actual.numbers) if (n.mode === 'vertical-rl') {
              assert.equal(n.combine, 'all'); assert.ok(n.rect.h <= n.size + 1);
            }
            assert.equal(actual.noteLinks.length, 2);
            assert.ok(actual.noteLinks.every(l => l.type === 'noteref'));
            assert.ok(actual.links.length >= 4 && actual.links.every(l => l.exists));
            const windows = [];
            for (const lines of [2, 3]) {
              const measured = await page.evaluate(measureWindowHeading); assert.equal(measured.lines, lines);
              windows.push(measured); await page.locator('p.has-window-heading').first().evaluate(e => e.remove());
            }
            result.configurations.at(-1).windows = windows;
            if (size === 24 && width === 8 && viewport.width === 600) {
              // 縦組み全体は負のx側へ長く流れる。要素の自動スクロールで
              // 空白画像にならないよう、実EPUBの段落とCSSを残して単独撮影。
              const shots = await page.locator('section > p').evaluateAll(ps => ps.slice(0, 6).map(p => p.outerHTML));
              for (const [index, label] of [[0, 'ruby-emphasis'], [1, 'ruby-left-emphasis'], [2, 'long-paired-ruby'], [4, 'warichu-ruby']]) {
                await page.evaluate(async html => {
                  document.body.innerHTML = html; window.scrollTo(0, 0); await document.fonts.ready;
                }, shots[index]);
                await page.locator('body > p').screenshot({ path: path.join(out, `${mode}-${label}.png`) });
              }
            }
          } catch (error) { result.failures.push({ ...context, error: error.stack }); }
        }
      }
    }
  } finally { fs.writeFileSync(path.join(out, 'boundaries.json'), JSON.stringify(result, null, 2)); }
  assert.deepEqual(result.failures, [], `境界試験失敗: ${path.join(out, 'boundaries.json')}`);
  console.log(`日本語組版の境界: ${result.configurations.length}配置、圏点/ルビ・両側長ルビ・割り注・窓見出し・外字・縦中横・表・注: ${out}`);
};
