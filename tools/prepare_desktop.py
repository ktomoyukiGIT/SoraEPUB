"""既存UIをTauri用の同梱フォルダへ複製する。原稿や画像原本は操作しない。"""
from pathlib import Path
import json
import shutil
import tomllib
root=Path(__file__).resolve().parents[1]
version=tomllib.loads((root/'crates/soraepub-core/Cargo.toml').read_text())['package']['version']
for path in [root/'desktop/src-tauri/Cargo.toml']:
    assert tomllib.loads(path.read_text())['package']['version']==version
assert json.loads((root/'desktop/src-tauri/tauri.conf.json').read_text())['version']==version
out=root/'target/desktop-ui'
if out.exists():shutil.rmtree(out)
out.mkdir(parents=True)
import subprocess
subprocess.run(['node','build-ui.mjs'],cwd=root/'desktop',check=True)
shutil.copyfile(root/'desktop/app/smoke.mjs',out/'desktop-smoke.mjs')
shutil.copyfile(root/'desktop/app/recovery-native-test.mjs',out/'recovery-native-test.mjs')
print(f'専用UIを準備: {version}')
