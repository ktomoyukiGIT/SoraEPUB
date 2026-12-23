import { workspace as w } from '/app.js';
const invoke = window.__TAURI__.core.invoke,
    wait = (ms) => new Promise((r) => setTimeout(r, ms));
const stage = (target) => invoke('smoke_workspace', { action: 'progress', target });
// 読込完了を固定時間で仮定せず、実際の新しいDocumentを検証する。
async function previewSettled(previous) {
    for (let i = 0; i < 200; i++) {
        const doc = document.querySelector('#preview').contentDocument;
        if (doc && doc !== previous && doc.__sourceClickReady) {
            await doc.fonts?.ready;
            if (doc === document.querySelector('#preview').contentDocument) return;
        }
        await wait(25);
    }
    throw Error('試験用プレビューの表示が完了しない');
}
async function check() {
    const previous = document.querySelector('#preview').contentDocument;
    await w.check();
    await previewSettled(previous);
}
async function showPage(index) {
    const previous = document.querySelector('#preview').contentDocument;
    w.showPage(index);
    await previewSettled(previous);
}
// 表紙候補はIPCで非同期取得するため、固定時間ではなく必要な候補を待つ。
async function waitForCoverChoice(dialog, path) {
    for (let i = 0; i < 200; i++) {
        const choices = dialog.querySelector('#cover-images');
        if (choices && [...choices.options].some((option) => option.value === path)) return choices;
        await wait(25);
    }
    throw Error('表紙一覧の読込が完了しない: ' + path);
}
async function waitForPreview(selector) {
    for (let i = 0; i < 200; i++) {
        if (document.querySelector('#preview').contentDocument?.querySelector(selector)) return;
        await wait(25);
    }
    throw Error('試験用の移動先が表示されない ' + selector);
}
try {
    await w.ready;
    const geometryPhase = await invoke('smoke_workspace', { action: 'geometry-phase' });
    let geometry;
    if (geometryPhase) {
        if (geometryPhase === 'set') await invoke('smoke_workspace', { action: 'geometry-set' });
        await wait(200);
        if (geometryPhase === 'set') await invoke('smoke_workspace', { action: 'geometry-save' });
        geometry = await invoke('smoke_workspace', { action: 'geometry-get' });
    }
    await stage('start');
    await wait(300);
    const fixture = await invoke('smoke_workspace', { action: 'load-user-project' }).catch(
        () => null,
    );
    if (fixture) {
        await stage('fixture-received');
        await w.open(fixture);
        await stage('fixture-opened');
        const imageRoot = await invoke('current_image_folder');
        if (
            fixture.project.image_folder &&
            (!imageRoot ||
                document.querySelector('#img-label').textContent !== imageRoot ||
                (fixture.project.image_folder.startsWith('/') &&
                    imageRoot !== fixture.project.image_folder))
        )
            throw Error('保存済み画像フォルダの復元と表示');
        if (w.editor.state.doc.length < 190000) throw Error('実原稿の読込不足');
        if (w.input().assets.length) throw Error('画像全体を画面へ転送している');
        await invoke('smoke_workspace', { action: 'seed-save' });
        await w.save();
        await stage('fixture-saved');
        await invoke('smoke_workspace', { action: 'copy-roundtrip' });
        await stage('fixture-copied');
        const restored = await invoke('smoke_workspace', { action: 'load-saved-project' });
        const oldSource = w.editor.state.doc.toString();
        await w.open(restored);
        if (
            w.editor.state.doc.toString() !== oldSource ||
            ![2, 3, 4].includes(restored.project.version) ||
            restored.project.assets.length
        )
            throw Error('参照形式の再読込失敗');
        await stage('fixture-reopened');
        await invoke('reset_save_path');
        window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'new' }));
        await wait(150);
    }
    await stage('basic-start');
    const warichuGeometry = [];
    const auto = document.querySelector('#pv-auto');
    auto.checked = false;
    auto.dispatchEvent(new Event('change'));
    for (const explicit of [true, false])
        for (const mode of ['vertical_rl', 'horizontal_tb']) {
            const modeControl = document.querySelector('#mode');
            modeControl.value = mode;
            modeControl.dispatchEvent(new Event('change'));
            w.load(
                '　しかし、この短篇集（［＃割り注］本書および続刊' +
                    (explicit ? '［＃改行］' : '') +
                    'の『見本作品』［＃割り注終わり］）の中で架空作品的な侵略を',
            );
            await check();
            await wait(200);
            const noteDoc = document.querySelector('#preview').contentDocument;
            const outer = noteDoc.querySelector('.warichu'),
                content = noteDoc.querySelector('.warichu-content'),
                rows = [...noteDoc.querySelectorAll('.warichu-line')];
            if (
                rows.length !== 2 ||
                rows[0].textContent !== '本書および続刊' ||
                rows[1].textContent !== 'の『見本作品』'
            )
                throw Error('利用者例の二列');
            const vertical = mode === 'vertical_rl',
                box = (e) => {
                    const r = e.getBoundingClientRect(),
                        s = noteDoc.defaultView.getComputedStyle(e);
                    return {
                        x: r.x,
                        y: r.y,
                        width: r.width,
                        height: r.height,
                        fontSize: parseFloat(s.fontSize),
                    };
                };
            const o = box(outer),
                c = box(content);
            if (
                c.x < o.x - 1 ||
                c.y < o.y - 1 ||
                c.x + c.width > o.x + o.width + 1 ||
                c.y + c.height > o.y + o.height + 1
            )
                throw Error('割り注の内容が外枠からあふれる');
            const measurements = rows.map((row) => {
                const b = box(row),
                    node = row.firstChild,
                    positions = [];
                for (let i = 0; i < node.length; i++) {
                    const r = noteDoc.createRange();
                    r.setStart(node, i);
                    r.setEnd(node, i + 1);
                    const q = r.getBoundingClientRect();
                    positions.push({ x: q.x, y: q.y, width: q.width, height: q.height });
                }
                for (let i = 1; i < positions.length; i++) {
                    const a = positions[i - 1],
                        b = positions[i];
                    if (
                        vertical
                            ? b.y < a.y + a.height - 1 || Math.abs(b.x - a.x) > 1
                            : b.x < a.x + a.width - 1 || Math.abs(b.y - a.y) > 1
                    )
                        throw Error('割り注の文字が重なる/列の中で折り返す');
                }
                if (
                    (vertical ? b.height : b.width) < 6 * b.fontSize ||
                    (vertical ? b.width : b.height) > 2 * b.fontSize
                )
                    throw Error('七文字の列の寸法不足');
                return { ...b, positions };
            });
            warichuGeometry.push({ mode, explicit, outer: o, content: c, rows: measurements });
        }
    for (const mode of ['vertical_rl', 'horizontal_tb']) {
        const control = document.querySelector('#mode');
        control.value = mode;
        control.dispatchEvent(new Event('change'));
        const clickSource =
            '前😀｜青空《あおぞら》と［＃太字］猫［＃太字終わり］（［＃割り注］本書および続刊［＃改行］の『見本作品』［＃割り注終わり］）後。';
        w.load(clickSource);
        await check();
        await wait(200);
        const doc = document.querySelector('#preview').contentDocument;
        const script = doc.createElement('script');
        script.textContent = 'window.__unexpectedPreviewScript=true';
        doc.head.append(script);
        await wait(20);
        if (doc.defaultView.__unexpectedPreviewScript)
            throw Error('プレビュー内スクリプトが実行された');
        script.remove();
        for (const [selector, expected] of [
            ['.bold', clickSource.indexOf('［＃太字］') + '［＃太字］'.length],
            ['.warichu-line:nth-child(2)', clickSource.indexOf('［＃改行］') + '［＃改行］'.length],
            ['ruby rt', clickSource.indexOf('青空')],
        ]) {
            const target = doc.querySelector(selector),
                r = doc.createRange();
            r.setStart(target.firstChild, 0);
            r.setEnd(target.firstChild, 1);
            const q = r.getBoundingClientRect(),
                vertical = mode === 'vertical_rl';
            target.dispatchEvent(
                new MouseEvent('click', {
                    bubbles: true,
                    button: 0,
                    clientX: q.x + q.width * (vertical ? 0.5 : 0.2),
                    clientY: q.y + q.height * (vertical ? 0.2 : 0.5),
                }),
            );
            await wait(40);
            const head = w.editor.state.selection.main.head;
            if (head !== expected && head !== expected + 1) {
                const probe = await invoke('preview', { input: w.input() }),
                    hit = doc.caretRangeFromPoint(
                        q.x + q.width * (vertical ? 0.5 : 0.2),
                        q.y + q.height * (vertical ? 0.2 : 0.5),
                    );
                throw Error(
                    JSON.stringify({
                        selector,
                        head,
                        expected,
                        ready: doc.__sourceClickReady,
                        lastClick: doc.__lastSourceClick,
                        status: document.querySelector('#status-msg').textContent,
                        maps: probe.source_map,
                        block: target.closest('[data-source-line]').outerHTML,
                        hitNode: hit?.startContainer?.nodeValue,
                        hitType: hit?.startContainer?.nodeType,
                        hitOffset: hit?.startOffset,
                        point: q.toJSON(),
                    }),
                );
            }
            if (
                w.editor.state.doc.toString() !== clickSource ||
                !w.editor.state.selection.main.empty
            )
                throw Error('クリックで原稿変更/範囲選択');
        }
    }
    auto.checked = true;
    auto.dispatchEvent(new Event('change'));
    w.load('［＃中見出し］［＃４字下げ］序［＃中見出し終わり］');
    await check();
    if (w.pages[0].doc.querySelector('.indent h3')?.textContent !== '序')
        throw Error('見出し内の字下げ');
    w.load('本文前［＃割り注］これは注釈です。続きの説明です。［＃割り注終わり］本文後。');
    await check();
    if (
        [...w.pages[0].doc.querySelectorAll('.warichu-line')]
            .map((el) => el.textContent)
            .join('|') !== 'これは注釈です。|続きの説明です。'
    )
        throw Error('割り注の自然な分割');
    w.load('本文');
    document.querySelector('[data-annotation=hanging]').click();
    await wait(100);
    const annotation = document.querySelector('#annotation-dialog');
    if (!annotation) throw Error('注記入力画面');
    annotation.querySelector('[name=first]').value = '7';
    annotation.querySelector('[name=rest]').value = '2';
    annotation.querySelector('form').requestSubmit();
    await wait(100);
    if (
        w.editor.state.doc.toString() !==
        '［＃ここから7字下げ、折り返して2字下げ］\n本文\n［＃ここで字下げ終わり］'
    )
        throw Error('凸凹字下げの入力');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.editor.state.doc.toString() !== '本文') throw Error('注記Undo');
    w.load(
        '青空《あおぞら》［＃中見出し］\n本文［＃割り注］説明［＃割り注終わり］\n［＃改ページ］\n次の頁。',
    );
    await check();
    if (w.pages.length !== 2) throw Error('ページ分割');
    const source = w.editor.state.doc.toString();
    w.go(4);
    await wait(200);
    if (document.querySelector('#pv-name').textContent !== '2 / 2')
        throw Error('原稿から次ページへの追随');
    document.querySelector('#pv-follow').checked = false;
    w.go(1);
    await wait(100);
    if (document.querySelector('#pv-name').textContent !== '2 / 2') throw Error('追随OFF');
    document.querySelector('#pv-follow').checked = true;
    w.go(4);
    w.insert('追加');
    await wait(800);
    if (document.querySelector('#pv-name').textContent !== '2 / 2')
        throw Error('入力でページが飛んだ');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    await check();
    w.go(1);
    await wait(200);
    if (document.querySelector('#pv-name').textContent !== '1 / 2') throw Error('原稿へ戻る追随');
    w.editor.dispatch({ selection: { anchor: 0, head: 2 } });
    w.insert('［＃太字］', '［＃太字終わり］');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.editor.state.doc.toString() !== source) throw Error('CM Undo');
    await invoke('smoke_workspace', { action: 'seed-save' });
    await w.save();
    await stage('basic-saved');
    const saved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(saved);
    if (
        w.editor.state.doc.toString() !== source ||
        document.querySelector('#pv-name').textContent !== '1 / 2'
    )
        throw Error('保存後の再読込/先頭ページ');
    document.querySelector('#pv-auto').checked = false;
    document.querySelector('#pv-follow').checked = false;
    w.load('本文。\n'.repeat(60000) + '末尾だけの検索語');
    document.querySelector('#btn-find').click();
    await wait(100);
    const query = document.querySelector('[name=search]');
    query.value = '末尾だけの検索語';
    query.dispatchEvent(new Event('input', { bubbles: true }));
    document.querySelector('[name=next]').click();
    for (let i = 0; i < 100; i++) {
        if (
            w.editor.state.sliceDoc(
                w.editor.state.selection.main.from,
                w.editor.state.selection.main.to,
            ) === '末尾だけの検索語'
        )
            break;
        await wait(20);
    }
    if (
        w.editor.state.sliceDoc(
            w.editor.state.selection.main.from,
            w.editor.state.selection.main.to,
        ) !== '末尾だけの検索語'
    )
        throw Error('長文末尾の検索失敗');
    w.load(source);
    const payload = w.input();
    payload.title_reading = 'あおぞら';
    payload.creator = '著者';
    payload.creator_reading = 'ちょしゃ';
    payload.publisher = '試験出版';
    payload.date = '2026-11-18';
    payload.description = '説明<&>';
    payload.assets = [
        {
            path: 'cover.gif',
            media_type: 'image/gif',
            data: [
                71, 73, 70, 56, 57, 97, 1, 0, 1, 0, 128, 0, 0, 0, 0, 0, 255, 255, 255, 33, 249, 4,
                1, 0, 0, 0, 0, 44, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 68, 1, 0, 59,
            ],
            cover: false,
        },
    ];
    payload.cover_path = 'cover.gif';
    await stage('metadata-notes');
    document.querySelector('#find-close').click();
    document.querySelector('#book-edit').click();
    await wait(30);
    let md = document.querySelector('#metadata-dialog');
    md.querySelector('[name=title]').value = '拡張書誌';
    md.querySelector('[name=subtitle]').value = '副題';
    md.querySelector('[name=languages]').value = 'ja\nen';
    md.querySelector('[name=rights]').value = '権利表示';
    md.querySelector('[name=series]').value = 'シリーズ';
    md.querySelector('[name=series_position]').value = '2.1';
    let person = md.querySelector('.metadata-person');
    person.querySelector('[aria-label="作者の名前"]').value = '著者';
    person.querySelector('[aria-label="作者の読み"]').value = 'ちょしゃ';
    md.querySelector('#add-person').click();
    person = md.querySelectorAll('.metadata-person')[1];
    person.querySelector('[aria-label="作者の名前"]').value = '訳者';
    person.querySelector('select').value = 'trl';
    md.querySelector('form').requestSubmit();
    await wait(200);
    if (w.input().metadata.people.length !== 2 || w.input().metadata.rights !== '権利表示')
        throw Error('拡張書誌の入力');
    await stage('cover-picker');
    const testFolder = await invoke('smoke_workspace', { action: 'seed-cover-images' });
    document.querySelector('#book-edit').click();
    await wait(100);
    let cd = document.querySelector('#metadata-dialog');
    let choices = await waitForCoverChoice(cd, 'art/other.gif');
    choices.value = 'cover.gif';
    choices.dispatchEvent(new Event('change'));
    for (let i = 0; i < 40 && cd.querySelector('#cover-preview').hidden; i++) await wait(25);
    if (
        cd.querySelector('#cover-preview').naturalWidth !== 1 ||
        cd.querySelector('#cover-preview').hidden
    )
        throw Error('実WebViewで表紙プレビュー');
    cd.querySelector('form').requestSubmit();
    await wait(150);
    if (w.input().cover_path !== 'cover.gif' || w.input().assets.length)
        throw Error('表紙設定と画像の必要時読込');
    await w.save();
    const coverSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(coverSaved);
    document.querySelector('#book-edit').click();
    await wait(100);
    cd = document.querySelector('#metadata-dialog');
    choices = await waitForCoverChoice(cd, 'art/other.gif');
    for (
        let i = 0;
        i < 80 &&
        (cd.querySelector('#cover-preview').hidden || !cd.querySelector('#cover-preview').complete);
        i++
    )
        await wait(25);
    if (
        ![...choices.options].some((o) => o.value === 'art/other.gif') ||
        cd.querySelector('#cover-preview').naturalWidth !== 1
    )
        throw Error('保存再開後の表紙/未使用画像一覧');
    choices.value = 'broken.png';
    choices.dispatchEvent(new Event('change'));
    await wait(100);
    cd.querySelector('form').requestSubmit();
    if (
        !document.querySelector('#metadata-dialog') ||
        !cd.querySelector('[role=alert]').textContent
    )
        throw Error('壊れた表紙の拒否');
    cd.querySelector('#cover-remove').click();
    cd.querySelector('form').requestSubmit();
    await wait(150);
    if (w.input().cover_path) throw Error('表紙解除');
    await invoke('smoke_workspace', { action: 'clear-cover-images' });
    await w.save();
    const noteSource =
        '本文［＃注参照：f1］と文末［＃注参照：e1］。\n［＃改ページ］\n次の頁。\n［＃ここから脚注：f1］\n漢字《かんじ》の説明。\n［＃ここで脚注終わり］\n［＃ここから文末注：e1］\n文末の説明。\n［＃ここで文末注終わり］';
    w.load(noteSource);
    await check();
    await wait(200);
    await showPage(0);
    await wait(150);
    let nd = document.querySelector('#preview').contentDocument;
    nd.querySelector('a[data-note-id=f1]').click();
    await wait(50);
    if (!document.querySelector('#note-popup ruby')) throw Error('脚注ポップアップ');
    [...document.querySelectorAll('#note-popup button')]
        .find((b) => b.textContent === '原稿で編集')
        .click();
    if (w.editor.state.selection.main.head !== noteSource.indexOf('［＃ここから脚注'))
        throw Error('脚注から原稿へ');
    nd.querySelector('a[data-note-id=e1]').click();
    await waitForPreview('#note-e1');
    nd = document.querySelector('#preview').contentDocument;
    if (!nd.getElementById('note-e1')) throw Error('文末注へ移動');
    nd.querySelector('#note-e1 .note-backlinks a').click();
    await waitForPreview('a[data-note-id=e1]');
    if (!document.querySelector('#preview').contentDocument.querySelector('a[data-note-id=e1]'))
        throw Error('注から本文へ戻る');
    w.editor.dispatch({ selection: { anchor: 0, head: 2 } });
    document.querySelector('[data-annotation=linked-note]').click();
    await wait(30);
    const nf = document.querySelector('#note-dialog');
    nf.querySelector('textarea').value = '新しい注';
    nf.querySelector('form').requestSubmit();
    await wait(50);
    if (!w.editor.state.doc.toString().startsWith('本文［＃注参照：n001］'))
        throw Error('選択した本文を残す注の挿入');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.editor.state.doc.toString() !== noteSource) throw Error('注の挿入Undo');
    await w.save();
    const notesSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(notesSaved);
    if (
        notesSaved.project.version !== 4 ||
        w.input().metadata.people.length !== 2 ||
        w.editor.state.doc.toString() !== noteSource
    )
        throw Error('拡張書誌・注の保存再開');
    await stage('colophon');
    document.querySelector('#book-edit').click();
    await wait(30);
    let cf = document.querySelector('#metadata-dialog');
    [...cf.querySelectorAll('[role=tab]')].find((t) => t.textContent === '奥付').click();
    const ce = cf.querySelector('[name=colophon-enabled]');
    if (ce.checked) throw Error('奥付の初期オフ');
    ce.checked = true;
    ce.dispatchEvent(new Event('change', { bubbles: true }));
    cf.querySelector('[name=colophon-heading]').value = '刊記';
    cf.querySelector('[name=colophon-additional]').value = '読者へ\n追記 <&>';
    cf.querySelector('[name=colophon-additional]').dispatchEvent(
        new Event('input', { bubbles: true }),
    );
    for (
        let i = 0;
        i < 40 && !cf.querySelector('#colophon-preview').srcdoc.includes('追記 &lt;&amp;&gt;');
        i++
    )
        await wait(25);
    if (!cf.querySelector('#colophon-preview').srcdoc.includes('追記 &lt;&amp;&gt;'))
        throw Error('奥付の確認欄');
    cf.querySelector('form').requestSubmit();
    await wait(150);
    await check();
    if (
        w.editor.state.doc.toString() !== noteSource ||
        w.pages.length !== 3 ||
        w.pages[2].doc.querySelector('[data-source-line]')
    )
        throw Error('奥付末尾と原稿位置対応');
    w.showPage(0);
    w.showPage(2);
    w.showPage(1);
    const oc = document.querySelector('#outline');
    oc.value = 'colophon';
    oc.dispatchEvent(new Event('change'));
    for (let i = 0; i < 80; i++) {
        const ready = document.querySelector('#preview').contentDocument;
        if (
            ready?.__sourceClickReady &&
            ready.querySelector('.generated-colophon') &&
            ready.body.classList.contains('horizontal-tb')
        )
            break;
        await wait(25);
    }
    let cod = document.querySelector('#preview').contentDocument;
    if (!cod?.querySelector('.generated-colophon') || !cod.body.classList.contains('horizontal-tb'))
        throw Error(
            '目次から奥付/横書き ' +
                JSON.stringify({
                    page: document.querySelector('#pv-name').textContent,
                    value: oc.value,
                    body: cod?.body?.className,
                    html: cod?.body?.innerHTML,
                    status: document.querySelector('#status-msg').textContent,
                }),
        );
    cod.querySelector('.colophon-heading').click();
    await wait(50);
    cf = document.querySelector('#metadata-dialog');
    if (cf.querySelector('[role=tab][aria-selected=true]').textContent !== '奥付')
        throw Error('生成奥付から設定へ');
    [...cf.querySelectorAll('button')].find((b) => b.textContent === '戻る').click();
    await w.save();
    const coSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(coSaved);
    if (
        coSaved.project.version !== 4 ||
        !w.input().metadata.colophon.enabled ||
        w.input().metadata.colophon.additional !== '読者へ\n追記 <&>' ||
        w.editor.state.doc.toString() !== noteSource
    )
        throw Error('奥付保存再開');
    await stage('independent-illustrations');
    await invoke('smoke_workspace', { action: 'seed-cover-images' });
    const pictureSource =
        '前※［＃画像外字（cover.gif）：字］後\n［＃ここから4字下げ］\n［＃図（cover.gif）入る：図の説明］\n説明［＃「説明」はキャプション］\n［＃ここで字下げ終わり］\n後の本文';
    w.load(pictureSource);
    await check();
    const picturePage = w.pages.findIndex((p) => p.doc.querySelector('.illustration-page'));
    if (picturePage < 0) throw Error('独立図版ページ');
    await showPage(picturePage);
    for (let i = 0; i < 80; i++) {
        const d = document.querySelector('#preview').contentDocument;
        if (d?.__sourceClickReady && d.querySelector('.illustration-page img')?.complete) break;
        await wait(25);
    }
    let pd = document.querySelector('#preview').contentDocument;
    const pf = pd.querySelector('.illustration-page');
    if (
        !pf ||
        !pd.body.classList.contains('horizontal-tb') ||
        pf.querySelector('.indent') ||
        !pf.querySelector('p.caption') ||
        pd.querySelector('img.gaiji')
    )
        throw Error('図版/キャプションの独立と行内外字の分離');
    const pr = pf.getBoundingClientRect(),
        ir = pf.querySelector('figure img').getBoundingClientRect();
    if (
        !ir.width ||
        !ir.height ||
        Math.abs((ir.left + ir.right) / 2 - (pr.left + pr.right) / 2) > 2
    )
        throw Error('図版の中央配置');
    await w.save();
    const picSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(picSaved);
    if (w.editor.state.doc.toString() !== pictureSource) throw Error('独立図版の原稿保持');
    await invoke('smoke_workspace', { action: 'clear-cover-images' });
    await stage('separator-alignment');
    w.load('本文');
    document.querySelector('[data-annotation=separator]').click();
    await wait(30);
    let af = document.querySelector('#annotation-dialog');
    af.querySelector('[name=style]').value = '破線';
    af.querySelector('[name=length]').value = '13';
    af.querySelector('form').requestSubmit();
    await wait(30);
    if (w.editor.state.doc.toString() !== '［＃区切り線、破線、13字］\n本文')
        throw Error('区切り線の挿入');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.editor.state.doc.toString() !== '本文') throw Error('区切り線Undo');
    document.querySelector('[data-annotation=alignment]').click();
    await wait(30);
    af = document.querySelector('#annotation-dialog');
    af.querySelector('[name=alignment]').value = '右揃え';
    af.querySelector('[name=scope]').value = 'line';
    af.querySelector('form').requestSubmit();
    await wait(30);
    if (w.editor.state.doc.toString() !== '［＃右揃え］本文') throw Error('文字揃えの挿入');
    const lineSource =
        '［＃区切り線、実線、10字］\n［＃区切り線、破線、13字］\n［＃区切り線、点線、6字］\n［＃中央揃え］本文';
    w.load(lineSource);
    await w.save();
    const lineSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(lineSaved);
    if (w.editor.state.doc.toString() !== lineSource) throw Error('区切り線/文字揃えの保存再開');
    await check();
    for (
        let i = 0;
        i < 80 && !document.querySelector('#preview').contentDocument?.__sourceClickReady;
        i++
    )
        await wait(25);
    const ld = document.querySelector('#preview').contentDocument;
    if (
        ld.querySelectorAll('hr.separator').length !== 3 ||
        getComputedStyle(ld.querySelector('.text-aligned')).textAlign !== 'center'
    )
        throw Error('区切り線/文字揃えの描画');
    const lr = ld.querySelector('hr.separator').getBoundingClientRect();
    const lv = getComputedStyle(ld.body).writingMode === 'vertical-rl';
    if ((lv ? lr.height : lr.width) < 100 || (lv ? lr.width : lr.height) > 3)
        throw Error('区切り線の寸法 ' + JSON.stringify({ vertical: lv, rect: lr }));
    await stage('tables');
    const nativeTableBody = '項目\t内容\n親《おや》😀\t説明文の折り返しを確認します。\n\t',
        nativeTableRaw = '前\n' + nativeTableBody + '\n後';
    w.load(nativeTableRaw);
    w.editor.dispatch({ selection: { anchor: 2, head: 2 + nativeTableBody.length } });
    document.querySelector('[data-annotation="table"]').click();
    await wait(20);
    const nativeTableDialog = document.querySelector('#table-dialog');
    if (nativeTableDialog.querySelector('#table-data').value !== nativeTableBody)
        throw Error('表の選択行');
    nativeTableDialog.querySelector('#table-header').checked = true;
    nativeTableDialog
        .querySelector('form')
        .dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await wait(20);
    const nativeTableSource = nativeTableRaw.replace(
        nativeTableBody,
        '［＃ここから表、先頭行は見出し］\n' + nativeTableBody + '\n［＃ここで表終わり］',
    );
    if (w.input().source !== nativeTableSource) throw Error('表の挿入');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.input().source !== nativeTableRaw) throw Error('表Undo');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'redo' }));
    const nativeTableMode = document.querySelector('#mode'),
        nativeTablePreviousMode = nativeTableMode.value;
    for (const nativeTableWriting of ['vertical_rl', 'horizontal_tb']) {
        nativeTableMode.value = nativeTableWriting;
        nativeTableMode.dispatchEvent(new Event('change'));
        await check();
        await showPage(0);
        for (
            let i = 0;
            i < 80 &&
            !document.querySelector('#preview').contentDocument?.querySelector('.sora-table');
            i++
        )
            await wait(25);
        const nativeTableDoc = document.querySelector('#preview').contentDocument,
            nativeTable = nativeTableDoc.querySelector('.sora-table');
        if (
            !nativeTable ||
            nativeTable.rows.length !== 3 ||
            nativeTable.querySelectorAll('th[scope="col"]').length !== 2 ||
            nativeTableDoc.defaultView.getComputedStyle(nativeTable).writingMode !== 'horizontal-tb'
        )
            throw Error('表の構造・組方向');
        const nativeTableCell = nativeTable.rows[1].cells[0].querySelector('p'),
            nativeTableRect = nativeTableCell.getBoundingClientRect();
        nativeTableCell.dispatchEvent(
            new MouseEvent('click', {
                bubbles: true,
                clientX: nativeTableRect.left + nativeTableRect.width / 2,
                clientY: nativeTableRect.top + nativeTableRect.height / 2,
            }),
        );
        if (w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number !== 4)
            throw Error('表セルの元行');
        const nativeEmptyCell = nativeTable.rows[2].cells[1].querySelector('p'),
            nativeEmptyRect = nativeEmptyCell.getBoundingClientRect();
        nativeEmptyCell.dispatchEvent(
            new MouseEvent('click', {
                bubbles: true,
                clientX: nativeEmptyRect.left + nativeEmptyRect.width / 2,
                clientY: nativeEmptyRect.top + nativeEmptyRect.height / 2,
            }),
        );
        if (w.editor.state.selection.main.head !== nativeTableSource.indexOf('\n\t\n') + 2)
            throw Error('空セルの元位置');
    }
    await w.save();
    const nativeTableSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(nativeTableSaved);
    if (w.input().source !== nativeTableSource) throw Error('表の保存再開');
    nativeTableMode.value = nativeTablePreviousMode;
    nativeTableMode.dispatchEvent(new Event('change'));
    await stage('links');
    const linkRaw = '前\n説明\n［＃章：参照先の章］\n末尾';
    w.load(linkRaw);
    w.editor.dispatch({ selection: { anchor: linkRaw.indexOf('末尾') } });
    document.querySelector('[data-annotation="referenceTarget"]').click();
    await wait(20);
    let linkDialog = document.querySelector('#annotation-dialog');
    linkDialog.querySelector('[name=id]').value = 'native-d';
    linkDialog.querySelector('form').dispatchEvent(new Event('input', { bubbles: true }));
    linkDialog
        .querySelector('form')
        .dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await wait(20);
    const linkTarget = linkRaw.replace('末尾', '［＃参照先：native-d］\n末尾');
    if (w.input().source !== linkTarget) throw Error('参照先の挿入');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.input().source !== linkRaw) throw Error('参照先Undo');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'redo' }));
    w.editor.dispatch({ selection: { anchor: 2, head: 4 } });
    document.querySelector('[data-annotation="crossReference"]').click();
    await wait(20);
    linkDialog = document.querySelector('#annotation-dialog');
    if (linkDialog.querySelector('[name=label]').value !== '説明') throw Error('リンクの選択文字');
    linkDialog.querySelector('[name=id]').value = 'native-d';
    linkDialog
        .querySelector('form')
        .dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await wait(20);
    const linkSource =
        linkTarget.replace('説明', '［＃参照（native-d）：説明］') +
        '\n［＃外部リンク（https://example.org/?a=1&b=2）：資料］';
    w.load(linkSource);
    const linkMode = document.querySelector('#mode'),
        previousLinkMode = linkMode.value;
    for (const linkWriting of ['vertical_rl', 'horizontal_tb']) {
        linkMode.value = linkWriting;
        linkMode.dispatchEvent(new Event('change'));
        await check();
        await showPage(0);
        for (
            let i = 0;
            i < 80 &&
            !document.querySelector('#preview').contentDocument?.querySelector('a.cross-reference');
            i++
        )
            await wait(25);
        document
            .querySelector('#preview')
            .contentDocument.querySelector('a.cross-reference')
            .click();
        for (
            let i = 0;
            i < 80 &&
            !document.querySelector('#preview').contentDocument?.getElementById('xref-native-d');
            i++
        )
            await wait(25);
        const linkDoc = document.querySelector('#preview').contentDocument;
        if (
            !linkDoc.getElementById('xref-native-d') ||
            !linkDoc.querySelector('a.external-link') ||
            w.input().source !== linkSource
        )
            throw Error('リンクの章移動・原稿維持');
    }
    let unsafeRejected = false;
    try {
        await invoke('open_external', { url: 'javascript:alert(1)' });
    } catch {
        unsafeRejected = true;
    }
    if (!unsafeRejected) throw Error('外部リンクURLの検証');
    await w.save();
    const linkSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(linkSaved);
    if (w.input().source !== linkSource) throw Error('リンクの保存再開');
    linkMode.value = previousLinkMode;
    linkMode.dispatchEvent(new Event('change'));
    await stage('lists');
    const listBody =
            '親《おや》😀\n' +
            '長い項目は折り返しても文字の開始位置を揃えて表示します。'.repeat(6) +
            '\n\n末尾',
        listRaw = '前\n' + listBody + '\n後';
    w.load(listRaw);
    const listFrom = listRaw.indexOf('親');
    w.editor.dispatch({ selection: { anchor: listFrom, head: listFrom + listBody.length } });
    document.querySelector('[data-annotation="番号付きリスト"]').click();
    const listSource = listRaw.replace(
        listBody,
        '［＃ここから番号付きリスト］\n' + listBody + '\n［＃ここで番号付きリスト終わり］',
    );
    if (w.input().source !== listSource) throw Error('リスト範囲挿入');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.input().source !== listRaw) throw Error('リストUndo');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'redo' }));
    const listMode = document.querySelector('#mode'),
        previousListMode = listMode.value;
    for (const listWriting of ['vertical_rl', 'horizontal_tb']) {
        listMode.value = listWriting;
        listMode.dispatchEvent(new Event('change'));
        await check();
        for (
            let i = 0;
            i < 80 && !document.querySelector('#preview').contentDocument?.__sourceClickReady;
            i++
        )
            await wait(25);
        const ld = document.querySelector('#preview').contentDocument,
            ol = ld.querySelector('ol.sora-list');
        if (
            !ol ||
            ol.children.length !== 4 ||
            ol.children[3].value !== 3 ||
            ol.querySelectorAll('.list-gap').length !== 1
        )
            throw Error('実リスト/番号/空行');
        const lp = ol.children[1].querySelector('p'),
            lr = ld.createRange();
        lr.selectNodeContents(lp);
        const rects = [...lr.getClientRects()].filter((r) => r.width && r.height),
            v = listWriting === 'vertical_rl';
        if (
            getComputedStyle(lp).textIndent !== '0px' ||
            rects.length < 2 ||
            rects.some((r) => Math.abs((v ? r.y : r.x) - (v ? rects[0].y : rects[0].x)) > 1.1)
        )
            throw Error('リスト折り返しの位置');
        lp.click();
        if (w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number !== 4)
            throw Error('リスト項目の元行移動');
    }
    await stage('lists-measured');
    await w.save();
    await stage('lists-saved');
    const listSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(listSaved);
    await stage('lists-reopened');
    if (w.input().source !== listSource || !w.pages[0].doc.querySelector('ol.sora-list'))
        throw Error('リスト保存再開');
    await stage('lists-unordered');
    w.load(listRaw);
    w.editor.dispatch({ selection: { anchor: listFrom, head: listFrom + listBody.length } });
    document.querySelector('[data-annotation="箇条書き（番号なし）"]').click();
    await check();
    if (!w.pages[0].doc.querySelector('ul.sora-list')) throw Error('番号なしリストの実表示');
    listMode.value = previousListMode;
    listMode.dispatchEvent(new Event('change'));
    await stage('multiline-captions');
    await invoke('smoke_workspace', { action: 'seed-cover-images' });
    const captionBody = '港《みなと》\n撮影😀情報',
        captionRaw = '前\n［＃図（cover.gif）入る］\n' + captionBody + '\n後';
    w.load(captionRaw);
    const captionFrom = captionRaw.indexOf('港');
    w.editor.dispatch({
        selection: { anchor: captionFrom, head: captionFrom + captionBody.length },
    });
    document.querySelector('[data-annotation="キャプション（複数行）"]').click();
    const captionSource = captionRaw.replace(
        captionBody,
        '［＃ここからキャプション］\n' + captionBody + '\n［＃ここでキャプション終わり］',
    );
    if (w.input().source !== captionSource) throw Error('複数行キャプションの範囲挿入');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.input().source !== captionRaw) throw Error('複数行キャプションUndo');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'redo' }));
    await check();
    await showPage(1);
    for (let i = 0; i < 80; i++) {
        const d = document.querySelector('#preview').contentDocument;
        if (
            d?.querySelector('.caption-group') &&
            d.__sourceClickReady &&
            [...d.images].every((img) => img.complete && img.naturalWidth)
        )
            break;
        await wait(25);
    }
    const cdoc = document.querySelector('#preview').contentDocument,
        cgroup = cdoc.querySelector('.caption-group');
    if (
        !cgroup ||
        cgroup.querySelectorAll('p.caption').length !== 2 ||
        getComputedStyle(cgroup).writingMode !== 'horizontal-tb'
    )
        throw Error('複数行キャプションの実表示');
    const ci = cdoc.querySelector('figure img').getBoundingClientRect(),
        cg = cgroup.getBoundingClientRect();
    if (cg.top < ci.bottom - 1) throw Error('図版とキャプションの重なり');
    cgroup.querySelector('p.caption:last-child').click();
    if (w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number !== 5)
        throw Error('複数行キャプションの元行移動');
    await w.save();
    const captionSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(captionSaved);
    if (w.input().source !== captionSource || !w.pages[1].doc.querySelector('.caption-group'))
        throw Error('複数行キャプションの保存再開');
    await invoke('smoke_workspace', { action: 'clear-cover-images' });
    await stage('multiline-headings');
    const headingSource =
        '［＃ここから中見出し］\n見本《みほん》の詩集\n副題\n［＃ここで中見出し終わり］\n［＃ここから大見出し］\n第一章\n副題\n［＃ここで大見出し終わり］\n本文\n［＃ここから大見出し］\n第二章\n副題\n［＃ここで大見出し終わり］\n後半';
    w.load(headingSource);
    await check();
    let headingOutline = document.querySelector('#outline');
    if (
        [...headingOutline.options]
            .filter((o) => o.value !== 'colophon')
            .map((o) => o.text)
            .join('|') !== '目次|見本の詩集 副題'
    )
        throw Error('複数行中見出しの目次');
    headingOutline.selectedIndex = 1;
    headingOutline.dispatchEvent(new Event('change'));
    if (w.editor.state.doc.lineAt(w.editor.state.selection.main.head).number !== 2)
        throw Error('複数行見出しの先頭行移動');
    const headingSplit = document.querySelector('#chapter-split'),
        previousSplit = headingSplit.checked;
    headingSplit.checked = true;
    headingSplit.dispatchEvent(new Event('change'));
    await check();
    headingOutline = document.querySelector('#outline');
    if (
        [...headingOutline.options]
            .filter((o) => o.value !== 'colophon')
            .map((o) => o.text)
            .join('|') !== '目次|見本の詩集 副題|第一章 副題|第二章 副題' ||
        w.pages.length !== 3 + (w.input().metadata.colophon?.enabled ? 1 : 0)
    )
        throw Error('複数行大見出しの目次/章分割');
    await w.save();
    const headingSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(headingSaved);
    if (
        w.input().source !== headingSource ||
        headingSaved.project.version !== 5 ||
        [...document.querySelector('#outline').options].filter((o) => o.value !== 'colophon')
            .length !== 4
    )
        throw Error('複数行見出しの保存再開');
    headingSplit.checked = previousSplit;
    headingSplit.dispatchEvent(new Event('change'));
    await check();
    await stage('image-gaiji-input');
    await invoke('smoke_workspace', { action: 'seed-cover-images' });
    w.load('前後');
    w.editor.dispatch({ selection: { anchor: 1 } });
    document.querySelector('[data-annotation=image-gaiji]').click();
    for (
        let i = 0;
        i < 80 &&
        !document.querySelector('#image-gaiji-dialog #cover-images option[value="cover.gif"]');
        i++
    )
        await wait(25);
    const gd = document.querySelector('#image-gaiji-dialog'),
        gs = gd.querySelector('#cover-images');
    gs.value = 'cover.gif';
    gs.dispatchEvent(new Event('change'));
    for (let i = 0; i < 80 && gd.querySelector('#cover-preview').hidden; i++) await wait(25);
    if (gd.querySelector('#cover-preview').hidden) throw Error('画像外字の実画像確認');
    gd.querySelector('[name=gaiji-alt]').value = '試験記号';
    gd.querySelector('[name=gaiji-reading]').value = 'しるし';
    gd.querySelector('form').dispatchEvent(new Event('input', { bubbles: true }));
    gd.querySelector('form').requestSubmit();
    await wait(100);
    const gaijiSource = '前｜※［＃画像外字（cover.gif）：試験記号］《しるし》後';
    if (w.input().source !== gaijiSource) throw Error('画像外字の実挿入');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
    if (w.input().source !== '前後') throw Error('画像外字のUndo');
    window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'redo' }));
    await w.save();
    const gaijiSaved = await invoke('smoke_workspace', { action: 'load-saved-project' });
    await w.open(gaijiSaved);
    if (w.input().source !== gaijiSource) throw Error('画像外字の保存再開');
    await check();
    for (let i = 0; i < 80; i++) {
        const image = document
            .querySelector('#preview')
            .contentDocument?.querySelector('img.gaiji');
        if (image?.complete && image.naturalWidth === 1) break;
        await wait(25);
    }
    const gi = document.querySelector('#preview').contentDocument?.querySelector('img.gaiji');
    if (!gi || !gi.complete || gi.naturalWidth !== 1) throw Error('画像外字の実プレビュー');
    await invoke('smoke_workspace', { action: 'clear-cover-images' });
    await stage('automatic-numbers');
    const nativeNumberMode = document.querySelector('#mode'),
        nativeNumberPreviousMode = nativeNumberMode.value,
        nativeNumberSource =
            '本文12・100\n［＃ここから番号付きリスト］\n' +
            Array.from({ length: 100 }, (_, i) => '項目' + (i + 1)).join('\n') +
            '\n［＃ここで番号付きリスト終わり］\n' +
            Array.from({ length: 12 }, (_, i) => '注参照［＃注参照：native-auto-' + i + '］').join(
                '\n',
            ) +
            '\n' +
            Array.from({ length: 12 }, () => '再参照［＃注参照：native-auto-0］').join('\n') +
            '\n' +
            Array.from(
                { length: 12 },
                (_, i) =>
                    '［＃ここから脚注：native-auto-' + i + '］\n注の本文\n［＃ここで脚注終わり］',
            ).join('\n');
    for (const nativeNumberWriting of ['vertical_rl', 'horizontal_tb']) {
        nativeNumberMode.value = nativeNumberWriting;
        nativeNumberMode.dispatchEvent(new Event('change'));
        w.load(nativeNumberSource);
        await check();
        await showPage(0);
        for (
            let i = 0;
            i < 80 && !document.querySelector('#preview').contentDocument?.__sourceClickReady;
            i++
        )
            await wait(25);
        const nativeNumberDoc = document.querySelector('#preview').contentDocument;
        for (const nativeNumberSelector of [
            'li[value="1"] .auto-number',
            'li[value="12"] .auto-number',
            'li[value="100"] .auto-number',
            '.note-ref .auto-number',
            '#note-native-auto-11 .note-label .auto-number',
        ]) {
            const e = nativeNumberDoc.querySelector(nativeNumberSelector);
            if (!e) throw Error('自動番号の欠落 ' + nativeNumberSelector);
            const c = nativeNumberDoc.defaultView.getComputedStyle(e),
                r = e.getBoundingClientRect(),
                size = parseFloat(c.fontSize);
            if (
                c.textOrientation !== 'upright' ||
                c.textCombineUpright !== (e.textContent.length <= 3 ? 'all' : 'none')
            )
                throw Error('自動番号の組方向 ' + nativeNumberSelector);
            if (
                nativeNumberWriting === 'vertical_rl' &&
                (e.textContent.length <= 3 ? r.height > size * 1.2 : r.height < size * 3.8)
            )
                throw Error('自動番号の寸法 ' + nativeNumberSelector);
        }
        if (nativeNumberDoc.querySelectorAll('#note-native-auto-0 .note-backlinks a').length !== 1)
            throw Error('注の戻り先は一つ');
        if (nativeNumberDoc.querySelector('.list-marker-period')?.textContent !== '．')
            throw Error('リストの全角ピリオド');
        if (w.input().source !== nativeNumberSource) throw Error('自動番号で原稿変更');
    }
    nativeNumberMode.value = nativeNumberPreviousMode;
    nativeNumberMode.dispatchEvent(new Event('change'));
    await stage('note-return-gaiji');
    await invoke('smoke_workspace', { action: 'seed-cover-images' });
    const finalPolishSource =
        '［＃章：前］\n漢※［＃画像外字（cover.gif）：G］字\n前［＃注参照：polish-e］\n［＃章：後］\n後［＃注参照：polish-e］\n［＃ここから文末注：polish-e］\n注の説明\n［＃ここで文末注終わり］';
    const finalPolishMode = document.querySelector('#mode'),
        finalPolishPrevious = finalPolishMode.value,
        gaijiGeometry = [];
    for (const finalPolishWriting of ['vertical_rl', 'horizontal_tb']) {
        finalPolishMode.value = finalPolishWriting;
        finalPolishMode.dispatchEvent(new Event('change'));
        w.load(finalPolishSource);
        await check();
        await showPage(0);
        for (let i = 0; i < 80; i++) {
            const d = document.querySelector('#preview').contentDocument;
            if (d?.__sourceClickReady && d.querySelector('img.gaiji')?.complete) break;
            await wait(25);
        }
        const d = document.querySelector('#preview').contentDocument,
            img = d.querySelector('img.gaiji'),
            r = img.getBoundingClientRect(),
            range = d.createRange();
        range.setStart(img.previousSibling, 0);
        range.setEnd(img.previousSibling, 1);
        const t = range.getBoundingClientRect(),
            dx = r.x + r.width / 2 - t.x - t.width / 2;
        if (finalPolishWriting === 'vertical_rl' && Math.abs(dx) > 0.65)
            throw Error('縦書き外字の中心');
        gaijiGeometry.push({ mode: finalPolishWriting, dx });
        for (const [index, serial] of [
            [0, 1],
            [1, 2],
            [0, 1],
        ]) {
            await showPage(index);
            for (
                let i = 0;
                i < 80 && !document.querySelector('#preview').contentDocument?.__sourceClickReady;
                i++
            )
                await wait(25);
            document
                .querySelector('#preview')
                .contentDocument.getElementById('note-ref-' + serial)
                .click();
            for (let i = 0; i < 80; i++) {
                const doc = document.querySelector('#preview').contentDocument;
                if (
                    doc?.__sourceClickReady &&
                    doc.querySelector('#note-polish-e .note-backlinks a')?.getAttribute('href') ===
                        '#note-ref-' + serial
                )
                    break;
                await wait(25);
            }
            const doc = document.querySelector('#preview').contentDocument,
                backlinks = doc.querySelectorAll('#note-polish-e .note-backlinks a');
            if (
                backlinks.length !== 1 ||
                backlinks[0].getAttribute('href') !== '#note-ref-' + serial
            )
                throw Error('注の参照元へ一つの戻り先');
            backlinks[0].click();
            for (
                let i = 0;
                i < 80 &&
                document
                    .querySelector('#preview')
                    .contentDocument?.body?.getAttribute('data-preview-page-index') !==
                    String(index);
                i++
            )
                await wait(25);
            if (
                document
                    .querySelector('#preview')
                    .contentDocument?.body?.getAttribute('data-preview-page-index') !==
                String(index)
            )
                throw Error('元の参照ページへ戻れない');
        }
        if (w.input().source !== finalPolishSource) throw Error('注/外字で原稿変更');
    }
    finalPolishMode.value = finalPolishPrevious;
    finalPolishMode.dispatchEvent(new Event('change'));
    await invoke('smoke_workspace', { action: 'clear-cover-images' });
    await stage('review-boundaries');
    const nativeReviewSource =
        '［＃外部リンク（https://example.org/）：資料］\n［＃ここから表］\n甲\t乙\n［＃ここで表終わり］\u000c後';
    w.load(nativeReviewSource);
    await check();
    await showPage(0);
    for (
        let i = 0;
        i < 80 &&
        !document.querySelector('#preview').contentDocument?.querySelector('a.external-link');
        i++
    )
        await wait(25);
    const nativeReviewLink = document
        .querySelector('#preview')
        .contentDocument.querySelector('a.external-link');
    if (!nativeReviewLink || !w.pages.some((p) => p.doc.querySelector('.page-break')))
        throw Error('改ページ境界の保持');
    w.editor.dispatch({ changes: { from: 0, insert: '変更' } });
    nativeReviewLink.setAttribute('href', '#stay');
    const nativeReviewEvent = new MouseEvent('click', { bubbles: true, cancelable: true });
    nativeReviewLink.dispatchEvent(nativeReviewEvent);
    if (!nativeReviewEvent.defaultPrevented) throw Error('古いプレビューのリンク遷移抑止');
    await stage('window-headings');
    const windowHeadingGeometry = await (
        await import('/window-heading-native-test.mjs')
    ).testWindowHeadings(w, invoke, wait);
    await stage('editor-drag');
    document.querySelector('button[data-view="split"]').click();
    const editorDragSource = '青空の星😀\n次の行';
    for (const copy of [false, true]) {
        w.load(editorDragSource);
        await w.flushBackup();
        await wait(80);
        const v = w.editor,
            from = 1,
            to = 4,
            selected = editorDragSource.slice(from, to);
        v.dispatch({ selection: { anchor: from, head: to } });
        v.focus();
        await wait(20);
        const data = new DataTransfer();
        v.contentDOM.dispatchEvent(
            new DragEvent('dragstart', { dataTransfer: data, bubbles: true, cancelable: true }),
        );
        const point = v.coordsAtPos(v.state.doc.length);
        if (!point) throw Error('ドラッグ先の座標');
        const eventArgs = {
            dataTransfer: data,
            bubbles: true,
            cancelable: true,
            clientX: point.left + 1,
            clientY: (point.top + point.bottom) / 2,
            ...(copy
                ? /Mac/.test(navigator.platform)
                    ? { altKey: true }
                    : { ctrlKey: true }
                : {}),
        };
        v.contentDOM.dispatchEvent(new DragEvent('dragover', eventArgs));
        let marker;
        for (let i = 0; i < 100; i++) {
            marker = document.querySelector('.cm-dropCursor');
            if (marker && marker.getBoundingClientRect().height > 0) break;
            await wait(20);
        }
        if (
            !marker ||
            marker.getBoundingClientRect().height <= 0 ||
            parseFloat(getComputedStyle(marker).borderLeftWidth) < 2
        )
            throw Error(
                'ドラッグ挿入位置の目印 ' +
                    JSON.stringify({
                        marker: !!marker,
                        height: marker?.getBoundingClientRect().height,
                        border: marker && getComputedStyle(marker).borderLeftWidth,
                        point,
                        types: [...data.types],
                        viewport: { width: innerWidth, height: innerHeight },
                        editor: v.contentDOM.getBoundingClientRect().toJSON(),
                    }),
            );
        v.contentDOM.dispatchEvent(new DragEvent('drop', eventArgs));
        v.contentDOM.dispatchEvent(new DragEvent('dragend', { dataTransfer: data, bubbles: true }));
        const expected =
            (copy
                ? editorDragSource
                : editorDragSource.slice(0, from) + editorDragSource.slice(to)) + selected;
        if (v.state.doc.toString() !== expected) throw Error('文字ドラッグの移動/コピー');
        window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'undo' }));
        if (v.state.doc.toString() !== editorDragSource) throw Error('文字ドラッグの一括Undo');
        window.dispatchEvent(new CustomEvent('soraepub-menu', { detail: 'redo' }));
        if (v.state.doc.toString() !== expected) throw Error('文字ドラッグのRedo');
        const files = new DataTransfer();
        files.items.add(new File(['取り込まない内容'], 'sample.txt', { type: 'text/plain' }));
        const fileDrop = new DragEvent('drop', {
            dataTransfer: files,
            bubbles: true,
            cancelable: true,
        });
        v.contentDOM.dispatchEvent(fileDrop);
        if (!fileDrop.defaultPrevented || v.state.doc.toString() !== expected)
            throw Error('ファイル誤挿入の抑止');
    }
    await stage('appearance');
    await (await import('/appearance-native-test.mjs')).testAppearance(w, invoke, wait);
    w.load(source);
    await w.save();
    payload.metadata = w.input().metadata;
    payload.source =
        noteSource +
        '\n' +
        lineSource +
        '\n' +
        linkSource +
        '\n' +
        nativeTableSource +
        '\n' +
        nativeReviewSource +
        '\n' +
        nativeNumberSource;
    await stage('before-export');
    const epub = await invoke('export', { input: payload });
    await stage('exported');
    await invoke('smoke_report', {
        report: {
            ok: true,
            version: document.querySelector('#version').textContent,
            codeMirror: true,
            editorDrag: true,
            appearance: true,
            previewZoom: true,
            followMarker: true,
            editorFileDropGuard: true,
            warichuGeometry,
            windowHeadingGeometry,
            parameterizedAnnotations: true,
            separatorsAlignment: true,
            independentIllustrations: true,
            nestedAnnotations: true,
            previewClicks: true,
            geometry,
            previewFollow: true,
            metadataCover: true,
            imageGaijiInput: true,
            multilineHeadings: true,
            multilineCaptions: true,
            lists: true,
            links: true,
            tables: true,
            reviewBoundaries: true,
            automaticNumbers: true,
            singleNoteReturn: true,
            gaijiGeometry,
            colophon: true,
            searchTail: true,
            pages: w.pages.length,
            nativeSave: true,
            reopened: true,
            epubBytes: epub.length,
            epub,
        },
    });
} catch (e) {
    await invoke('smoke_report', { report: { ok: false, error: String(e) } });
}
