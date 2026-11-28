// 編集中の状態を一か所に保持し、非同期処理の前後でも同じ状態を参照する。
import type { createRecovery } from './recovery.mjs';
import type { EditorView } from '@codemirror/view';
export type Invoke = (command: string, args?: any) => Promise<any>;
export interface WorkspaceServices {
    $: (id: string) => HTMLElement;
    invoke: Invoke;
    editor: EditorView;
    status: (message: string) => void;
}
export function createWorkspaceState() {
    return {
        clickMappings: [] as any[], renderedNotes: [] as any[], opening: false,
        recovery: undefined as ReturnType<typeof createRecovery> | undefined,
        editRevision: 0, saving: false, suppressFollow: false, pendingLine: null as number | null,
        assets: [] as any[], candidates: [] as any[], dirty: false, generation: 0, timer: undefined as any,
        pages: [] as any[], page: 0, rendered: '', urls: [] as string[], name: '名称未設定',
        book: {
            metadata: {} as any, title: '', creator: '', title_reading: '', creator_reading: '', publisher: '', date: '', description: '', cover_path: null as string | null, identifier: `urn:uuid:${crypto.randomUUID()}`, writing_mode: 'vertical_rl'
        }
    };
}
export type WorkspaceState = ReturnType<typeof createWorkspaceState>;
