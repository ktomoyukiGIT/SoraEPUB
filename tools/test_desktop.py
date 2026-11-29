"""生成した試作.appのWebView/Rust接続を専用の空プロセスで検証する。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
from desktop_paths import desktop_binary
import subprocess
import sys
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', type=Path, help='確認用の実行ファイル（通常アプリと分離する場合）')
parser.add_argument('--output-dir', type=Path, help='試験記録の専用保存先')
parser.add_argument('--timeout',type=int,help='専用試験プロセスの上限秒数（省略時60秒、実原稿では180秒）')
args=parser.parse_args()
if args.timeout is not None and not 1<=args.timeout<=600:parser.error('上限秒数は1〜600で指定してください')
root=Path(__file__).resolve().parents[1]
binary=args.binary.resolve() if args.binary else desktop_binary(root)
out=args.output_dir.resolve() if args.output_dir else root/'target'
out.mkdir(parents=True,exist_ok=True)
if not binary.is_file():raise SystemExit('試作アプリがありません。tools/build_desktop.pyを先に実行してください。')
env=dict(os.environ,SORAEPUB_SMOKE_EPUB=str(out/'desktop-smoke.epub'),SORAEPUB_SMOKE_PROJECT=str(out/'desktop-smoke-project.sora'))
try:
 with (out/'desktop-smoke.log').open('w') as log:
  result=subprocess.run([str(binary),'--smoke-test'],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,timeout=args.timeout if args.timeout is not None else (180 if env.get('SORAEPUB_TEST_PROJECT') else 60))
except subprocess.TimeoutExpired:
 raise SystemExit('専用アプリ試験が時間内に完了しませんでした。target/desktop-smoke.logを確認してください。')
output=(out/'desktop-smoke.log').read_text(encoding='utf-8')
reports=[line.removeprefix('SORAEPUB_SMOKE_REPORT ') for line in output.splitlines() if line.startswith('SORAEPUB_SMOKE_REPORT ')]
if result.returncode or not reports:
 stages=[line for line in output.splitlines() if line.startswith('SORAEPUB_TEST_STAGE ')]
 if stages:print(stages[-1])
 if reports:print('試験の報告: '+reports[-1])
 raise SystemExit(f'専用アプリ試験失敗（終了コード{result.returncode}）。確認ログ: {out/"desktop-smoke.log"}')
report=json.loads(reports[-1]);assert report['ok'],report
project=json.loads((out/'desktop-smoke-project.sora').read_text(encoding='utf-8'))
assert project['format']=='soraepub-project' and project['version'] in [1,2,3,4,5] and project['source'].startswith('青空《あおぞら》')
report['binary_sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
(out/'desktop-smoke-result.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(f"専用アプリ試験成功: {report['version']}・CodeMirror/注記Undo・指定先保存・ページ分割/EPUB")
