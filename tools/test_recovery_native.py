"""専用Macアプリだけを強制終了して復旧を確認。標準ダイアログは実際に操作する。

--start → --crash-restart → 復旧する/保存先を選択 → --verify
通常のユーザー原稿・サーバー・アプリには触れない。
"""
import argparse,hashlib,json,os,signal,subprocess,time,sys
if os.name == 'nt':
 raise SystemExit('この強制終了の手動試験補助はmacOS/Linux専用です。通常の復旧処理の単体試験は全OSで実行できます。')
import fcntl
from pathlib import Path
from desktop_paths import desktop_binary
root=Path(__file__).resolve().parents[1];out=root/'target/recovery-native';out.mkdir(exist_ok=True)
parser=argparse.ArgumentParser(description=__doc__);group=parser.add_mutually_exclusive_group(required=True)
for flag in ['start','crash-restart','verify']:group.add_argument('--'+flag,action='store_true')
args=parser.parse_args();latest=out/'latest.json';binary=desktop_binary(root)
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def launch(meta,phase):
 folder=Path(meta['folder']);env=dict(os.environ,SORAEPUB_TEST_RECOVERY_DIR=str(folder/'recovery'),SORAEPUB_TEST_RECOVERY_PHASE=phase,SORAEPUB_TEST_RECOVERY_REPORT=str(folder/f'{phase}-report.json'),SORAEPUB_TEST_GEOMETRY=str(folder/'geometry'),SORAEPUB_TEST_PROJECT=meta['original'],SORAEPUB_SMOKE_PROJECT=str(folder/'SavedAs.sora'))
 if phase=='restore':env['SORAEPUB_TEST_RECOVERY_EXPECT']=str(folder/'edit-report.json')
 with (folder/f'{phase}.log').open('w') as log:p=subprocess.Popen([str(binary),'--recovery-test'],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT)
 meta['pid']=p.pid;meta['phase']=phase;latest.write_text(json.dumps(meta,ensure_ascii=False,indent=2)+'\n');print(json.dumps(meta,ensure_ascii=False,indent=2),flush=True)
 p.wait()
if args.start:
 if not binary.is_file():raise SystemExit('先に修正版アプリをビルドしてください')
 folder=out/f'run-{time.time_ns()}';folder.mkdir();original_dir=folder/'original';original_dir.mkdir();original=original_dir/'Original.sora'
 gif=b'GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b'
 project=dict(format='soraepub-project',version=1,title='復旧試験専用の本',creator='試験著者',title_reading='ふっきゅうしけん',creator_reading='しけんちょしゃ',publisher='試験出版社',date='2026-11-23',description='復旧で書誌も保持する',identifier='urn:test:native-recovery',writing_mode='vertical_rl',source='元の本文。\n［＃挿絵（cover.gif）入る］',assets=[dict(path=name,media_type='image/gif',data=list(gif),cover=name=='cover.gif') for name in ['cover.gif','unused.gif']])
 original.write_text(json.dumps(project,ensure_ascii=False,indent=2)+'\n');meta=dict(folder=str(folder),original=str(original),original_sha256=sha(original),binary_sha256=sha(binary));launch(meta,'edit')
elif args.crash_restart:
 meta=json.loads(latest.read_text());assert meta['phase']=='edit';folder=Path(meta['folder']);report=json.loads((folder/'edit-report.json').read_text());assert report['ok'] and report['phase']=='ready-to-kill';assert sha(Path(meta['original']))==meta['original_sha256'];assert sha(binary)==meta['binary_sha256']
 copies=list((folder/'recovery').glob('*/book-*/g-*.json'));assert copies;assert any(json.loads(p.read_text())['input']['source']==report['input']['source'] for p in copies)
 assert len(list((folder/'original').iterdir()))==1,'バックアップで原稿フォルダへ書き込んだ'
 cmd=subprocess.check_output(['ps','-p',str(meta['pid']),'-o','command='],text=True).strip();assert cmd==str(binary)+' --recovery-test',cmd
 meta['killed_pid']=meta['pid'];os.kill(meta['pid'],signal.SIGKILL);time.sleep(.5);meta['forced_exit']=True;launch(meta,'restore')
else:
 meta=json.loads(latest.read_text());folder=Path(meta['folder']);report=json.loads((folder/'restore-report.json').read_text());assert meta['forced_exit'] and report['ok'] and report['phase']=='complete',report;assert sha(Path(meta['original']))==meta['original_sha256'];assert sha(binary)==meta['binary_sha256']
 first=json.loads((folder/'Recovered.sora').read_text());second=json.loads((folder/'SavedAs.sora').read_text());assert first['version']==second['version']==5;assert first['format']==second['format']=='soraepub-project';assert first['metadata']['split_at_large_headings'] and second['metadata']['split_at_large_headings'];assert '通常保存の追加。' in first['source'] and '別名保存後の追加。' not in first['source'];assert second['source']==report['input']['source'] and '別名保存後の追加。' in second['source']
 fixture=json.loads(Path(meta['original']).read_text())
 for p in [first,second]:
  for field in ['title','creator','title_reading','creator_reading','publisher','date','description','identifier','writing_mode']:assert p[field]==fixture[field],field
  assert p['cover_path']=='cover.gif' and 'session' not in p and 'original_project' not in p
  image_root=folder/p['image_folder']
  for asset in fixture['assets']:assert (image_root/asset['path']).read_bytes()==bytes(asset['data'])
 for lock in (folder/'recovery').glob('*/session.lock'):
  with lock.open('rb') as f:fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
 assert not list((folder/'recovery').glob('*/book-*/g-*.json')),'通常終了後に未保存コピーが残っている'
 result=dict(ok=True,version='0.6.0-dev.35',forced_exit_pid=meta['killed_pid'],real_restart=True,original_unchanged=True,legacy_assets_preserved=True,normal_save=True,save_as=True,reopened=report['reopened'],project_version=5,binary_sha256=meta['binary_sha256'],folder=str(folder));(out/'result.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False,indent=2))
