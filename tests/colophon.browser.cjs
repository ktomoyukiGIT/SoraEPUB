// 一時Rust APIにつなぎ、原稿に触れず生成する奥付の画面・移動を検証する。
const http = require('node:http'),
    fs = require('node:fs'),
    path = require('node:path'),
    assert = require('node:assert/strict');
const { chromium } = require(
    process.env.PLAYWRIGHT_MODULE || '/tmp/soraepub-browser-tests/node_modules/playwright-core',
);
const root = process.cwd(),
    api = 'http://127.0.0.1:' + (process.env.SORAEPUB_TEST_API_PORT || 4318);
const server = http.createServer((req, res) => {
    const file = path.resolve(
        root,
        'target/desktop-ui',
        '.' + (req.url === '/' ? '/index.html' : req.url),
    );
    if (!file.startsWith(root + '/target/desktop-ui/')) return res.writeHead(403).end();
    try {
        res.setHeader(
            'Content-Type',
            file.endsWith('.js')
                ? 'text/javascript'
                : file.endsWith('.css')
                  ? 'text/css'
                  : 'text/html',
        );
        res.end(fs.readFileSync(file));
    } catch {
        res.writeHead(404).end();
    }
});
(async () => {
    await new Promise((r) => server.listen(4324, '127.0.0.1', r));
    const browser = await chromium.launch({
        executablePath: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
        headless: true,
    });
    try {
        const p = await browser.newPage({ viewport: { width: 1440, height: 1000 } }),
            errors = [];
        p.on('pageerror', (e) => errors.push(e.message));
        await p.exposeFunction('nativeInvoke', async (cmd, args) => {
            if (cmd === 'book_css') return (await fetch(api + '/book.css')).text();
            if (cmd === 'image_warnings') return [];
            if (cmd === 'list_project_images') return { files: [], skipped: 0 };
            if (cmd === 'current_image_folder') return null;
            if (cmd === 'preview' || cmd === 'colophon_preview') {
                const r = await fetch(
                    api + (cmd === 'preview' ? '/api/preview' : '/api/colophon'),
                    {
                        method: 'POST',
                        headers: { 'Content-Type': 'application/json' },
                        body: JSON.stringify(args.input),
                    },
                );
                if (!r.ok) throw Error(await r.text());
                return r.json();
            }
            return true;
        });
        await p.addInitScript(
            () =>
                (window.__TAURI__ = {
                    core: { invoke: (c, a) => window.nativeInvoke(c, a) },
                    window: { getCurrentWindow: () => ({ onCloseRequested: async () => {} }) },
                }),
        );
        await p.goto('http://127.0.0.1:4324/');
        await p.waitForSelector('.cm-content');
        const source =
            '本文［＃注参照：n1］。\n原稿にもともとある奥付。\n［＃ここから文末注：n1］\n文末の注。\n［＃ここで文末注終わり］';
        await p.evaluate(async (s) => {
            const { workspace: w } = await import('/app.js');
            w.load(s);
            await w.check();
        }, source);
        await p.locator('#book-edit').click();
        await p.getByRole('tab', { name: '奥付', exact: true }).click();
        assert.equal(await p.locator('[name=colophon-enabled]').isChecked(), false);
        assert.equal(await p.locator('#colophon-preview').isVisible(), false);
        await p.locator('[name=colophon-enabled]').check();
        await p.locator('[name=colophon-heading]').fill('刊記');
        await p.locator('[name=colophon-edition]').fill('初版');
        await p.locator('[name=colophon-additional]').fill('読んでくださった皆さまへ。\n追記 <&>');
        await p.getByRole('tab', { name: '基本', exact: true }).click();
        await p.locator('[name=title]').fill('海辺の手紙');
        await p.locator('[name=publisher]').fill('空色出版');
        await p.locator('[name=date]').fill('2026-11-19');
        await p.getByRole('tab', { name: '作者', exact: true }).click();
        await p.getByLabel('作者の名前', { exact: true }).fill('佐藤 はるか');
        await p.locator('#add-person').click();
        await p.getByLabel('作者の名前', { exact: true }).nth(1).fill('山田 みどり');
        await p.getByLabel('役割', { exact: true }).nth(1).selectOption('trl');
        await p.getByRole('tab', { name: '奥付', exact: true }).click();
        const confirmation = p.frameLocator('#colophon-preview');
        await confirmation.locator('.generated-colophon').waitFor();
        await p.waitForTimeout(250);
        assert.match(await confirmation.locator('body').innerText(), /訳　山田 みどり/);
        assert.match(await confirmation.locator('body').innerText(), /追記 <&>/);
        assert.doesNotMatch(await confirmation.locator('body').innerText(), /urn:uuid/);
        await p.screenshot({ path: root + '/target/metadata-colophon-dev29.png' });
        await p.getByRole('button', { name: '決定', exact: true }).click();
        await p.waitForFunction(async () => {
            const { workspace: w } = await import('/app.js');
            return w.input().metadata.colophon?.enabled;
        });
        await p.evaluate(async () => {
            const { workspace: w } = await import('/app.js');
            await w.check();
        });
        assert.equal(
            await p.evaluate(async () => {
                const { workspace: w } = await import('/app.js');
                return w.input().source;
            }),
            source,
        );
        assert.equal(await p.locator('#outline option[value=colophon]').innerText(), '刊記');
        const head = await p.evaluate(async () => {
            const { workspace: w } = await import('/app.js');
            return w.editor.state.selection.main.head;
        });
        await p.evaluate(async () => {
            const { workspace: w } = await import('/app.js');
            w.showPage(0);
            w.showPage(w.pages.length - 1);
            w.showPage(0);
        });
        await p.locator('#outline').selectOption('colophon');
        const preview = p.frameLocator('#preview');
        await preview.locator('.generated-colophon').waitFor();
        assert.match(await preview.locator('body').getAttribute('class'), /horizontal-tb/);
        assert.equal(await preview.locator('[data-source-line]').count(), 0);
        assert.equal(
            await p.evaluate(async () => {
                const { workspace: w } = await import('/app.js');
                return w.editor.state.selection.main.head;
            }),
            head,
        );
        await preview.locator('.colophon-heading').click();
        await p.waitForSelector('#metadata-dialog');
        assert.equal(
            await p.getByRole('tab', { name: '奥付', exact: true }).getAttribute('aria-selected'),
            'true',
        );
        await p.locator('[name=colophon-direction]').selectOption('same_as_body');
        await p.locator('[name=colophon-toc]').uncheck();
        await p.getByRole('button', { name: '決定', exact: true }).click();
        await p.waitForFunction(async () => {
            const { workspace: w } = await import('/app.js');
            return (
                w.input().metadata.colophon.direction === 'same_as_body' &&
                !w.input().metadata.colophon.toc
            );
        });
        await p.evaluate(async () => {
            const { workspace: w } = await import('/app.js');
            await w.check();
            w.showPage(w.pages.length - 1);
        });
        await preview.locator('.generated-colophon').waitFor();
        assert.match(await preview.locator('body').getAttribute('class'), /vertical-rl/);
        assert.equal(await p.locator('#outline option[value=colophon]').count(), 0);
        await p.locator('#book-edit').click();
        await p.getByRole('tab', { name: '奥付', exact: true }).click();
        await p.locator('[name=colophon-enabled]').uncheck();
        await p.getByRole('button', { name: '戻る', exact: true }).click();
        assert.equal(
            await p.evaluate(async () => {
                const { workspace: w } = await import('/app.js');
                return w.input().metadata.colophon.enabled;
            }),
            true,
        );
        await p.locator('#book-edit').click();
        await p.getByRole('tab', { name: '奥付', exact: true }).click();
        await p.locator('[name=colophon-enabled]').uncheck();
        await p.getByRole('button', { name: '決定', exact: true }).click();
        await p.waitForFunction(async () => {
            const { workspace: w } = await import('/app.js');
            return !w.input().metadata.colophon.enabled;
        });
        await p.evaluate(async () => {
            const { workspace: w } = await import('/app.js');
            await w.check();
        });
        assert.equal(
            await p.evaluate(async () => {
                const { workspace: w } = await import('/app.js');
                return w.pages.some((p) => p.doc.querySelector('.generated-colophon'));
            }),
            false,
        );
        assert.equal(
            await p.evaluate(async () => {
                const { workspace: w } = await import('/app.js');
                return w.input().source;
            }),
            source,
        );
        assert.deepEqual(errors, []);
        console.log(
            '初期オフ・項目/書誌更新・確認表示・末尾専用ページ・目次・原稿不変・設定へ移動・方向/目次切替・取消/解除を確認',
        );
    } finally {
        await browser.close();
        server.close();
    }
})().catch((e) => {
    console.error(e);
    server.close();
    process.exitCode = 1;
});
