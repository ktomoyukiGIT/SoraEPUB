"""固定済み依存を使い、ネット接続せず未署名のローカル試作.appを作る。"""
import argparse
import os
from pathlib import Path
import subprocess
import sys
root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--release',action='store_true',help='releaseでビルド（省略時は試作用debug）')
args=parser.parse_args()
cli=root/'desktop/node_modules/.bin/tauri'
if not cli.is_file():raise SystemExit('Tauri CLIがありません。desktop/README.mdの初回準備を確認してください。')
env=dict(os.environ,CARGO_TARGET_DIR=str(root/'target/desktop'))
env.setdefault('CARGO_HOME','/tmp/soraepub-cargo')
command=[str(cli),'build','--bundles','app','--no-sign']
if not args.release:command.append('--debug')
command+=['--','--offline','--locked']
subprocess.run(command,cwd=root/'desktop',env=env,check=True)
print(root/f'target/desktop/{"release" if args.release else "debug"}/bundle/macos/SoraEPUB.app')
