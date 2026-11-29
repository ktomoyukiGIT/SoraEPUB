"""利用者の窓設定とは別のディレクトリで、実アプリの終了・再起動を検査。"""
import json,os,subprocess,tempfile,sys
from pathlib import Path
root=Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory(prefix='window-restore-',dir=root/'target') as directory:
 results=[]
 for phase in ['set','get']:
  subprocess.run([sys.executable,str(root/'tools/test_desktop.py')],cwd=root,env=dict(os.environ,SORAEPUB_TEST_GEOMETRY=directory,SORAEPUB_TEST_GEOMETRY_PHASE=phase),check=True)
  results.append(json.loads((root/'target/desktop-smoke-result.json').read_text(encoding='utf-8'))['geometry'])
 for key in ['x','y','width','height']:assert abs(results[0][key]-results[1][key])<=2,(key,results)
 (root/'target/window-restore-result.json').write_text(json.dumps(results,indent=2)+'\n')
 print('実アプリの終了・再起動で窓位置とサイズが一致。利用者設定への変更なし。')
