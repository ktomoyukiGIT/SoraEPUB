import { defaults, normalizeAppearance, readAppearance, writeAppearance, APPEARANCE_KEY, editorPalette, contrast } from './appearance.mjs';
import type { EditorView } from '@codemirror/view';

export function createAppearanceController(editor: EditorView, setZoom: (zoom: number) => void, status: (message: string) => void, testMode = false, listFonts: () => Promise<string[]> = async () => []) {
    const $ = (id: string) => document.getElementById(id)!;
    // 試験用プロセスは利用者の表示設定へ読み書きしない。
    const storage = () => window.localStorage;
    let saved = defaults();
    try { if (!testMode) saved = readAppearance(storage()); } catch { /* 読めない場合は標準表示。 */ }
    let draft: typeof saved | null = null;
    const host = $('editor'), dialog = $('appearance-dialog') as HTMLDialogElement;
    const font = $('appearance-font') as HTMLSelectElement, size = $('appearance-size') as HTMLInputElement;
    let families: string[] = [], fontsReady: Promise<void> | null = null;
    function fillFonts() {
        const selected = (draft || saved).editor.fontFamily;
        font.replaceChildren(new Option('標準のフォント', ''), ...families.map(name => new Option(name, name)));
        // 以前の端末で保存した名前は勝手に捨てない。
        if (selected && !families.includes(selected)) font.add(new Option(`${selected}（${families.length ? '一覧にありません' : '保存済み'}）`, selected));
        font.value = selected;
    }
    function loadFonts() {
        if (fontsReady) return;
        font.disabled = true;
        $('appearance-font-status').textContent = 'この端末のフォントを調べています…';
        fontsReady = listFonts().then(names => {
            if (!Array.isArray(names)) throw Error('フォント一覧がありません');
            families = [...new Set(names.filter(name => typeof name === 'string' && name && normalizeAppearance({ editor: { fontFamily: name } }).editor.fontFamily === name))].sort((a, b) => a.localeCompare(b, 'ja'));
            if (!families.length) throw Error('フォント一覧が空です');
            fillFonts();
            $('appearance-font-status').textContent = 'この端末にインストールされているフォントから選べます。';
        }).catch(() => {
            fontsReady = null;
            $('appearance-font-status').textContent = 'フォント一覧を取得できませんでした。設定画面を開き直してお試しください。';
        }).finally(() => { font.disabled = false; fontsReady = null; });
    }
    const text = $('appearance-text') as HTMLInputElement, background = $('appearance-background') as HTMLInputElement;
    const systemColors = () => {
        const style = getComputedStyle(document.documentElement);
        const hex = (value: string) => /^#[0-9a-f]{3}$/i.test(value) ? '#' + [...value.slice(1)].map(c => c + c).join('') : value;
        return { text: hex(style.getPropertyValue('--ink').trim()), background: hex(style.getPropertyValue('--panel').trim()) };
    };
    let paletteKeys: string[] = [];
    function apply(value = saved) {
        const e = value.editor;
        host.style.setProperty('--editor-font-size', `${e.fontSize}px`);
        host.style.setProperty('--editor-font', e.fontFamily ? `${JSON.stringify(e.fontFamily)}, var(--font)` : 'var(--font)');
        paletteKeys.forEach(k => host.style.removeProperty(k));
        paletteKeys = [];
        if (e.textColor || e.backgroundColor) {
            const base = systemColors(), palette = editorPalette(e.textColor || base.text, e.backgroundColor || base.background);
            for (const [key, value] of Object.entries(palette)) host.style.setProperty(key, value as string);
            paletteKeys = Object.keys(palette);
        }
        editor.requestMeasure();
        setZoom(value.previewZoom);
        $('pv-zoom-value').textContent = `${value.previewZoom}%`;
        ($('pv-zoom-out') as HTMLButtonElement).disabled = value.previewZoom <= 50;
        ($('pv-zoom-in') as HTMLButtonElement).disabled = value.previewZoom >= 300;
    }
    function fill() {
        const e = draft!.editor, base = systemColors();
        fillFonts(); size.value = String(e.fontSize);
        text.value = e.textColor || base.text; background.value = e.backgroundColor || base.background;
        $('appearance-text-state').textContent = e.textColor ? '指定色' : '標準';
        $('appearance-background-state').textContent = e.backgroundColor ? '指定色' : '標準';
        $('appearance-contrast').textContent = contrast(text.value, background.value) < 4.5 ? '文字と背景の色が近く、読みにくくなる可能性があります。' : '';
    }
    function preview() { apply(draft!); fill(); }
    function persist(value: typeof saved) {
        try { saved = testMode ? normalizeAppearance(value) : writeAppearance(storage(), value); return true; }
        catch { status('表示設定を保存できませんでした。保存先の空き容量や利用権限を確認してください'); return false; }
    }
    function open() {
        if (document.querySelector('dialog[open]')) return;
        draft = normalizeAppearance(saved); fill(); dialog.showModal(); font.focus(); loadFonts();
    }
    function cancel() { draft = null; apply(); dialog.close(); editor.focus(); }
    dialog.addEventListener('cancel', e => { e.preventDefault(); cancel(); });
    $('appearance-cancel').onclick = cancel;
    ($('appearance-form') as HTMLFormElement).onsubmit = e => {
        e.preventDefault();
        if (!draft || !persist({ ...draft, previewZoom: saved.previewZoom })) return;
        draft = null; apply(); dialog.close(); editor.focus();
    };
    font.onchange = () => { if (draft) { draft.editor.fontFamily = font.value; apply(draft); } };
    size.oninput = () => { if (draft && size.validity.valid && size.value !== '') { draft.editor.fontSize = Number(size.value); apply(draft); } };
    text.oninput = () => { draft!.editor.textColor = text.value; preview(); };
    background.oninput = () => { draft!.editor.backgroundColor = background.value; preview(); };
    $('appearance-text-reset').onclick = () => { draft!.editor.textColor = null; preview(); };
    $('appearance-background-reset').onclick = () => { draft!.editor.backgroundColor = null; preview(); };
    $('appearance-reset').onclick = () => { draft!.editor = defaults().editor; preview(); };
    $('btn-appearance').onclick = open;
    for (const [id, change] of [['pv-zoom-out', -25], ['pv-zoom-in', 25], ['pv-zoom-reset', 0]] as const) {
        $(id).onclick = () => {
            const value = normalizeAppearance({ ...saved, previewZoom: change ? saved.previewZoom + change : 100 });
            if (persist(value)) apply();
        };
    }
    window.addEventListener('storage', e => {
        if (testMode || (e.key !== APPEARANCE_KEY && e.key !== null)) return;
        saved = readAppearance(storage());
        // 他窓で保存された設定を採用する。編集中の草稿は保存/取消まで維持。
        if (!draft) apply();
    });
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => { apply(draft || saved); if (draft) fill(); });
    apply();
    return { open };
}
