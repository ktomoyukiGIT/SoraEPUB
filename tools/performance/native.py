"""専用バンドルのネイティブ連続試験。試験モードの既存コマンドだけを使う。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import threading
import time


def atomic(path, data):
    temporary = path.with_name(path.name + '.pending')
    temporary.write_bytes(data)
    temporary.replace(path)


def processes():
    text = subprocess.check_output(['ps', '-axo', 'pid=,ppid=,rss=,comm='], text=True)
    rows = {}
    for line in text.splitlines():
        fields = line.strip().split(None, 3)
        if len(fields) == 4:
            pid, parent, rss, command = fields
            rows[int(pid)] = dict(pid=int(pid), ppid=int(parent), rss_bytes=int(rss)*1024, command=command)
    return rows


def family(rows, root):
    selected = {root}
    while True:
        more = {pid for pid, row in rows.items() if row['ppid'] in selected}
        if more <= selected:
            return [rows[pid] for pid in sorted(selected) if pid in rows]
        selected |= more


def run(args):
    out = args.output.resolve(); out.mkdir(parents=True, exist_ok=False)
    original = {name: json.loads((args.fixtures / f'{name}.sora').read_text()) for name in ['large', 'images']}
    fixture_bytes = {name: (args.fixtures / f'{name}.sora').read_bytes() for name in original}
    cfg = dict(protocol='soraepub-native-performance-v1', seconds=args.seconds, interval=args.interval, ready_token=None, backup_ack=-1,
               condition=args.condition, diagnostics=args.diagnostics, heartbeat_seconds=args.heartbeat, gate=args.gate, start=not args.gate)
    settings = out / 'config.json'; current = out / 'current-input.sora'; saved = out / 'saved.sora'
    atomic(settings, json.dumps(cfg).encode()); atomic(current, fixture_bytes['large'])
    baseline = processes(); baseline_webkit = {pid for pid, row in baseline.items() if 'WebKit' in row['command']}
    (out / 'baseline-webkit.json').write_text(json.dumps([baseline[p] for p in sorted(baseline_webkit)], indent=2))
    env = dict(os.environ, SORAEPUB_TEST_PROJECT=str(current), SORAEPUB_SMOKE_PROJECT=str(saved),
               SORAEPUB_SMOKE_EPUB=str(out/'final-images.epub'), SORAEPUB_TEST_RECOVERY_EXPECT=str(settings),
               SORAEPUB_TEST_RECOVERY_DIR=str(out/'recovery'))
    if args.diagnostics: env['SORAEPUB_PERFORMANCE_PULSE']='1'
    start = time.monotonic(); proc = subprocess.Popen([str(args.binary.resolve()), '--smoke-test'], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (out/'launch.json').write_text(json.dumps(dict(pid=proc.pid,binary=str(args.binary.resolve()),mode='--smoke-test',start_monotonic=start),indent=2)+'\n')
    messages = queue.Queue()
    def read():
        with (out/'app.log').open('w') as log:
            for line in proc.stdout:
                log.write(line); log.flush(); messages.put((time.monotonic()-start, line))
    reader = threading.Thread(target=read, daemon=True); reader.start()
    caffeinate = subprocess.Popen(['/usr/bin/caffeinate', '-i', '-w', str(proc.pid)])
    rows, memory, backups, reports = [], [], [], []
    expected = None; active = None; last_stage = start; last_sample = 0; seen_candidates = {}; error = None; pulses=0; stall_sampled=False; measurement_started=False
    def content_check(data):
        assert data['source'] == expected, '保存/作業コピー本文不一致'
        for key in ['title', 'creator', 'identifier', 'writing_mode']:
            assert data[key] == original[active][key], '書誌不一致: '+key
        metadata = data.get('metadata', {})
        for key, value in original[active]['metadata'].items():
            assert metadata[key] == value, '指定書誌不一致: '+key
        assert all(not value for key, value in metadata.items() if key not in original[active]['metadata']), '未指定書誌の自動挿入'
    def asset_check(data, folder):
        wanted = original[active]['assets']
        stored = {a['path']: a for a in data.get('assets', [])}
        image_folder = data.get('image_folder')
        if image_folder:
            image_folder = (folder / image_folder).resolve()
            assert image_folder.is_relative_to(out), '試験外の画像フォルダ'
        for asset in wanted:
            a = stored.get(asset['path'])
            if a and 'file' in a:
                f = (folder / a['file']).resolve(); assert f.is_relative_to(out)
                actual = f.read_bytes()
            elif a and 'data' in a:
                actual = bytes(a['data'])
            else:
                assert image_folder, '画像保存先なし'
                actual = (image_folder / asset['path']).read_bytes()
            assert actual == bytes(asset['data']), '画像バイト不一致'
        return len(wanted)
    try:
        with (out/'memory.jsonl').open('w') as memlog, (out/'events.jsonl').open('w') as eventlog:
            while proc.poll() is None or reader.is_alive() or not messages.empty():
                now = time.monotonic()
                if now-last_sample >= 2:
                    inventory = processes(); own = family(inventory, proc.pid); own_pids = {r['pid'] for r in own}
                    candidates = [r for pid, r in inventory.items() if pid not in baseline_webkit and pid not in own_pids and 'WebKit' in r['command']]
                    for r in candidates: seen_candidates.setdefault(str(r['pid']), r)
                    sample = dict(seconds=now-start, app_rss_bytes=inventory.get(proc.pid, {}).get('rss_bytes'),
                                  descendant_rss_bytes=sum(r['rss_bytes'] for r in own), processes=own,
                                  new_webkit_candidate_rss_bytes=sum(r['rss_bytes'] for r in candidates),
                                  unassigned_new_webkit=candidates)
                    memlog.write(json.dumps(sample)+'\n'); memlog.flush(); memory.append(sample); last_sample=now
                    assert sample['descendant_rss_bytes'] < 6*1024**3, '専用プロセス群RSS安全上限6GiB'
                    assert sample['descendant_rss_bytes']+sample['new_webkit_candidate_rss_bytes'] < 6*1024**3, '新規WebKit候補を含むRSS安全上限6GiB'
                assert now-start < args.seconds+600, '試験全体の時間切れ'
                if args.diagnostics and measurement_started and now-last_stage>60 and not stall_sampled:
                    stall_sampled=True
                    subprocess.run(['/usr/bin/sample',str(proc.pid),'1','1','-file',str(out/'stall-sample.txt')],capture_output=True,timeout=15)
                if args.gate and not measurement_started:
                    assert now-last_stage < args.setup_timeout, '測定開始待ちの時間切れ（前景・背景の設定未完了）'
                else:
                    assert now-last_stage < 180, '進捗が180秒停止'
                try: elapsed, line = messages.get(timeout=0.1)
                except queue.Empty: continue
                if line.startswith('SORAEPUB_TEST_STAGE NATIVE_PERF '):
                    event=json.loads(line.split('NATIVE_PERF ',1)[1]); event['host_seconds']=elapsed
                    if event['kind'] not in ['heartbeat','window-state']:last_stage=time.monotonic();stall_sampled=False
                    eventlog.write(json.dumps(event,ensure_ascii=False)+'\n');eventlog.flush()
                    if event['kind']=='request':
                        measurement_started=True
                        active=event['name']; expected=original[active]['source']; atomic(current,fixture_bytes[active]);cfg['ready_token']=event['token'];atomic(settings,json.dumps(cfg).encode())
                    elif event['kind']=='backup':
                        expected += f"\nネイティブ連続操作の確認{event['cycle']}。"
                        matches=[]
                        for f in (out/'recovery').glob('*/*/g-*.json'):
                            data=json.loads(f.read_text())
                            if data['input']['source']==expected:matches.append((f,data))
                        assert matches,'実作業コピーなし'
                        f,data=max(matches,key=lambda pair:pair[1]['updated_at']);content_check(data['input'])
                        assets=asset_check(dict(data['input'],assets=data['assets'],image_folder=data.get('image_folder')),f.parent)
                        backups.append(dict(cycle=event['cycle'],name=active,file=str(f.relative_to(out)),images_equal=assets))
                        cfg['backup_ack']=event['cycle'];atomic(settings,json.dumps(cfg).encode())
                    elif event['kind']=='checkpoint':
                        data=json.loads(saved.read_text());content_check(data);images=asset_check(data,out)
                        event.update(source_sha256=hashlib.sha256(expected.encode()).hexdigest(),saved_image_bytes_equal=images)
                        shutil.copyfile(saved,out/f'last-{active}.sora');rows.append(event)
                        print(f"工程{event['cycle']} {active} {event['elapsed_seconds']:.0f}秒 保存{event['save_ms']:.0f}ms RSS {memory[-1]['descendant_rss_bytes']/1048576:.0f}MiB",flush=True)
                    (out/'progress.json').write_text(json.dumps(dict(seconds=elapsed,pid=proc.pid,cycles=len(rows),last=rows[-1] if rows else None,memory=memory[-1],backups_checked=len(backups)),ensure_ascii=False,indent=2))
                elif line.startswith('SORAEPUB_SMOKE_REPORT '):
                    reports.append(json.loads(line.split(' ',1)[1]))
                elif line.startswith('SORAEPUB_NATIVE_PULSE '):
                    pulses+=1
                    eventlog.write(json.dumps(dict(kind='native-pulse',host_seconds=elapsed,**json.loads(line.split(' ',1)[1])))+'\n');eventlog.flush()
            code=proc.wait();reader.join(timeout=2)
            assert code==0 and reports and reports[-1]['ok'],reports[-1].get('error', '実アプリ試験失敗') if reports else '最終報告なし'
            # 終了直前の画像入り保存も確認（末尾で切替した場合は未編集の原稿）。
            data=json.loads(saved.read_text())
            if active!='images':raise AssertionError('最終原稿が画像入りではない')
            content_check(data);asset_check(data,out);shutil.copyfile(saved,out/'last-images.sora')
            assert reports[-1]['seconds']>=args.seconds,'指定時間未満'
    except Exception as exc:
        error=str(exc)
    finally:
        if proc.poll() is None:proc.kill()
        proc.wait();caffeinate.terminate();caffeinate.wait();reader.join(timeout=2)
        result=dict(ok=error is None,error=error,host_seconds=time.monotonic()-start,requested_seconds=args.seconds,
                    interval=args.interval,exit_code=proc.returncode,binary=str(args.binary.resolve()),
                    binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(),rows=rows,backups=backups,
                    native_report=reports[-1] if reports else None,unassigned_new_webkit=list(seen_candidates.values()),
                    memory_samples=len(memory),memory_file='memory.jsonl',condition=args.condition,diagnostics=args.diagnostics,heartbeat_seconds=args.heartbeat,native_pulses=pulses,
                    measurement_started=measurement_started,status='pass' if error is None else 'failed' if measurement_started else 'blocked')
        (out/('result.json' if error is None else 'failure.json')).write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
    if error:raise SystemExit(error)
    print('実ネイティブ連続試験完了 '+str(out/'result.json'),flush=True)


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('fixtures',type=Path);p.add_argument('output',type=Path)
    p.add_argument('--binary',required=True,type=Path);p.add_argument('--seconds',type=int,default=7200);p.add_argument('--interval',type=int,default=30)
    p.add_argument('--condition',choices=['uncontrolled','foreground','background-visible','background-covered','background-hidden'],default='uncontrolled')
    p.add_argument('--diagnostics',action='store_true');p.add_argument('--heartbeat',type=int,choices=[0,5],default=0);p.add_argument('--gate',action='store_true')
    p.add_argument('--setup-timeout',type=int,default=180)
    args=p.parse_args()
    if not (30<=args.seconds<=14400 and 1<=args.interval<=60 and 10<=args.setup_timeout<=180 and args.binary.is_file()):p.error('専用バイナリ、30〜14400秒、間隔1〜60秒、開始待ち10〜180秒を指定してください')
    run(args)
