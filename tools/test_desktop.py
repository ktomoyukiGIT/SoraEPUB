"""生成した試作.appのWebView/Rust接続を専用の空プロセスで検証する。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--timeout',type=int,help='専用試験プロセスの上限秒数（省略時60秒、実原稿では180秒）')
args=parser.parse_args()
if args.timeout is not None and not 1<=args.timeout<=600:parser.error('上限秒数は1〜600で指定してください')
root=Path(__file__).resolve().parents[1]
binary=root/'target/desktop/debug/bundle/macos/SoraEPUB.app/Contents/MacOS/soraepub-desktop'
if not binary.is_file():raise SystemExit('試作アプリがありません。tools/build_desktop.pyを先に実行してください。')
env=dict(os.environ,SORAEPUB_SMOKE_EPUB=str(root/'target/desktop-smoke.epub'),SORAEPUB_SMOKE_PROJECT=str(root/'target/desktop-smoke-project.sora'))
try:
 with (root/'target/desktop-smoke.log').open('w') as log:
  result=subprocess.run([str(binary),'--smoke-test'],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,timeout=args.timeout if args.timeout is not None else (180 if env.get('SORAEPUB_TEST_PROJECT') else 60))
except subprocess.TimeoutExpired:
 raise SystemExit('専用アプリ試験が時間内に完了しませんでした。target/desktop-smoke.logを確認してください。')
output=(root/'target/desktop-smoke.log').read_text()
reports=[line.removeprefix('SORAEPUB_SMOKE_REPORT ') for line in output.splitlines() if line.startswith('SORAEPUB_SMOKE_REPORT ')]
if result.returncode or not reports:raise SystemExit('専用アプリ試験失敗。target/desktop-smoke.logを確認してください。')
report=json.loads(reports[-1]);assert report['ok'],report
project=json.loads((root/'target/desktop-smoke-project.sora').read_text())
assert project['format']=='soraepub-project' and project['version'] in [1,2,3,4] and project['source'].startswith('青空《あおぞら》')
report['binary_sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
(root/'target/desktop-smoke-result.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
print(f"専用アプリ試験成功: {report['version']}・CodeMirror/注記Undo・指定先保存・ページ分割/EPUB")
