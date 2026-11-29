"""固定済み依存から、現在のOS用のローカルアプリをビルドする。"""
import argparse
import os
from pathlib import Path
import platform
import subprocess
from desktop_paths import cargo_cache, desktop_binary


def main():
    root = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--release', action='store_true', help='releaseでビルド（省略時debug）')
    parser.add_argument('--bundle', action='store_true', help='現在のOS向けパッケージも作成する')
    args = parser.parse_args()
    cli = root / 'desktop/node_modules/@tauri-apps/cli/tauri.js'
    if not cli.is_file():
        raise SystemExit('Tauri CLIがありません。desktop/README.mdの初回準備を確認してください。')
    env = dict(os.environ, CARGO_TARGET_DIR=str(root / 'target/desktop'), CARGO_HOME=cargo_cache())
    # Windowsでも.cmdやシェルを介さずNodeでCLIを起動する。
    command = ['node', str(cli), 'build', '--no-sign']
    if args.bundle:
        command += ['--bundles', 'all']
    elif platform.system() == 'Darwin':
        command += ['--bundles', 'app']
    else:
        command.append('--no-bundle')
    if not args.release:
        command.append('--debug')
    command += ['--', '--offline', '--locked']
    subprocess.run(command, cwd=root / 'desktop', env=env, check=True)
    print(desktop_binary(root, args.release))


if __name__ == '__main__':
    main()
