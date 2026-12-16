// 原稿を別の本へ取り込むか、現在の本の本文を更新するかを明示する。
export function requestTextImport(): Promise<'new' | 'replace' | null> {
    return new Promise(resolve => {
        const dialog = document.createElement('dialog');
        dialog.className = 'dlg';
        dialog.id = 'text-import-dialog';
        dialog.setAttribute('aria-labelledby', 'text-import-title');
        const heading = document.createElement('h2');
        heading.id = 'text-import-title';
        heading.textContent = '本文を読み込む';
        const note = document.createElement('p');
        note.textContent = '新しい本では書誌と画像の指定を初期化し、新しい識別子を付けます。本文の入れ替えでは、今の本の書誌・識別子・画像・保存先を引き継ぎます。';
        const buttons = document.createElement('div');
        buttons.className = 'buttons';
        const finish = (value: 'new' | 'replace' | null) => {
            dialog.close();
            dialog.remove();
            resolve(value);
        };
        for (const [label, value] of [['戻る', null], ['今の本の本文を入れ替える', 'replace'], ['新しい本として開く', 'new']] as const) {
            const button = document.createElement('button');
            button.textContent = label;
            button.onclick = () => finish(value);
            buttons.append(button);
        }
        dialog.oncancel = event => { event.preventDefault(); finish(null); };
        dialog.append(heading, note, buttons);
        document.body.append(dialog);
        dialog.showModal();
    });
}
