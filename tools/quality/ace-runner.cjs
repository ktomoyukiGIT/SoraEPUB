// 開発用の固定Aceを別プロセスで実行する。書籍は書き換えない。
const fs = require('node:fs');
const path = require('node:path');

async function main() {
  const [book, directory, browser, timeout] = process.argv.slice(2);
  if (!book || !directory || !browser || !Number.isFinite(Number(timeout)))
    throw new Error('book / output directory / browser / timeout(ms) が必要です');
  process.env.PUPPETEER_EXECUTABLE_PATH = path.resolve(browser);
  const output = path.resolve(directory);
  fs.mkdirSync(output, { recursive: true });
  // 固定版の設定ストアを検査フォルダへ隔離。通常のAce設定を読み書きしない。
  const configModule = require.resolve('@daisy/ace-config');
  const ConfigStore = require('@daisy/ace-config/lib/config-store');
  const paths = Object.fromEntries(['config', 'data', 'cache', 'log', 'temp'].map(key =>
    [key, path.join(output, 'settings', key)]));
  require.cache[configModule] = { id: configModule, filename: configModule, loaded: true,
    exports: { config: new ConfigStore({ cwd: paths.config }), paths,
      constants: require('@daisy/ace-config/lib/constants') } };
  const ace = require('@daisy/ace-core');
  const runner = require('@daisy/ace-axe-runner-puppeteer');
  const version = require('@daisy/ace-core/package.json').version;
  if (version !== '1.4.6') throw new Error(`Ace version mismatch: ${version}`);
  // 上流が作成するログも今回の出力へ限定する。
  process.chdir(output);
  const result = await ace(path.resolve(book), {
    cwd: output, outdir: output, tmpdir: path.join(output, 'temporary'),
    initLogger: true, silent: true, verbose: false,
    fileName: path.join(output, 'ace.log'), lang: 'en', timeout: Number(timeout),
  }, runner);
  if (!Array.isArray(result) || result.length !== 2 || !result[1]?.['earl:result'])
    throw new Error('Ace result contract mismatch');
  fs.writeFileSync(path.join(output, 'execution.json'), JSON.stringify({
    ace: version, node: process.version,
    runner: require('@daisy/ace-axe-runner-puppeteer/package.json').version,
    puppeteer: require('puppeteer/package.json').version,
    browser: path.resolve(browser),
  }, null, 2));
}

main().catch(error => { console.error(error); process.exitCode = 1; });
