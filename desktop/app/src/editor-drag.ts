/** 文字は編集画面へ渡し、ファイルの挿入・WebView遷移は行わない。 */
export function protectFileDrops(target: Window) {
    for (const type of ['dragover', 'drop'] as const) {
        target.addEventListener(type, (event: DragEvent) => {
            if (event.dataTransfer?.types.includes('Files')) {
                event.preventDefault();
                event.stopPropagation();
                event.dataTransfer.dropEffect = 'none';
            }
        }, true);
    }
}
