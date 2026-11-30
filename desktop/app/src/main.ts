import { protectFileDrops } from './editor-drag';
import { createAppearanceController } from './appearance-controller';
import { createWorkspaceState } from './workspace-state';
import { createPreviewController } from './preview-controller';
import { createProjectController } from './project-controller';
import { createRecovery } from './recovery.mjs';
import { searchController } from './search-controller';
import { createEditor, resetDoc } from './editor';
import { openSearchPanel, closeSearchPanel } from '@codemirror/search';
import { undo, redo, isolateHistory } from '@codemirror/commands';
import { EditorView } from '@codemirror/view';
import palette from './palette.json';
import { annotationEdit } from './annotation-model.mjs';
import { noteEdit, requestNote } from './notes-ui';
import { requestMetadata } from './metadata-dialog';
import { requestAnnotation } from './annotation-dialog';
import { requestImageGaiji } from './image-gaiji-dialog';
import { requestTable } from './table-dialog';
// 共通の表示と共有状態
const $ = (id: string) => document.getElementById(id)!;
const invoke = (command: string, args: any = {}) => (window as any).__TAURI__.core.invoke(command, args);
const state = createWorkspaceState();
let statusText = '', statusStart = 0;
const status = (s: string) => {
    statusText = s;
    statusStart = /(読み込|選択|準備|保存しています|調べています|作成)/.test(s) ? performance.now() : 0;
    $('status-msg').textContent = s;
};
setInterval(() => {
    if (statusStart)
        $('status-msg').textContent = `${statusText}（経過 ${Math.floor((performance.now() - statusStart) / 1000)}秒）`;
}, 1000);
window.addEventListener('soraepub-progress', (e: any) => {
    if (state.opening || state.saving)
        status(e.detail);
});
const input = () => ({
    ...state.book, source: editor.state.doc.toString(), assets: state.assets.filter(a => !a.native)
});
function title() {
    ($('chapter-split') as HTMLInputElement).checked = !!state.book.metadata.split_at_large_headings;
    $('doc-name').textContent = state.name;
    $('doc-name').classList.toggle('dirty', state.dirty);
    invoke('document_title', { title: (state.dirty ? '● ' : '') + state.name }).catch(() => {
    });
}
function cursor(navigate = false) {
    const p = editor.state.selection.main.head, l = editor.state.doc.lineAt(p);
    $('pos').textContent = `${l.number} 行・${p - l.from + 1} 桁`;
    if (navigate && !state.suppressFollow && ($('pv-follow') as HTMLInputElement).checked)
        follow(l.number - 1);
}
function changed() {
    state.editRevision++;
    state.recovery?.changed();
    if (!$('find-window').hidden)
        searchUI.update();
    state.pendingLine = null;
    state.dirty = true;
    state.generation++;
    title();
    clearTimeout(state.timer);
    if (($('pv-auto') as HTMLInputElement).checked)
        state.timer = setTimeout(check, 400);
    else
        status('原稿が変わりました。更新を押してください');
}
// エディタとコントローラーの接続
protectFileDrops(window);
const editor = createEditor($('editor'), { onChange: changed, onCursor: cursor }, [{ key: 'Mod-s', run: () => {
            save();
            return true;
        } }, { key: 'Mod-Shift-s', run: () => {
            save(true);
            return true;
        } }, { key: 'Mod-r', run: () => {
            ruby();
            return true;
        } }]);
const searchUI = searchController(editor, $('find-window'));
cursor();
// 画面の組立てとコントローラー間の連携。状態はコピーせず共有する。
const { check, showColophon, follow, showPage, setZoom } = createPreviewController(state, {
    $, invoke, editor, status, go, goPosition, editMetadata
});
const { refreshImageFolder, save, open, exportBook } = createProjectController(state, {
    $, invoke, editor, status, ready: () => recoveryReady, input, title, check
});
// モジュール全体の初期化をIPC待ちで止めない（WebKitの動的importとの競合を避ける）。
const appearanceReady = invoke('application_test_mode').then(testMode => createAppearanceController(editor, setZoom, status, testMode, () => invoke('font_families')));
// 原稿の移動・注記入力
function go(line: number, followPreview = true) {
    state.suppressFollow = !followPreview;
    const l = editor.state.doc.line(Math.max(1, Math.min(line, editor.state.doc.lines)));
    editor.dispatch({ selection: { anchor: l.from, head: l.to }, effects: EditorView.scrollIntoView(l.from, { y: 'center' }) });
    editor.focus();
    state.suppressFollow = false;
}
function insert(before: string, after = '') {
    const sel = editor.state.selection.main, text = before + editor.state.sliceDoc(sel.from, sel.to) + after;
    editor.dispatch({
        changes: {
            from: sel.from, to: sel.to, insert: text
        }, selection: { anchor: sel.from + text.length }, userEvent: 'input', annotations: isolateHistory.of('full')
    });
    editor.focus();
}
function ask(title: string, fields: {
    label: string;
    value?: string;
}[]): Promise<string[] | null> {
    return new Promise(resolve => {
        const d = document.createElement('dialog');
        d.className = 'dlg';
        const h = document.createElement('h2');
        h.textContent = title;
        d.append(h);
        if (title === '書誌・書き出し') {
            const note = document.createElement('p');
            note.className = 'note';
            note.textContent = `本文 ${editor.state.doc.length.toLocaleString()}字・画像 ${state.assets.length}枚。書誌はEPUBと保存ファイルに反映されます。書名・著者は空欄でも使えます。`;
            d.append(note);
        }
        const inputs = fields.map(f => {
            const l = document.createElement('label');
            l.className = 'field';
            const s = document.createElement('span');
            s.textContent = f.label;
            const i = document.createElement('input');
            i.value = f.value || '';
            if (f.label === '発行日')
                i.type = 'date';
            if (f.label.startsWith('表紙')) {
                const list = document.createElement('datalist');
                list.id = 'cover-images';
                for (const path of new Set([...state.assets.map(a => a.path), ...state.candidates.map(c => c.path)])) {
                    const o = document.createElement('option');
                    o.value = path;
                    list.append(o);
                }
                d.append(list);
                i.setAttribute('list', list.id);
            }
            l.append(s, i);
            d.append(l);
            return i;
        });
        const buttons = document.createElement('div');
        buttons.className = 'buttons';
        for (const [label, ok] of [['戻る', false], ['決定', true]] as const) {
            const b = document.createElement('button');
            b.textContent = label;
            b.onclick = () => {
                resolve(ok ? inputs.map(i => i.value) : null);
                d.close();
                d.remove();
            };
            buttons.append(b);
        }
        d.append(buttons);
        d.oncancel = () => {
            resolve(null);
            d.remove();
        };
        document.body.append(d);
        d.showModal();
        h.style.cursor = 'move';
        h.onpointerdown = e => {
            const rect = d.getBoundingClientRect(), x = e.clientX, y = e.clientY;
            d.style.margin = '0';
            d.style.left = rect.left + 'px';
            d.style.top = rect.top + 'px';
            h.setPointerCapture(e.pointerId);
            h.onpointermove = m => {
                d.style.left = Math.max(0, Math.min(innerWidth - d.offsetWidth, rect.left + m.clientX - x)) + 'px';
                d.style.top = Math.max(0, Math.min(innerHeight - d.offsetHeight, rect.top + m.clientY - y)) + 'px';
            };
            h.onpointerup = () => {
                h.onpointermove = null;
            };
        };
        inputs[0]?.focus();
    });
}
async function ruby() {
    const sel = editor.state.selection.main, source = editor.state.doc.toString();
    if (sel.empty) {
        status('先にルビを付ける文字を選んでください');
        return;
    }
    const r = await ask('ルビ', [{ label: '読み' }]);
    if (!r)
        return;
    if (editor.state.doc.toString() !== source) {
        status('原稿が変わりました。選び直してください');
        return;
    }
    if (!r[0] || /[\n\r《》]/.test(r[0])) {
        status('読みを一行で入力してください');
        return;
    }
    editor.dispatch({ selection: sel });
    insert('｜', `《${r[0]}》`);
}
async function annotate(item: any) {
    if (item.action === 'table') {
        const doc = editor.state.doc, sel = editor.state.selection.main;
        try {
            const edit = await requestTable(doc.toString(), sel.from, sel.to);
            if (!edit) {
                editor.focus();
                return;
            }
            if (editor.state.doc !== doc) {
                status('原稿が変わりました。表を入れる場所を選び直してください');
                return;
            }
            editor.dispatch({
                changes: edit, selection: { anchor: edit.from + edit.insert.length }, userEvent: 'input', annotations: isolateHistory.of('full')
            });
            editor.focus();
        }
        catch (e) {
            status((e as Error).message);
            editor.focus();
        }
        return;
    }
    if (item.action === 'linked-note') {
        const doc = editor.state.doc, sel = editor.state.selection.main, result = await requestNote();
        if (!result)
            return;
        if (editor.state.doc !== doc) {
            status('原稿が変わりました。選び直してください');
            return;
        }
        try {
            const edit = noteEdit(doc.toString(), sel.to, result.kind, result.body);
            editor.dispatch({
                changes: edit.changes, selection: { anchor: sel.to + edit.ref.length }, userEvent: 'input', annotations: isolateHistory.of('full')
            });
            editor.focus();
        }
        catch (e) {
            status(String(e));
        }
        return;
    }
    if (item.action === 'image-gaiji') {
        const doc = editor.state.doc, sel = editor.state.selection.main, revision = state.editRevision;
        try {
            const markup = await requestImageGaiji(doc.toString(), sel.from, sel.to, [...new Set([...state.assets.map(a => a.path), ...state.candidates.map(c => c.path)])], {
                list: async () => {
                    const result = await invoke('list_project_images');
                    const folder = await invoke('current_image_folder');
                    return {
                        paths: (result?.files || []).map(f => f.path), folder: typeof folder === 'string' ? folder : null, skipped: result?.skipped || 0
                    };
                },
                read: async (path) => {
                    const asset = state.assets.find(a => a.path === path && !a.native);
                    return asset ? new Uint8Array(asset.data) : new Uint8Array(await invoke('read_project_image', { path }));
                }
            });
            if (markup === null) {
                editor.focus();
                return;
            }
            if (editor.state.doc !== doc || state.editRevision !== revision) {
                status('本の内容が変わりました。画像外字を入れる場所を選び直してください');
                return;
            }
            editor.dispatch({
                changes: {
                    from: sel.from, to: sel.to, insert: markup
                }, selection: { anchor: sel.from + markup.length }, userEvent: 'input', annotations: isolateHistory.of('full')
            });
            editor.focus();
        }
        catch (e) {
            status((e as Error).message);
            editor.focus();
        }
        return;
    }
    if (item.label === 'ルビ') {
        await ruby();
        return;
    }
    const doc = editor.state.doc, selection = editor.state.selection.main, source = doc.toString();
    try {
        const spec = item.action ? await requestAnnotation(item.action, { label: source.slice(selection.from, selection.to) }) : {
            kind: item.kind || 'inline', before: item.before, after: item.after
        };
        if (!spec) {
            editor.focus();
            return;
        }
        if (editor.state.doc !== doc) {
            status('原稿が変わりました。注記を付ける場所を選び直してください');
            return;
        }
        const edit = annotationEdit(source, selection.from, selection.to, spec);
        const head = edit.from + (selection.empty && spec.kind === 'inline' ? spec.before.length : selection.empty && spec.kind === 'range' ? spec.before.length + 1 : edit.insert.length);
        editor.dispatch({
            changes: edit, selection: { anchor: head }, userEvent: 'input', annotations: isolateHistory.of('full')
        });
        editor.focus();
    }
    catch (e) {
        status((e as Error).message);
        editor.focus();
    }
}
// 注記パレット
const groups = new Map<string, any[]>();
for (const item of palette) {
    if (!groups.has(item.category))
        groups.set(item.category, []);
    groups.get(item.category)!.push(item);
}
let shortcut = 0;
const codes = [...'1234567890'].map(x => 'Digit' + x).concat([...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'].map(x => 'Key' + x), Array.from({ length: 12 }, (_, i) => `F${i + 1}`));
for (const [category, items] of groups) {
    const d = document.createElement('details');
    d.open = ['ルビ・文字装飾', '見出し・章・改ページ'].includes(category);
    const s = document.createElement('summary');
    s.textContent = category;
    d.append(s);
    const hint = document.createElement('p');
    hint.className = 'palette-note';
    hint.textContent = category === '表' ? '選択した行をタブ区切りの表にします。未選択なら現在行の前に挿入します。' : category === '字下げ・配置' ? '行全体に付けます。「…」で字数や範囲を指定します。' : category === '見出し・章・改ページ' ? '見出しは1行に、章・改ページは独立した行に挿入します。' : category === '割り注・小書き' ? '割り注は自動で二行に分けます。分割位置を指定する場合は、内側に［＃改行］を入れてください。' : '選択した文字に付けます。「…」で内容を指定します。';
    d.append(hint);
    for (const item of items) {
        const b = document.createElement('button');
        b.className = 'pal';
        b.dataset.annotation = item.action || item.label;
        b.textContent = item.label;
        const key = document.createElement('span');
        key.className = 'key';
        const code = item.shortcut === false ? undefined : codes[item.action === 'image-gaiji' ? palette.filter(p => p.shortcut !== false).length - 1 : shortcut++];
        key.textContent = item.label === 'ルビ' ? (/Mac/.test(navigator.platform) ? '⌘R' : 'Ctrl+R') : code ? (/Mac/.test(navigator.platform) ? '⌃⌥' : 'Ctrl+Alt+') + code.replace('Digit', '').replace('Key', '') : '';
        if (code)
            document.addEventListener('keydown', e => {
                if (!e.isComposing && !document.querySelector('dialog[open]') && e.ctrlKey && e.altKey && !e.getModifierState('AltGraph') && e.code === code) {
                    e.preventDefault();
                    b.click();
                }
            });
        b.append(key);
        b.title = item.action ? '内容を指定して挿入します' : (item.before || '') + '選択範囲' + (item.after || '');
        b.onclick = () => annotate(item);
        d.append(b);
    }
    $('palette-list').append(d);
}
function goPosition(position: number) {
    if (document.body.dataset.view === 'preview') {
        document.body.dataset.view = 'split';
        document.querySelectorAll('button[data-view]').forEach(b => b.classList.toggle('on', (b as HTMLElement).dataset.view === 'split'));
        editor.requestMeasure();
    }
    state.suppressFollow = true;
    try {
        const anchor = Math.max(0, Math.min(position, editor.state.doc.length));
        editor.dispatch({ selection: { anchor }, effects: EditorView.scrollIntoView(anchor, { y: 'center' }) });
        editor.focus();
    }
    finally {
        state.suppressFollow = false;
    }
}
// 画面操作・書誌
$('btn-find').onclick = () => showFind();
$('btn-check').onclick = check;
$('pv-refresh').onclick = check;
$('btn-export').onclick = exportBook;
$('pv-next').onclick = () => showPage(state.page + 1);
$('pv-prev').onclick = () => showPage(state.page - 1);
$('outline').onchange = () => {
    if (($('outline') as HTMLSelectElement).value === 'colophon') {
        showColophon();
        return;
    }
    const line = Number(($('outline') as HTMLSelectElement).value);
    if (line)
        go(line);
};
$('chapter-split').onchange = () => {
    if (($('chapter-split') as HTMLInputElement).checked)
        state.book.metadata.split_at_large_headings = true;
    else
        delete state.book.metadata.split_at_large_headings;
    changed();
    check();
};
$('mode').onchange = () => {
    state.book.writing_mode = ($('mode') as HTMLSelectElement).value;
    changed();
    check();
};
$('pv-follow').onchange = () => {
    if (($('pv-follow') as HTMLInputElement).checked)
        follow(editor.state.doc.lineAt(editor.state.selection.main.head).number - 1);
    else
        state.pendingLine = null;
};
$('pv-auto').onchange = () => {
    clearTimeout(state.timer);
    if (($('pv-auto') as HTMLInputElement).checked)
        check();
};
$('img-pick').onclick = async () => {
    try {
        const result = await invoke('image_folder');
        if (result) {
            state.candidates = result.files;
            state.assets = result.files.map(c => ({
                path: c.path, native: true, media_type: /\.png$/i.test(c.path) ? 'image/png' : /\.gif$/i.test(c.path) ? 'image/gif' : 'image/jpeg'
            }));
            await refreshImageFolder();
            changed();
            await check();
        }
    }
    catch (e) {
        status(String(e));
    }
};
async function editMetadata(startTab = '基本') {
    const originalBook = state.book, source = editor.state.doc.toString();
    try {
        const available = new Set([...state.assets.map(a => a.path), ...state.candidates.map(c => c.path)]);
        const updated = await requestMetadata(state.book, [...available], { list: async () => {
                const result = await invoke('list_project_images');
                const paths = (result?.files || []).map(f => f.path);
                paths.forEach(path => available.add(path));
                const folder = await invoke('current_image_folder');
                return {
                    paths, folder: typeof folder === 'string' ? folder : null, skipped: result?.skipped || 0
                };
            }, read: async (path) => {
                const asset = state.assets.find(a => a.path === path && !a.native);
                return asset ? new Uint8Array(asset.data) : new Uint8Array(await invoke('read_project_image', { path }));
            } }, input => invoke('colophon_preview', { input }), startTab);
        if (!updated)
            return;
        const cover = updated.cover_path;
        if (cover && cover !== state.book.cover_path && !available.has(cover)) {
            status('表紙は取り込み済み画像または選択フォルダの画像を指定してください');
            return;
        }
        await invoke('preview', { input: { ...updated, source } });
        if (state.book !== originalBook || editor.state.doc.toString() !== source) {
            status('本の内容が変わりました。書誌を開き直してください');
            return;
        }
        state.book = updated;
        state.name = state.book.title || '名称未設定';
        $('book-label').textContent = state.book.title || '未設定';
        changed();
    }
    catch (error) {
        status(`書誌を変更できませんでした：${error}`);
    }
}
$('book-edit').onclick = () => editMetadata();
// 終了とメニュー
let closing = false;
async function close(quitting = false) {
    if (closing)
        return;
    closing = true;
    try {
        if (!state.dirty || await invoke('confirm_discard')) {
            if (quitting)
                document.body.inert = true;
            await state.recovery?.finish();
            await invoke('exit_confirmed');
        }
        else if (quitting)
            await invoke('cancel_quit');
    }
    catch (e) {
        if (quitting) {
            document.body.inert = false;
            await invoke('cancel_quit');
        }
        status(String(e));
    }
    finally {
        closing = false;
    }
}
(window as any).__TAURI__.window.getCurrentWindow().onCloseRequested(e => {
    e.preventDefault();
    close();
});
window.addEventListener('soraepub-quit-requested', () => close(true));
window.addEventListener('soraepub-menu', (e: any) => {
    if (state.recovery?.busy)
        return;
    if (e.detail.startsWith('note:')) {
        const item = palette[Number(e.detail.slice(5))];
        if (item && !document.querySelector('dialog[open]'))
            annotate(item);
        return;
    }
    const actions: any = {
        new: async () => {
            if (state.opening || state.saving) {
                status('ファイルの処理が終わるまでお待ちください');
                return;
            }
            if (state.dirty && !await invoke('confirm_replace', { kind: 'project' }))
                return;
            state.recovery?.pause();
            try {
                await invoke('reset_save_path');
                state.assets = [];
                state.candidates = [];
                state.book = {
                    metadata: {} as any, title: '', creator: '', title_reading: '', creator_reading: '', publisher: '', date: '', description: '', cover_path: null as string | null, identifier: `urn:uuid:${crypto.randomUUID()}`, writing_mode: 'vertical_rl'
                };
                resetDoc(editor, '', 16);
                state.dirty = false;
                state.editRevision++;
                state.name = '名称未設定';
                title();
                await state.recovery?.replace();
                await refreshImageFolder();
                check();
            }
            finally {
                state.recovery?.resume();
            }
        }, recover: () => state.recovery?.prompt(true), open, import: open, save: () => save(), 'save-as': () => save(true), export: exportBook, find: () => showFind(), undo: () => undo(editor), redo: () => redo(editor), metadata: () => $('book-edit').click(), appearance: () => appearanceReady.then(controller => controller.open())
    };
    actions[e.detail]?.();
});
// 検索窓・表示切替
function showFind() {
    const host = $('find-window');
    host.hidden = false;
    openSearchPanel(editor);
    requestAnimationFrame(() => {
        (host.querySelector('input') as HTMLInputElement)?.focus();
        searchUI.update();
    });
}
$('find-close').onclick = () => {
    closeSearchPanel(editor);
    $('find-window').hidden = true;
    editor.focus();
};
makeMovable($('find-window'), $('find-window').querySelector('header')!);
new MutationObserver(() => {
    if (!$('find-panel-host').querySelector('.cm-search'))
        $('find-window').hidden = true;
}).observe($('find-panel-host'), { childList: true, subtree: true });
function makeMovable(host: HTMLElement, handle: HTMLElement) {
    handle.onpointerdown = e => {
        if ((e.target as Element).closest('button'))
            return;
        const r = host.getBoundingClientRect(), x = e.clientX, y = e.clientY;
        handle.setPointerCapture(e.pointerId);
        handle.onpointermove = m => {
            host.style.left = Math.max(0, Math.min(innerWidth - host.offsetWidth, r.left + m.clientX - x)) + 'px';
            host.style.top = Math.max(0, Math.min(innerHeight - host.offsetHeight, r.top + m.clientY - y)) + 'px';
            host.style.right = 'auto';
        };
        handle.onpointerup = () => handle.onpointermove = null;
    };
}
document.addEventListener('keydown', e => {
    // 変換の確定・取消はIMEへ渡し、検索窓の操作で奪わない。
    if (e.isComposing || e.keyCode === 229)
        return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        e.stopImmediatePropagation();
        showFind();
    }
    if (e.key === 'Escape') {
        const host = document.getElementById('find-window');
        if (host && !host.hidden) {
            closeSearchPanel(editor);
            host.hidden = true;
            editor.focus();
        }
    }
}, true);
document.querySelectorAll('button[data-view]').forEach(b => b.addEventListener('click', () => {
    const view = (b as HTMLElement).dataset.view!;
    document.body.dataset.view = view;
    document.querySelectorAll('button[data-view]').forEach(x => x.classList.toggle('on', x === b));
    requestAnimationFrame(() => {
        editor.requestMeasure();
        if (view !== 'edit')
            showPage(state.page);
    });
}));
document.querySelectorAll('[data-side]').forEach(b => b.addEventListener('click', () => {
    const toc = (b as HTMLElement).dataset.side === 'toc';
    $('toc-list').hidden = !toc;
    $('palette-list').hidden = toc;
    document.querySelectorAll('[data-side]').forEach(x => x.classList.toggle('on', x === b));
}));
// 作業バックアップと試験用の公開口
state.recovery = createRecovery({
    invoke, state: () => ({
        revision: state.editRevision, dirty: state.dirty, composing: editor.composing, blocked: state.opening || closing
    }), snapshot: () => ({
        input: input(), name: state.name, cursor: editor.state.selection.main.head
    }), confirmReplace: () => invoke('confirm_replace', { kind: 'project' }), notify: (message: string, detail = '') => {
        const el = $('backup-status');
        el.textContent = message;
        el.title = detail;
        el.dataset.failed = message.includes('できません') || message.includes('問題') ? 'true' : 'false';
    }, setBusy: (value: boolean) => {
        document.body.inert = value;
    }, apply: async (result: any) => {
        const { source, assets: incoming, ...fields } = result.input;
        state.book = {
            metadata: fields.metadata || {}, title: fields.title, creator: fields.creator || '', title_reading: fields.title_reading || '', creator_reading: fields.creator_reading || '', publisher: fields.publisher || '', date: fields.date || '', description: fields.description || '', cover_path: fields.cover_path ?? null, identifier: fields.identifier, writing_mode: fields.writing_mode
        };
        state.assets = [...(incoming || []), ...(result.asset_paths || []).map(path => ({
                path, native: true, media_type: /\.png$/i.test(path) ? 'image/png' : /\.gif$/i.test(path) ? 'image/gif' : 'image/jpeg'
            }))];
        state.candidates = [];
        clearTimeout(state.timer);
        state.generation++;
        resetDoc(editor, source, 16);
        state.dirty = true;
        state.editRevision++;
        state.name = `復旧：${result.name || state.book.title || '名称未設定'}`;
        state.page = 0;
        ($('mode') as HTMLSelectElement).value = state.book.writing_mode;
        title();
        $('book-label').textContent = state.book.title || '未設定';
        editor.dispatch({ selection: { anchor: Math.min(result.cursor || 0, editor.state.doc.length) } });
        await refreshImageFolder();
        await check();
        status('復旧しました。内容を確認して保存先を選んでください');
    }
});
const recoveryReady = state.recovery.start();
export const workspace = {
    ready: Promise.all([recoveryReady, appearanceReady]), flushBackup: () => state.recovery!.flush(), recover: () => state.recovery!.prompt(true), editor, check, insert, save, input, open, go, showPage, follow, get pages() {
        return state.pages;
    }, load(text: string) {
        resetDoc(editor, text, 16);
        changed();
    }, get dirty() {
        return state.dirty;
    }
};
title();
check();
