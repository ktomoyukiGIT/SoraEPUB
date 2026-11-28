// 既存の試験を同じ専用Chrome環境で動かす。GPU経由の画面取得の環境差を避ける。
const {chromium}=require(process.env.PLAYWRIGHT_MODULE||'/tmp/soraepub-browser-tests/node_modules/playwright-core');
const launch=chromium.launch.bind(chromium);
chromium.launch=options=>launch({...options,args:[...new Set([...(options?.args||[]),'--disable-gpu'])]});
