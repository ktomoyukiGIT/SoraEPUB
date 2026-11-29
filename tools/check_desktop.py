"""スタンドアロン版の準備状態を読み取り専用・ネットワークなしで確認する。"""
import json
import hashlib
import tomllib
import os
from pathlib import Path
from desktop_paths import desktop_binary, cargo_cache
import platform
import shutil
import subprocess

def command(*args):
    if not shutil.which(args[0]):
        return {'available': False, 'detail': '未検出'}
    result = subprocess.run(args, capture_output=True, text=True, timeout=20)
    return {'available': result.returncode == 0, 'detail': (result.stdout.strip() or result.stderr.strip()).splitlines()[0] if (result.stdout.strip() or result.stderr.strip()) else ''}

root = Path(__file__).resolve().parents[1]
cargo_home = Path(cargo_cache())
version=tomllib.loads((root/'crates/soraepub-core/Cargo.toml').read_text(encoding='utf-8'))['package']['version']
binary=desktop_binary(root)
result_path=root/'target/desktop-smoke-result.json'
verified=False
if binary.is_file() and result_path.is_file():
    result=json.loads(result_path.read_text(encoding='utf-8'))
    verified=result.get('ok') is True and result.get('version')==version and result.get('binary_sha256')==hashlib.sha256(binary.read_bytes()).hexdigest()
report = {
    'platform': platform.system(), 'architecture': platform.machine(),
    'rust': command('rustc','--version'), 'cargo': command('cargo','--version'),
    'xcode_tools': command('xcode-select','-p') if platform.system() == 'Darwin' else {'available': False, 'detail': 'macOSで検査'},
    'xcode_build': command('xcodebuild','-version') if platform.system() == 'Darwin' else {'available': False, 'detail': 'macOSで検査'},
    'tauri2_cached': bool(list((cargo_home/'registry/src').glob('*/tauri-2.*'))),
    'shared_application_service': (root/'crates/soraepub-core/src/app.rs').is_file(),
    'frontend_transport_adapter': (root/'ui/transport.mjs').is_file(),
    'native_app_implemented': (root/'desktop/src-tauri/src/main.rs').is_file(),
    'native_bundle_exists': binary.is_file(),
    'native_smoke_verified': verified,
    'next': ['実ダイアログによる読込/保存/画像フォルダ/未保存終了の通し確認', '大容量/一冊の確認', 'Windows/Linux/他CPUでのネイティブ起動・IME・復旧の実操作確認'],
}
print(json.dumps(report, ensure_ascii=False, indent=2))
