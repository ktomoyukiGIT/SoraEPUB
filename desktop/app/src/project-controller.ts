// 保存・読込・書出しを扱う。編集世代と復旧の待機/抑止を維持する。
import { createWorkspaceState } from './workspace-state';
import { requestTextImport } from './text-import-dialog';
import { resetDoc } from './editor';
import { decodeText } from '../../../ui/helpers.mjs';
import { validateAccessibility } from '../../../ui/accessibility.mjs';
import type { WorkspaceServices, WorkspaceState } from './workspace-state';
interface ProjectServices extends WorkspaceServices {
    ready: () => Promise<unknown>;
    input: () => any;
    title: () => void;
    check: () => Promise<void>;
}
export function createProjectController(state: WorkspaceState, services: ProjectServices) {
    const { $, invoke, editor, status, ready, input, title, check } = services;
    function reflectBook() {
        state.page = 0;
        state.pendingLine = null;
        ($('mode') as HTMLSelectElement).value = state.book.writing_mode;
        $('book-label').textContent = state.book.title || '未設定';
        title();
    }
    async function newBook() {
        await ready();
        if (state.opening || state.saving || state.recovery?.busy) {
            status('ファイルの処理が終わるまでお待ちください');
            return;
        }
        state.opening = true;
        state.recovery?.pause();
        try {
            if (state.dirty && !await invoke('confirm_replace', { kind: 'project' })) return;
            await invoke('reset_save_path');
            clearTimeout(state.timer);
            state.generation++;
            state.assets = [];
            state.candidates = [];
            state.book = createWorkspaceState().book;
            resetDoc(editor, '', 16);
            state.dirty = false;
            state.editRevision++;
            state.name = '名称未設定';
            reflectBook();
            await state.recovery?.replace();
            await refreshImageFolder();
            await check();
        } catch (e) {
            status(`新しい本を作れませんでした：${e}`);
        } finally {
            state.opening = false;
            state.recovery?.resume();
        }
    }
    async function refreshImageFolder() {
        const path = await invoke('current_image_folder');
        const text = typeof path === 'string' && path ? path : state.assets.length ? 'ファイル内の画像' : '未選択';
        $('img-label').textContent = text;
        $('img-label').title = text;
    }
    async function save(saveAs = false) {
        await ready();
        if (state.saving || state.opening || state.recovery?.busy)
            return;
        state.saving = true;
        status('保存しています…');
        await new Promise(r => setTimeout(r, 0));
        try {
            const savedRevision = state.editRevision;
            const snapshot = JSON.stringify({
                format: 'soraepub-project', version: 1, ...input()
            }, null, 2);
            const ok = await invoke('save_file', {
                kind: 'project', data: [...new TextEncoder().encode(snapshot)], saveAs
            });
            if (ok) {
                await refreshImageFolder();
                if (state.editRevision === savedRevision && JSON.stringify({
                    format: 'soraepub-project', version: 1, ...input()
                }, null, 2) === snapshot)
                    state.dirty = false;
                await state.recovery?.saved(savedRevision);
                title();
                status(state.dirty ? '保存後に変更があります' : '保存しました');
            }
            else
                status('保存を取り消しました');
        }
        catch (e) {
            status(`保存できませんでした：${e}`);
        }
        finally {
            state.saving = false;
        }
    }
    async function open(selected?: any, fileKind = 'project') {
        await ready();
        if (state.opening || state.saving || state.recovery?.busy) {
            status('ファイルの処理が終わるまでお待ちください');
            return;
        }
        state.opening = true;
        state.recovery?.pause();
        status('ファイルを選択・読み込んでいます…');
        await new Promise(r => setTimeout(r, 0));
        try {
            const file = selected?.project ? selected : await invoke('open_file', { kind: fileKind });
            if (!file) {
                status('開く操作を取り消しました');
                return;
            }
            status('原稿と画像情報を準備しています…');
            await new Promise(r => setTimeout(r, 0));
            const kind = file.project || /\.(json|sora|soraepub)$/i.test(file.name) ? 'project' : 'text';
            const textMode = kind === 'text' ? await requestTextImport() : null;
            if (kind === 'text' && !textMode) {
                status('開く操作を取り消しました');
                return;
            }
            if (state.dirty && !await invoke('confirm_replace', { kind })) {
                status('開く操作を取り消しました');
                return;
            }
            let text: string;
            if (kind === 'project') {
                const p = file.project || JSON.parse(new TextDecoder().decode(new Uint8Array(file.data)));
                if (p.format !== 'soraepub-project' || ![1, 2, 3, 4, 5, 6].includes(p.version) || !['title', 'creator', 'identifier', 'source'].every(k => typeof p[k] === 'string') || !['vertical_rl', 'horizontal_tb'].includes(p.writing_mode) || !Array.isArray(p.assets) || !p.assets.every(a => typeof a.path === 'string' && ['image/png', 'image/jpeg', 'image/gif'].includes(a.media_type) && Array.isArray(a.data) && a.data.every(n => Number.isInteger(n) && n >= 0 && n < 256)))
                    throw Error('この本のファイルは開けません');
                validateAccessibility(p.metadata?.accessibility);
                await invoke('accept_project');
                state.book = {
                    metadata: p.metadata || {}, title: p.title, creator: p.creator, title_reading: p.title_reading || '', creator_reading: p.creator_reading || '', identifier: p.identifier, writing_mode: p.writing_mode, publisher: p.publisher || '', date: p.date || '', description: p.description || '', cover_path: p.cover_path ?? null
                };
                state.assets = [...p.assets, ...(file.asset_paths || []).map(path => ({
                        path, native: true, media_type: /\.png$/i.test(path) ? 'image/png' : /\.gif$/i.test(path) ? 'image/gif' : 'image/jpeg'
                    }))];
                state.candidates = [];
                text = p.source;
            }
            else {
                text = decodeText(new Uint8Array(file.data)).text;
                if (textMode === 'new') {
                    await invoke('reset_save_path');
                    state.book = createWorkspaceState().book;
                    state.assets = [];
                    state.candidates = [];
                }
                // 本文の入れ替えでは書誌・画像・保存先を同じ本のものとして保持する。
            }
            clearTimeout(state.timer);
            state.generation++;
            resetDoc(editor, text, 16);
            if (textMode !== 'replace')
                state.name = state.book.title || file.name;
            state.dirty = kind === 'text';
            state.editRevision++;
            await state.recovery?.replace();
            reflectBook();
            await refreshImageFolder();
            await check();
            status(`${$('problems-body').textContent?.includes('画像') ? '画像に問題があります。 ' : ''}開きました：${state.name}（${editor.state.doc.length.toLocaleString()}字・画像${state.assets.length}枚）`);
        }
        catch (e) {
            status(`開けませんでした：${e}`);
        }
        finally {
            state.opening = false;
            state.recovery?.resume();
        }
    }
    async function exportBook() {
        await ready();
        if (state.saving || state.opening || state.recovery?.busy) {
            status('ファイルの処理が終わるまでお待ちください');
            return;
        }
        state.saving = true;
        try {
            await check();
            status('EPUBの保存先を選択・作成しています…');
            const ok = await invoke('export_file', { input: input() });
            status(ok ? 'EPUBを保存しました' : '書き出しを取り消しました');
        }
        catch (e) {
            status(`書き出せませんでした：${e}`);
        } finally {
            state.saving = false;
        }
    }
    async function exportText() {
        await ready();
        if (state.saving || state.opening || state.recovery?.busy) {
            status('ファイルの処理が終わるまでお待ちください');
            return;
        }
        state.saving = true;
        try {
            status('本文テキストの保存先を選択しています…');
            const ok = await invoke('save_file', {
                kind: 'text', title: state.book.title,
                data: [...new TextEncoder().encode(editor.state.doc.toString())]
            });
            status(ok ? '本文テキストを保存しました（UTF-8）' : '書き出しを取り消しました');
        } catch (e) {
            status(`本文テキストを書き出せませんでした：${e}`);
        } finally {
            state.saving = false;
        }
    }
    return {
        reflectBook, newBook, refreshImageFolder, save, open, exportBook, exportText
    };
}
