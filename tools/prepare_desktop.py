"""OS共通の専用画面準備をNodeで実行する。既存の呼出しとの互換用。"""
from pathlib import Path
import subprocess
root = Path(__file__).resolve().parents[1]
subprocess.run(['node', str(root / 'tools/prepare_desktop.mjs')], cwd=root, check=True)
