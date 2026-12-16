// OS共通のフロントエンド準備。Pythonコマンド名やシェルへ依存しない。
import {readFileSync,rmSync,mkdirSync,copyFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {execFileSync} from 'node:child_process';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
const read=name=>readFileSync(path.join(root,name),'utf8');
const version=JSON.parse(read('desktop/package.json')).version;
for(const file of ['crates/soraepub-core/Cargo.toml','desktop/src-tauri/Cargo.toml']){
  if(read(file).match(/^version\s*=\s*"([^"]+)"/m)?.[1]!==version)throw Error(`版番号が一致しません: ${file}`);
}
if(JSON.parse(read('desktop/src-tauri/tauri.conf.json')).version!==version)throw Error('Tauriの版番号が一致しません');
const out=path.join(root,'target/desktop-ui');
rmSync(out,{recursive:true,force:true});mkdirSync(out,{recursive:true});
execFileSync(process.execPath,['build-ui.mjs'],{cwd:path.join(root,'desktop'),stdio:'inherit'});
for(const [source,dest] of [['smoke.mjs','desktop-smoke.mjs'],['export-native-test.mjs','export-native-test.mjs'],['recovery-native-test.mjs','recovery-native-test.mjs'],['appearance-native-test.mjs','appearance-native-test.mjs'],['window-heading-native-test.mjs','window-heading-native-test.mjs']])copyFileSync(path.join(root,'desktop/app',source),path.join(out,dest));
console.log(`専用UIを準備: ${version}`);
