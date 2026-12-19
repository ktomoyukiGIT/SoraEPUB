// --smoke-test の専用プロセス内だけで実行。表示設定の永続領域は変更しない。
export async function testAppearance(w, invoke, wait) {
  const $ = id => document.getElementById(id), key = 'soraepub.appearance.v1';
  const originalStored = localStorage.getItem(key), originalMode = $('mode').value;
  const source = '設定確認《せっていかくにん》の本文。\n\n別の段落。\n［＃改ページ］\n次のページ。';
  const ready = async (previousDocument = null) => {
    for (let i = 0; i < 100; i++) {
      const doc = $('preview').contentDocument;
      // srcdoc切替直後に残る旧Documentのreadyフラグを見て計測しない。
      if (doc && doc !== previousDocument && doc.__sourceClickReady) { await doc.fonts?.ready; return; }
      await wait(20);
    }
    throw Error('表示設定試験のプレビューが開けない');
  };
  const size = () => getComputedStyle(document.querySelector('.cm-content')).fontSize;
  const initialPreview = $('preview').contentDocument;
  w.load(source); await w.check(); await ready(initialPreview);
  const input = JSON.stringify(w.input());
  $('btn-appearance').click();
  for (let i = 0; i < 400 && ($('appearance-font').disabled || $('appearance-font').options.length < 2); i++) await wait(25);
  const fonts = $('appearance-font');
  if (fonts.disabled || fonts.options.length < 2) throw Error('端末フォントの選択一覧');
  fonts.selectedIndex = 1; fonts.dispatchEvent(new Event('change'));
  if (!getComputedStyle(document.querySelector('.cm-scroller')).fontFamily.includes(fonts.value)) throw Error('選択フォントがエディタへ未反映');
  $('appearance-size').value = '28'; $('appearance-size').dispatchEvent(new Event('input'));
  for (const [id, value] of [['appearance-text', '#e9e3d6'], ['appearance-background', '#16202c']]) {
    $(id).value = value; $(id).dispatchEvent(new Event('input'));
  }
  if (size() !== '28px') throw Error('エディタ文字サイズ');
  $('appearance-form').requestSubmit();
  if ($('appearance-dialog').open) throw Error('表示設定を保存できない');
  w.load(source); if (size() !== '28px') throw Error('原稿切替で表示設定が失われた');
  $('btn-appearance').click(); $('appearance-reset').click(); $('appearance-cancel').click();
  if (size() !== '28px') throw Error('表示設定取消');
  if (JSON.stringify(w.input()) !== input) throw Error('表示設定で原稿・書誌が変化');
  for (const mode of ['vertical_rl', 'horizontal_tb']) {
    $('mode').value = mode; $('mode').dispatchEvent(new Event('change')); await w.check();
    const previousPreview = $('preview').contentDocument; w.showPage(0); await ready(previousPreview);
    const originals = w.pages.map(p => new XMLSerializer().serializeToString(p.doc));
    $('pv-zoom-reset').click();
    const textSize = () => parseFloat($('preview').contentWindow.getComputedStyle($('preview').contentDocument.querySelector('p')).fontSize);
    const baseSize = textSize();
    const advance = () => {
      const d = $('preview').contentDocument, r = d.createRange(), node = [...d.querySelector('p').childNodes].find(n => n.nodeType === 3 && n.textContent.trim());
      // 単一文字のRangeは16px時に17pxへ丸められるWebKitがある。
      // 同じ5%基準で4文字の連続寸法を測り、端の1pxの影響を減らす。
      if (node.textContent.length < 4) throw Error('倍率試験の測定用文字が不足');
      r.setStart(node, 0); r.setEnd(node, 4);
      // 狭い画面で列・行をまたいでも、外接矩形の空白を文字寸法へ数えない。
      return [...r.getClientRects()].filter(box => box.width > 0 && box.height > 0)
        .reduce((total, box) => total + (mode === 'vertical_rl' ? box.height : box.width), 0);
    };
    const baseAdvance = advance();
    for (let i = 0; i < 4; i++) $('pv-zoom-in').click();
    if (Math.abs(textSize() / baseSize - 2) > .02 || $('pv-zoom-value').textContent !== '200%') throw Error('プレビュー拡大 '+textSize());
    await $('preview').contentDocument.fonts?.ready;
    const scaledAdvance = advance();
    if (!Number.isFinite(baseAdvance) || !Number.isFinite(scaledAdvance) || baseAdvance <= 0 || Math.abs(scaledAdvance / baseAdvance - 2) > .05) throw Error('文字の描画寸法が拡大されていない '+JSON.stringify({mode,characters:4,baseAdvance,scaledAdvance,baseSize,currentSize:textSize(),fontStatus:$('preview').contentDocument.fonts?.status}));
    if (getComputedStyle($('preview')).transform !== 'none') throw Error('iframeが画像として拡大されている');
    w.follow(2);
    if (!$('preview').contentDocument.querySelector('.soraepub-follow-target')) throw Error('追随先の目印');
    for (let i = 0; i < 100 && $('preview').contentDocument.querySelector('.soraepub-follow-target'); i++) await wait(25);
    if ($('preview').contentDocument.querySelector('.soraepub-follow-target')) throw Error('追随目印が消えない');
    const firstPage = $('preview').contentDocument; w.showPage(1); await ready(firstPage);
    if (Math.abs(textSize() / baseSize - 2) > .02) throw Error('ページ切替で倍率消失');
    if (w.pages.some((p, i) => new XMLSerializer().serializeToString(p.doc) !== originals[i])) throw Error('表示用マーカー/倍率が原本へ混入');
    $('pv-zoom-reset').click(); if (Math.abs(textSize() / baseSize - 1) > .02) throw Error('100%復帰');
  }
  await w.save(); const saved = await invoke('smoke_workspace', { action: 'load-saved-project' });
  if (JSON.stringify(saved.project).includes('previewZoom') || saved.project.source !== source) throw Error('表示設定の保存ファイル混入');
  $('btn-appearance').click(); $('appearance-reset').click(); $('appearance-form').requestSubmit();
  $('mode').value = originalMode; $('mode').dispatchEvent(new Event('change'));
  if (localStorage.getItem(key) !== originalStored) throw Error('試験が利用者の表示設定を書き換えた');
}
