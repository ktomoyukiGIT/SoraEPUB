// 現行の専用画面を実コアに接続し、OSダイアログだけを模擬する。
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const { spawn } = require('node:child_process');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || '/tmp/soraepub-browser-tests/node_modules/playwright-core');

(async () => {
    const gui = spawn(path.resolve('target/debug/examples/gui'), ['--port', '0']);
    let server, browser;
    const deadline = setTimeout(() => { console.error('画面試験の制限時間を超えました'); gui.kill(); process.exit(1); }, 90000);
    gui.stderr.on('data', data => process.stderr.write(data));
    try {
        const api = await new Promise((resolve, reject) => {
            gui.stdout.on('data', data => { const url = String(data).match(/http:\/\/127\.0\.0\.1:\d+/); if (url) resolve(url[0]); });
            gui.on('error', reject);
            gui.on('exit', code => reject(Error(`変換サービスの起動失敗: ${code}`)));
        });
        console.log('実コアの試験サービスを起動');
        const root = path.resolve('target/desktop-ui');
        server = http.createServer((req, res) => {
            const file = path.resolve(root, '.' + (req.url === '/' ? '/index.html' : req.url));
            if (!file.startsWith(root + path.sep)) return res.writeHead(403).end();
            try {
                res.setHeader('Content-Type', ({ '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css' })[path.extname(file)] || 'application/octet-stream');
                res.end(fs.readFileSync(file));
            } catch { res.writeHead(404).end(); }
        });
        await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
        browser = await chromium.launch({ executablePath: process.env.SORAEPUB_CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true });
        console.log('試験用Chromeを起動');
        const page = await browser.newPage(), calls = [], errors = [];
        let nextFile = null, replaceAllowed = true, exportReply, capturedImport = false;
        page.on('pageerror', error => errors.push(error.message));
        await page.exposeFunction('nativeInvoke', async (cmd, args) => {
            calls.push({ cmd, args });
            if (cmd === 'preview') {
                const response = await fetch(api + '/api/preview', { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: api }, body: JSON.stringify(args.input) });
                assert.ok(response.ok, await response.clone().text());
                return response.json();
            }
            if (cmd === 'book_css') return (await fetch(api + '/book.css')).text();
            if (cmd === 'recovery_init') return { enabled: false };
            if (cmd === 'image_warnings') return [];
            if (cmd === 'current_image_folder') return null;
            if (cmd === 'open_file') return nextFile;
            if (cmd === 'confirm_replace') return replaceAllowed;
            if (cmd === 'export_file' && exportReply) return exportReply.promise;
            return true;
        });
        await page.addInitScript(() => window.__TAURI__ = {
            core: { invoke: (command, args) => window.nativeInvoke(command, args) },
            window: { getCurrentWindow: () => ({ onCloseRequested: async callback => { window.__requestClose = () => callback({ preventDefault() {} }); } }) }
        });
        await page.goto(`http://127.0.0.1:${server.address().port}/`);
        await page.waitForSelector('.cm-content');
        await page.evaluate(async () => (await import('/app.js')).workspace.ready);
        const input = () => page.evaluate(async () => (await import('/app.js')).workspace.input());
        const menu = detail => page.evaluate(detail => window.dispatchEvent(new CustomEvent('soraepub-menu', { detail })), detail);
        const project = { format: 'soraepub-project', version: 4, title: '前の本', creator: '前の作者', identifier: 'old-id', writing_mode: 'horizontal_tb', source: '一頁\n［＃改ページ］\n二頁', assets: [{ path: 'cover.png', media_type: 'image/png', data: [1, 2, 3], cover: true }], cover_path: 'cover.png', metadata: { series: { name: '作品集' } } };
        const openProject = () => page.evaluate(async project => (await import('/app.js')).workspace.open({ name: 'old.sora', project }), project);
        console.log('既存の本を読み込み');
        await openProject();
        await page.evaluate(async () => (await import('/app.js')).workspace.showPage(1));
        await menu('new');
        await page.waitForFunction(() => document.querySelector('#book-label').textContent === '未設定');
        assert.equal(await page.locator('#mode').inputValue(), 'vertical_rl');
        assert.equal((await input()).title, '');
        assert.notEqual((await input()).identifier, 'old-id');
        assert.equal((await input()).source, '');
        // 開始頁のリセットを、新しい原稿に二頁あっても先頭が出ることで検証する。
        await page.evaluate(async () => { const w = (await import('/app.js')).workspace; w.load('先頭\n［＃改ページ］\n末尾'); await w.check(); });
        assert.match(await page.locator('#preview').contentFrame().locator('body').innerText(), /先頭/);
        assert.doesNotMatch(await page.locator('#preview').contentFrame().locator('body').innerText(), /末尾/);
        await openProject();
        nextFile = { name: 'next.txt', data: [...new TextEncoder().encode('新しい本文')], project: null };
        const readText = async choice => {
            await menu('import');
            await page.waitForSelector('#text-import-dialog');
            if (process.env.SORAEPUB_IMPORT_SCREENSHOT && !capturedImport) {
                await page.locator('#text-import-dialog').screenshot({ path: process.env.SORAEPUB_IMPORT_SCREENSHOT });
                capturedImport = true;
            }
            await page.getByRole('button', { name: choice, exact: true }).click();
            await page.waitForFunction(() => /開きました：|取り消しました/.test(document.querySelector('#status-msg').textContent));
        };
        const beforeCancel = await input(), resets = () => calls.filter(c => c.cmd === 'reset_save_path').length;
        const resetCount = resets();
        await readText('戻る');
        assert.deepEqual(await input(), beforeCancel);
        assert.equal(resets(), resetCount);
        await readText('今の本の本文を入れ替える');
        await page.waitForFunction(() => document.querySelector('.cm-content').textContent.includes('新しい本文'));
        let result = await input();
        assert.equal(result.title, '前の本');
        assert.equal(result.identifier, 'old-id');
        assert.equal(result.cover_path, 'cover.png');
        assert.deepEqual(result.assets, beforeCancel.assets);
        assert.deepEqual(result.metadata, beforeCancel.metadata);
        assert.equal(result.writing_mode, 'horizontal_tb');
        assert.equal(resets(), resetCount);
        // 未保存原稿の置き換えを拒否したときも本の内容を保つ。
        replaceAllowed = false;
        const beforeReject = await input();
        await readText('新しい本として開く');
        await page.waitForFunction(() => document.querySelector('#status-msg').textContent.includes('取り消しました'));
        assert.deepEqual(await input(), beforeReject);
        replaceAllowed = true;
        await readText('新しい本として開く');
        await page.waitForFunction(() => document.querySelector('#book-label').textContent === '未設定');
        result = await input();
        assert.equal(result.source, '新しい本文');
        assert.equal(result.title, '');
        assert.notEqual(result.identifier, 'old-id');
        assert.equal(result.cover_path, null);
        assert.equal(result.writing_mode, 'vertical_rl');
        assert.deepEqual(result.assets, []);
        assert.equal(resets(), resetCount + 1);
        // 書名が空でも同じ本の表示名と保存先を保つ。
        await page.evaluate(async project => (await import('/app.js')).workspace.open({ name: 'mybook.sora', project: { ...project, title: '', cover_path: null, assets: [] } }), project);
        nextFile.name = 'kaikou_v2.txt';
        await readText('今の本の本文を入れ替える');
        assert.equal(await page.locator('#doc-name').innerText(), 'mybook.sora');
        await page.evaluate(async () => (await import('/app.js')).workspace.save());
        assert.equal(await page.locator('#doc-name').innerText(), 'mybook.sora');
        assert.equal(await page.evaluate(async () => (await import('/app.js')).workspace.dirty), false);
        let finishExport;
        exportReply = { promise: new Promise(resolve => { finishExport = resolve; }) };
        const exportsBefore = calls.filter(c => c.cmd === 'export_file').length;
        await menu('export');
        await page.waitForFunction(() => document.querySelector('#status-msg').textContent.includes('保存先'));
        // export_fileまで進んだことをIPC呼び出し側でも待つ。
        await assert.doesNotReject(async () => {
            for (let i = 0; i < 100; i++) {
                if (calls.filter(c => c.cmd === 'export_file').length > exportsBefore) return;
                await new Promise(resolve => setTimeout(resolve, 10));
            }
            throw Error('export_fileが呼ばれていません');
        });
        const exitsBefore = calls.filter(c => c.cmd === 'exit_confirmed').length;
        await page.evaluate(() => window.__requestClose());
        await page.waitForFunction(() => document.querySelector('#status-msg').textContent.includes('お待ちください'));
        assert.equal(calls.filter(c => c.cmd === 'exit_confirmed').length, exitsBefore);
        const cancelsBefore = calls.filter(c => c.cmd === 'cancel_quit').length;
        await page.evaluate(() => window.dispatchEvent(new Event('soraepub-quit-requested')));
        await page.waitForFunction(() => !document.body.inert);
        for (let i = 0; i < 100 && calls.filter(c => c.cmd === 'cancel_quit').length === cancelsBefore; i++) await new Promise(resolve => setTimeout(resolve, 10));
        assert.equal(calls.filter(c => c.cmd === 'cancel_quit').length, cancelsBefore + 1);
        assert.equal(calls.filter(c => c.cmd === 'exit_confirmed').length, exitsBefore);
        for (const action of ['new', 'export']) {
            await menu(action);
            await page.waitForFunction(() => document.querySelector('#status-msg').textContent.includes('お待ちください'));
        }
        assert.equal(calls.filter(c => c.cmd === 'export_file').length, exportsBefore + 1);
        assert.equal(await page.locator('#doc-name').innerText(), 'mybook.sora');
        finishExport(true);
        await page.waitForFunction(() => document.querySelector('#status-msg').textContent === 'EPUBを保存しました');
        exportReply = null;
        assert.ok(calls.some(c => c.cmd === 'export_file'));
        assert.ok(!calls.some(c => c.cmd === 'export' || c.cmd === 'save_file' && c.args.kind === 'epub'));
        assert.ok(calls.some(c => c.cmd === 'open_file' && c.args.kind === 'text'));
        await menu('open');
        await page.waitForSelector('#text-import-dialog'); // 試験用応答は.txtだがメニューの指定はproject
        assert.equal(calls.filter(c => c.cmd === 'open_file').at(-1).args.kind, 'project');
        const beforeEscape = await input();
        await page.keyboard.press('Escape');
        assert.deepEqual(await input(), beforeEscape);
        await page.evaluate(() => window.__requestClose());
        for (let i = 0; i < 100 && calls.filter(c => c.cmd === 'exit_confirmed').length === exitsBefore; i++) await new Promise(resolve => setTimeout(resolve, 10));
        assert.equal(calls.filter(c => c.cmd === 'exit_confirmed').length, exitsBefore + 1);
        assert.deepEqual(errors, []);
        console.log('新規の表示・先頭頁、本文読込の新規/入れ替え/取消/未保存保護、EPUB保存命令: OK（OS接続は模擬）');
    } finally {
        clearTimeout(deadline);
        if (browser) await browser.close();
        if (server) await new Promise(resolve => server.close(resolve));
        gui.kill();
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
