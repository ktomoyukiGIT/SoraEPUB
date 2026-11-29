// アプリだけの表示設定。Book / 原稿 / 作業バックアップへは渡さない。
export const APPEARANCE_KEY = 'soraepub.appearance.v1';
export const defaults = () => ({ previewZoom: 100, editor: { fontFamily: '', fontSize: 16, textColor: null, backgroundColor: null } });
const color = value => typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value) ? value.toLowerCase() : null;
const number = (value, min, max, fallback) => typeof value === 'number' && Number.isFinite(value) ? Math.round(Math.max(min, Math.min(max, value))) : fallback;
export function normalizeAppearance(value) {
  const d = defaults(), e = value?.editor;
  return {
    previewZoom: number(value?.previewZoom, 50, 300, d.previewZoom),
    editor: {
      fontFamily: typeof e?.fontFamily === 'string' && e.fontFamily.length <= 100 && !/[;{}<>\r\n]/.test(e.fontFamily) ? e.fontFamily.trim() : '',
      fontSize: number(e?.fontSize, 12, 72, d.editor.fontSize),
      textColor: color(e?.textColor), backgroundColor: color(e?.backgroundColor)
    }
  };
}
export function readAppearance(storage) {
  try { return normalizeAppearance(JSON.parse(storage.getItem(APPEARANCE_KEY))); }
  catch { return defaults(); }
}
export function writeAppearance(storage, value) {
  const clean = normalizeAppearance(value);
  storage.setItem(APPEARANCE_KEY, JSON.stringify(clean));
  return clean;
}
const rgb = hex => hex.slice(1).match(/../g).map(c => parseInt(c, 16));
const mix = (a, b, amount) => '#' + rgb(a).map((c, i) => Math.round(c + (rgb(b)[i] - c) * amount).toString(16).padStart(2, '0')).join('');
const luminance = hex => rgb(hex).map(c => { c /= 255; return c <= .04045 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4; }).reduce((sum, c, i) => sum + c * [.2126, .7152, .0722][i], 0);
export const contrast = (a, b) => (Math.max(luminance(a), luminance(b)) + .05) / (Math.min(luminance(a), luminance(b)) + .05);
function readable(ink, bg) {
  const end = contrast('#000000', bg) > contrast('#ffffff', bg) ? '#000000' : '#ffffff';
  for (let i = 0; i <= 20; i++) { const candidate = mix(ink, end, i / 20); if (contrast(candidate, bg) >= 4.5) return candidate; }
  return end;
}
export function editorPalette(ink, bg) {
  return {
    '--ink': ink, '--panel': bg, '--bg': mix(bg, ink, .04), '--muted': readable(mix(ink, bg, .3), bg),
    '--line': mix(bg, ink, .25), '--sel': mix(bg, ink, .18), '--ff-bg': mix(bg, ink, .1),
    '--accent': readable(ink, bg), '--annot': readable('#1f5fa8', bg), '--ruby': readable('#2e7d32', bg), '--note': readable('#b45309', bg)
  };
}
