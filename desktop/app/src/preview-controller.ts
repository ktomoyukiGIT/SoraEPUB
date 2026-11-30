// プレビューの生成・画像URLの寿命・ページ移動と原稿への対応を扱う。
import { setPageStarts } from './editor';
import { showNotePopup } from './notes-ui';
import { previewLocation } from './preview-navigation.mjs';
import { prepareSourceClick, sourceClickPosition, caretAtPoint, closestSourceBlock } from './preview-source.mjs';
import { splitPreviewPages, serializePreviewPage, rememberNoteReturn } from '../../../ui/preview.mjs';
import type { WorkspaceServices, WorkspaceState } from './workspace-state';
interface PreviewServices extends WorkspaceServices {
    go: (line: number, followPreview?: boolean) => void;
    goPosition: (position: number) => void;
    editMetadata: (startTab?: string) => Promise<void>;
}
export function createPreviewController(state: WorkspaceState, services: PreviewServices) {
    const { $, invoke, editor, status, go, goPosition, editMetadata } = services;
    let zoom = 100;
    const originalFonts = new WeakMap<Document, { element: HTMLElement; size: number; value: string; priority: string }[]>();
    function applyZoom(doc: Document) {
        if (!doc.body || !doc.defaultView) return;
        let original = originalFonts.get(doc);
        if (!original) {
            original = [doc.documentElement, doc.body].map(element => ({
                element, size: parseFloat(doc.defaultView!.getComputedStyle(element).fontSize),
                value: element.style.getPropertyValue('font-size'), priority: element.style.getPropertyPriority('font-size')
            }));
            originalFonts.set(doc, original);
        }
        // 描画済みのiframeを拡大せず、文字を指定のサイズで再描画する。
        // 100%では元の指定を復元し、別の倍率を繰り返しても累積させない。
        for (const { element, size, value, priority } of original) {
            if (zoom !== 100) element.style.setProperty('font-size', `${size * zoom / 100}px`, 'important');
            else if (value) element.style.setProperty('font-size', value, priority);
            else element.style.removeProperty('font-size');
        }
    }
    let markerTimer: ReturnType<typeof setTimeout> | undefined;
    function clearMarker() {
        clearTimeout(markerTimer);
        ($('preview') as HTMLIFrameElement).contentDocument?.querySelectorAll('.soraepub-follow-target').forEach(el => el.classList.remove('soraepub-follow-target'));
    }
    function setZoom(value: number) {
        if (value === zoom) return;
        const frame = $('preview') as HTMLIFrameElement, doc = frame.contentDocument;
        const anchor = doc && [...doc.querySelectorAll('[data-source-line]')].map(el => ({ el, rect: el.getBoundingClientRect() }))
            .sort((a, b) => Math.hypot(a.rect.left + a.rect.width / 2 - frame.clientWidth / 2, a.rect.top + a.rect.height / 2 - frame.clientHeight / 2)
                - Math.hypot(b.rect.left + b.rect.width / 2 - frame.clientWidth / 2, b.rect.top + b.rect.height / 2 - frame.clientHeight / 2))[0];
        zoom = value;
        if (!doc?.documentElement) return;
        applyZoom(doc);
        if (anchor) {
            const after = anchor.el.getBoundingClientRect();
            doc.scrollingElement?.scrollBy({ left: after.left + after.width / 2 - frame.clientWidth / 2,
                top: after.top + after.height / 2 - frame.clientHeight / 2, behavior: 'instant' });
        }
    }
    async function check() {
        const revision = ++state.generation, source = editor.state.doc.toString();
        const newUrls: string[] = [];
        let urlsAdopted = false;
        status('調べています…');
        try {
            const result = await invoke('preview', { input: { ...state.book, source } });
            if (revision !== state.generation)
                return;
            const missing: string[] = [];
            const doc = new DOMParser().parseFromString(result.xhtml, 'application/xhtml+xml');
            if (doc.querySelector('parsererror'))
                throw Error('ページを作れませんでした');
            for (const l of doc.querySelectorAll('link[rel=stylesheet]')) {
                const style = doc.createElementNS('http://www.w3.org/1999/xhtml', 'style');
                style.textContent = await invoke('book_css');
                l.replaceWith(style);
            }
            if (revision !== state.generation)
                return;
            for (const img of doc.querySelectorAll('img')) {
                const path = img.getAttribute('src')!.replace('../images/', ''), a = state.assets.find(a => a.path === path) || {
                    path, native: true, media_type: /\.png$/i.test(path) ? 'image/png' : /\.gif$/i.test(path) ? 'image/gif' : 'image/jpeg'
                };
                if (a) {
                    let bytes;
                    try {
                        bytes = a.native ? new Uint8Array(await invoke('read_project_image', { path: a.path })) : new Uint8Array(a.data);
                    }
                    catch (error) {
                        missing.push(path);
                        img.removeAttribute('src');
                        img.setAttribute('alt', `画像が見つかりません：${path}`);
                        continue;
                    }
                    if (revision !== state.generation)
                        return;
                    const u = URL.createObjectURL(new Blob([bytes], { type: a.media_type }));
                    newUrls.push(u);
                    img.setAttribute('src', u);
                }
                else {
                    missing.push(path);
                    img.removeAttribute('src');
                    img.setAttribute('alt', `画像が見つかりません：${path}`);
                }
            }
            doc.querySelectorAll('p,h2,h3,h4,h5,h6,figure,hr.separator,div.page-break,div.section-start').forEach((el, i) => el.setAttribute('data-source-line', String(result.block_lines[i] ?? 0)));
            const policy = doc.createElementNS('http://www.w3.org/1999/xhtml', 'meta');
            policy.setAttribute('http-equiv', 'Content-Security-Policy');
            policy.setAttribute('content', "default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; img-src blob: data:; base-uri 'none'; form-action 'none'");
            doc.querySelector('head')!.prepend(policy);
            state.renderedNotes = result.book.notes || [];
            state.clickMappings = prepareSourceClick(doc, result.book, result.source_map);
            state.pages = splitPreviewPages(doc, result.book);
            state.rendered = source;
            const old = state.urls;
            state.urls = newUrls;
            urlsAdopted = true;
            const frame = $('preview') as HTMLIFrameElement;
            const scroller = frame.contentDocument?.scrollingElement;
            const position = { left: scroller?.scrollLeft || 0, top: scroller?.scrollTop || 0 };
            if (state.pendingLine !== null) {
                const line = state.pendingLine;
                state.pendingLine = null;
                const target = previewLocation(state.pages, line);
                showPage(target.page, target.line);
            }
            else
                showPage(Math.min(state.page, state.pages.length - 1), undefined, position);
            old.forEach(URL.revokeObjectURL);
            const tbody = $('problems-body');
            tbody.replaceChildren();
            for (const problem of result.diagnostics) {
                const prefix = new TextDecoder().decode(new TextEncoder().encode(source).slice(0, problem.byte_offset));
                const line = prefix.split('\n').length;
                const tr = document.createElement('tr');
                tr.tabIndex = 0;
                for (const text of [String(line), problem.message]) {
                    const td = document.createElement('td');
                    td.textContent = text;
                    tr.append(td);
                }
                const jump = () => {
                    if (source === editor.state.doc.toString())
                        go(line);
                    else
                        status('原稿を調べ直してください');
                };
                tr.onclick = jump;
                tr.onkeydown = e => {
                    if (e.key === 'Enter')
                        jump();
                };
                tbody.append(tr);
            }
            $('problems-count').textContent = `${result.diagnostics.length}件`;
            const outline = $('outline') as HTMLSelectElement;
            outline.replaceChildren(new Option('目次', ''));
            $('toc-list').replaceChildren();
            const add = (nodes: any[], level = 0) => {
                for (const n of nodes) {
                    outline.add(new Option('　'.repeat(level) + n.title, n.generated === 'colophon' ? 'colophon' : String(result.block_lines[n.index] + 1)));
                    const button = document.createElement('button');
                    button.textContent = n.title;
                    button.style.paddingInlineStart = `${12 + level * 16}px`;
                    button.onclick = () => n.generated === 'colophon' ? showColophon() : go(result.block_lines[n.index] + 1);
                    $('toc-list').append(button);
                    add(n.children, level + 1);
                }
            };
            add(result.navigation || []);
            const locationWarnings = await invoke('image_warnings', { paths: state.book.cover_path ? [state.book.cover_path] : [] });
            if (revision !== state.generation)
                return;
            const warnings = [...new Set([...missing.map(path => `画像を読めません：${path}。画像フォルダを選び直してください`), ...(Array.isArray(locationWarnings) ? locationWarnings : [])])];
            for (const warning of warnings) {
                const tr = document.createElement('tr');
                const line = document.createElement('td'), text = document.createElement('td');
                line.textContent = '—';
                text.textContent = warning;
                tr.append(line, text);
                tbody.append(tr);
            }
            $('problems-count').textContent = `${result.diagnostics.length + warnings.length}件`;
            status(warnings.length ? `画像について${warnings.length}件の問題があります。本文は表示しています` : state.dirty ? '保存していない変更があります' : '調べ終わりました');
            editor.dispatch({ effects: setPageStarts.of([1, ...source.split('\n').flatMap((line, i) => line.includes('［＃改ページ］') ? [i + 2] : [])]) });
        }
        catch (e) {
            status(`調べられませんでした：${e instanceof Error ? e.message : e}`);
        }
        finally {
            if (!urlsAdopted)
                newUrls.forEach(URL.revokeObjectURL);
        }
    }
    function showColophon() {
        const index = state.pages.findIndex(p => p.doc.querySelector('.generated-colophon'));
        if (index >= 0)
            showPage(index);
    }
    function centerPreview(line: number) {
        const frame = $('preview') as HTMLIFrameElement, doc = frame.contentDocument;
        if (!doc)
            return;
        const target = [...doc.querySelectorAll('[data-source-line]')].find(el => Number(el.getAttribute('data-source-line')) === line);
        if (!target)
            return;
        clearMarker();
        target.classList.add('soraepub-follow-target');
        markerTimer = setTimeout(() => target.classList.remove('soraepub-follow-target'), 1400);
        const rect = target.getBoundingClientRect();
        doc.scrollingElement?.scrollBy({
            left: rect.left + rect.width / 2 - frame.clientWidth / 2, top: rect.top + rect.height / 2 - frame.clientHeight / 2, behavior: 'instant'
        });
    }
    function follow(line: number) {
        if (state.rendered !== editor.state.doc.toString()) {
            state.pendingLine = line;
            clearTimeout(state.timer);
            check();
            return;
        }
        const target = previewLocation(state.pages, line);
        if (target.page !== state.page)
            showPage(target.page, target.line);
        else
            centerPreview(target.line);
    }
    function showPage(n: number, line?: number, position?: {
        left: number;
        top: number;
    }) {
        if (!state.pages.length)
            return;
        state.page = Math.max(0, Math.min(n, state.pages.length - 1));
        const previous = $('preview') as HTMLIFrameElement, frame = previous.cloneNode(false) as HTMLIFrameElement, shown = state.page;
        frame.onload = () => {
            if (state.page !== shown || $('preview') !== frame)
                return;
            const doc = frame.contentDocument;
            if (!doc || doc.body?.getAttribute('data-preview-page-index') !== String(shown))
                return;
            applyZoom(doc);
            const markerStyle = doc.createElement('style');
            markerStyle.textContent = '.soraepub-follow-target { background-color: rgba(244,195,65,.22) !important; outline: 2px solid #ad7910; outline-offset: 2px; }';
            doc.head.append(markerStyle);
            if (line !== undefined)
                centerPreview(line);
            else if (position)
                doc.scrollingElement?.scrollTo(position.left, position.top);
            (doc as any).__sourceClickReady = true;
            let down: {
                x: number;
                y: number;
            } | null = null, dragged = false;
            doc.addEventListener('pointerdown', e => {
                down = { x: e.clientX, y: e.clientY };
                dragged = false;
            });
            doc.addEventListener('pointermove', e => {
                if (down && Math.hypot(e.clientX - down.x, e.clientY - down.y) > 4)
                    dragged = true;
            });
            doc.addEventListener('pointerup', () => {
                down = null;
            });
            doc.addEventListener('click', e => {
                const clicked = ((e.target as Node).nodeType === 1 ? e.target : (e.target as Node).parentElement) as Element;
                if (clicked?.closest('a[href]'))
                    e.preventDefault();
                (doc as any).__lastSourceClick = { button: e.button, dragged };
                if (dragged || e.button !== 0)
                    return;
                if (state.rendered !== editor.state.doc.toString()) {
                    status('原稿が変わっています。プレビューを更新してください');
                    return;
                }
                const target = ((e.target as Node).nodeType === 1 ? e.target : (e.target as Node).parentElement) as Element;
                if (target?.closest('.generated-colophon')) {
                    e.preventDefault();
                    editMetadata('奥付');
                    return;
                }
                const external = target?.closest('a.external-link');
                if (external) {
                    e.preventDefault();
                    invoke('open_external', { url: external.getAttribute('href') }).catch(error => status(`リンクを開けませんでした：${error}`));
                    return;
                }
                const link = target?.closest('a.note-ref,.note-backlinks a,a.cross-reference');
                if (link) {
                    e.preventDefault();
                    rememberNoteReturn(state.pages, doc, link);
                    const hash = link.getAttribute('href')?.split('#')[1];
                    if (!hash)
                        return;
                    const targetPage = state.pages.findIndex(p => p.doc.getElementById(hash));
                    if (targetPage < 0) {
                        status('リンクの移動先が見つかりません');
                        return;
                    }
                    const node = state.pages[targetPage].doc.getElementById(hash);
                    const note = state.renderedNotes.find(n => n.id === link.getAttribute('data-note-id'));
                    if (note?.kind === 'footnote') {
                        showNotePopup(node, () => goPosition(note.source_offset));
                        return;
                    }
                    if (targetPage !== state.page) {
                        showPage(targetPage);
                        const frame = $('preview') as HTMLIFrameElement;
                        frame.addEventListener('load', () => frame.contentDocument?.getElementById(hash)?.scrollIntoView({ block: 'center', inline: 'center' }), { once: true });
                    }
                    else
                        doc.getElementById(hash)?.scrollIntoView({ block: 'center', inline: 'center' });
                    return;
                }
                const block = closestSourceBlock(doc, target, e.clientX, e.clientY);
                if (!block)
                    return;
                const hit = caretAtPoint(doc, e.clientX, e.clientY, target && block.contains(target as Node) ? target : block), mapping = state.clickMappings[Number(block.getAttribute('data-preview-block'))];
                const offset = sourceClickPosition(block, hit.node, hit.offset, target, mapping);
                (doc as any).__lastSourceClick.offset = offset;
                e.preventDefault();
                goPosition(offset ?? editor.state.doc.line(Math.min(editor.state.doc.lines, Number(block.getAttribute('data-source-line')) + 1)).from);
            });
        };
        frame.srcdoc = serializePreviewPage(state.pages[state.page].doc);
        previous.replaceWith(frame);
        $('pv-name').textContent = `${state.page + 1} / ${state.pages.length}`;
        ($('pv-prev') as HTMLButtonElement).disabled = state.page === 0;
        ($('pv-next') as HTMLButtonElement).disabled = state.page + 1 === state.pages.length;
    }
    return {
        check, showColophon, centerPreview, follow, showPage, setZoom
    };
}
