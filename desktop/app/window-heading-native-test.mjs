// 専用試験からだけ使用。文字の矩形で窓への侵入と行頭への復帰を確認する。
export function measureWindowHeading(doc = document) {
  const heading = doc.querySelector('.window-heading'), paragraph = heading.parentElement;
  const style = doc.defaultView.getComputedStyle(heading), vertical = style.writingMode.startsWith('vertical');
  const rect = element => { const r = element.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height, right: r.right, bottom: r.bottom }; };
  const box = rect(heading), content = rect(heading.firstElementChild), body = [], title = [];
  const walker = doc.createTreeWalker(paragraph, 4), range = doc.createRange();
  while (walker.nextNode()) {
    const node = walker.currentNode;
    for (let offset = 0; offset < node.length;) {
      const length = node.textContent.codePointAt(offset) > 0xffff ? 2 : 1;
      range.setStart(node, offset); range.setEnd(node, offset + length);
      if (node.textContent.slice(offset, offset + length).trim()) {
        for (const r of range.getClientRects()) (heading.contains(node) ? title : body).push({ x: r.x, y: r.y, right: r.right, bottom: r.bottom, width: r.width, height: r.height });
      }
      offset += length;
    }
  }
  const intersects = r => r.x < box.right - .5 && r.right > box.x + .5 && r.y < box.bottom - .5 && r.bottom > box.y + .5;
  const rows = [];
  for (const r of body) {
    const position = vertical ? r.x + r.width / 2 : r.y + r.height / 2;
    let row = rows.find(row => Math.abs(row.position - position) < 1);
    if (!row) rows.push(row = { position, start: Infinity });
    row.start = Math.min(row.start, vertical ? r.y : r.x);
  }
  rows.sort((a, b) => vertical ? b.position - a.position : a.position - b.position);
  // WebKitは行送りを画面上で整数へ丸めるため、計算値だけでなく実際の本文行間を測る。
  const lines = Number(style.getPropertyValue('--window-lines')) || 2, computedPitch = parseFloat(style.lineHeight);
  const pitch = rows.length > 1 ? Math.abs(rows[0].position - rows[1].position) : computedPitch;
  const inlineEnd = vertical ? box.bottom : box.right;
  const centerError = Math.max(Math.abs(content.x + content.width / 2 - box.x - box.width / 2), Math.abs(content.y + content.height / 2 - box.y - box.height / 2));
  const titleOverflow = title.filter(r => r.x < box.x - 1 || r.y < box.y - 1 || r.right > box.right + 1 || r.bottom > box.bottom + 1).length;
  const overlapping = body.filter(intersects).length;
  const reserved = vertical ? box.width : box.height;
  const avoided = rows.slice(0, lines).every(row => row.start >= inlineEnd - .5);
  const returned = rows.length > lines && rows[lines].start < inlineEnd - pitch;
  const boxError = Math.min(Math.abs(reserved - lines * pitch), Math.abs(reserved - lines * computedPitch));
  const result = { headingText: heading.textContent, vertical, lines, pitch, computedPitch, boxError, box, content, centerError, titleOverflow, overlapping, reserved, avoided, returned, rows: rows.slice(0, lines + 1) };
  // WebKitではlh単位と計算済み行高の端数処理が異なる場合がある。
  // 箱はCSS行高または実測行送りのどちらかと一致し、回り込みは実測行数で検査する。
  if (boxError > 1 || centerError > 1 || titleOverflow || overlapping || !avoided || !returned) throw Error('窓見出しの配置: ' + JSON.stringify(result));
  return result;
}

export async function testWindowHeadings(w, invoke, wait) {
  const $ = id => document.getElementById(id), modeControl = $('mode'), originalMode = modeControl.value, result = [];
  const body = '本文は窓を避けて流れ、窓を過ぎると行頭へ戻ります。'.repeat(12);
  try {
    for (const mode of ['vertical_rl', 'horizontal_tb']) for (const lines of [2, 3]) for (const title of ['朝の庭園', '朝《あさ》の庭園', 'ABCと星😀の庭']) {
      const prefix = lines === 3 ? '3行取り' : '';
      const source = `［＃${prefix}窓中見出し］${title}［＃${prefix}窓中見出し終わり］${body}\n次の段落。`;
      modeControl.value = mode; modeControl.dispatchEvent(new Event('change')); w.load(source); await w.check(); w.showPage(0);
      for (let i = 0; i < 100; i++) { if ($('preview').contentDocument?.__sourceClickReady) break; await wait(20); }
      for (const zoom of [100, 200]) {
        $('pv-zoom-reset').click(); if (zoom === 200) for (let i = 0; i < 4; i++) $('pv-zoom-in').click();
        const doc = $('preview').contentDocument;
        doc.querySelector('p.has-window-heading').style.inlineSize = '20em';
        result.push({ mode, zoom, title, ...measureWindowHeading(doc) });
      }
      if (w.input().source !== source) throw Error('窓見出し試験で原稿が変化');
    }
  } finally {
    $('pv-zoom-reset').click(); modeControl.value = originalMode; modeControl.dispatchEvent(new Event('change'));
  }
  return result;
}
