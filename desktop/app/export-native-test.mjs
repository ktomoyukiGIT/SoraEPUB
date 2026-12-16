// --smoke-test + SORAEPUB_TEST_EXPORT の専用プロセスで実OSダイアログを操作する試験。
// IPCは置き換えない。保存先の選択は実ダイアログで行い、出力は外側でも照合する。
const invoke = window.__TAURI__.core.invoke;
const wait = ms => new Promise(resolve => setTimeout(resolve, ms));
const stage = name => invoke('smoke_workspace', { action: 'progress', target: 'export-native:' + name });
const { workspace: w } = await import('/app.js');
const outcomes = [];
async function until(check, description) {
    for (let i = 0; i < 2400; i++) { if (check()) return; await wait(50); }
    throw Error('待機時間超過：' + description);
}
async function save(name, source, expected, tryClose = false) {
    w.load(source);
    await w.check();
    await stage(name);
    document.getElementById('btn-export').click();
    if (tryClose) {
        // check()の応答を待っている間に実WebViewの終了要求を送る。
        await until(() => document.getElementById('status-msg').textContent.includes('調べています'), '生成開始');
        await invoke('smoke_workspace', { action: 'request-close' });
        await until(() => document.getElementById('status-msg').textContent.includes('お待ちください'), '終了の抑止');
        window.dispatchEvent(new Event('soraepub-quit-requested'));
        await wait(100);
        if (document.body.inert) throw Error('書き出し中のアプリ終了要求が解除されません');
        await stage(name + ':close-blocked');
    }
    await until(() => {
        const message = document.getElementById('status-msg').textContent;
        return /EPUBを保存しました|書き出しを取り消しました|書き出せませんでした/.test(message);
    }, name);
    const message = document.getElementById('status-msg').textContent;
    if (!message.includes(expected)) throw Error(name + ': ' + message);
    outcomes.push({ name, message });
    await stage(name + ':ok');
}
try {
    await w.ready;
    const phase = (await invoke('smoke_workspace', { action: 'recovery-phase' })).phase;
    if (phase !== 'export-close-only') {
    await save('new', '実機確認用の本文。一冊目。', 'EPUBを保存しました');
    await save('cancel', '保存先選択を取り消す本文。', '書き出しを取り消しました');
    await save('overwrite', '実機確認用の本文。二冊目へ更新。', 'EPUBを保存しました');
    await save('missing-image', '既存出力を保護します。\n［＃挿絵（missing.png）入る］', '書き出せませんでした');
    }
    // 長めの原稿で解析中にも終了要求を送る。本文は試験用の生成文字列だけ。
    await save('close-during-export', '終了抑止の確認用本文。\n'.repeat(2000), 'EPUBを保存しました', true);
    await invoke('smoke_report', { report: { ok: true, test: 'export-native', outcomes } });
} catch (error) {
    await invoke('smoke_report', { report: { ok: false, test: 'export-native', outcomes, error: String(error) } });
}
