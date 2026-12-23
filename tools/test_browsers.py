"""専用GUI上でAPI/ブラウザ試験を実行する。通常の4317番は使用しない。

先にGUIを --port 4318 で起動し、tools/prepare_desktop.pyを実行する。
--onlyに指定した場合は、その実行の結果だけを判定する。
--helpで実行方法を表示する。結果はtarget/browser-suiteの実行別フォルダへ保存する。
"""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.request
from urllib.parse import urlsplit
import uuid

ROOT = Path(__file__).resolve().parents[1]


def configuration(parser):
    base = os.environ.get('SORAEPUB_TEST_BASE', '')
    api_port = os.environ.get('SORAEPUB_TEST_API_PORT', '')
    if not base:
        base = 'http://127.0.0.1:' + (api_port or '4318')
    base = base.rstrip('/')
    try:
        url = urlsplit(base)
        port = url.port
        if (url.scheme != 'http' or url.hostname != '127.0.0.1'
                or url.username or url.password or url.path or url.query or url.fragment
                or port is None or port == 0):
            raise ValueError()
        if api_port and int(api_port) != port:
            parser.error('画面とAPIの接続先は同じ専用ポートを指定してください。')
    except ValueError:
        parser.error('接続先は http://127.0.0.1:ポート番号 で指定してください。')
    if port == 4317:
        parser.error('通常GUIの4317番は試験対象にできません。専用ポートを使用してください。')
    env = dict(os.environ)
    env.setdefault('PLAYWRIGHT_MODULE', '/tmp/soraepub-browser-tests/node_modules/playwright-core')
    env['SORAEPUB_TEST_BASE'] = base
    env['SORAEPUB_TEST_API_URL'] = base
    env['SORAEPUB_TEST_API_PORT'] = str(port)
    preload = '--require=' + json.dumps(str(ROOT / 'tests/browser_environment.cjs'))
    env['NODE_OPTIONS'] = (env.get('NODE_OPTIONS', '') + ' ' + preload).strip()
    return base, str(port), env


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', nargs='+', metavar='TEST', help='指定した試験だけを実行')
    parser.add_argument('--output-root', type=Path, default=ROOT / 'target/browser-suite')
    args = parser.parse_args()
    api_tests = {p.name: p for p in (ROOT / 'tests').glob('*_api.py')}
    api_tests['gui_smoke.py'] = ROOT / 'tests/gui_smoke.py'
    browser_tests = {p.name: p for p in (ROOT / 'tests').glob('*.browser.cjs')}
    known = api_tests.keys() | browser_tests.keys()
    if args.only and set(args.only) - known:
        parser.error('不明な試験: ' + ', '.join(sorted(set(args.only) - known)))
    selected = set(args.only) if args.only else known
    base, port, env = configuration(parser)
    output_root = args.output_root.resolve()
    run_id = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ-') + uuid.uuid4().hex[:8]
    out = output_root / run_id
    out.mkdir(parents=True, exist_ok=False)
    legacy = output_root / 'latest.json'
    if legacy.exists() and not (output_root / 'latest-run.json').exists():
        (out / 'previous-latest.json').write_bytes(legacy.read_bytes())
    reports = []
    summary = {
        'run_id': run_id,
        'scope': 'selected' if args.only else 'all',
        'selected_tests': sorted(selected),
        'base': base,
        'api_port': int(port),
        'complete': False,
        'ok': False,
        'results': reports,
    }

    def write_json(path, value):
        temporary = path.with_name(path.name + '.' + uuid.uuid4().hex + '.tmp')
        try:
            temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')
            temporary.replace(path)
        finally:
            temporary.unlink(missing_ok=True)

    def save():
        write_json(out / 'summary.json', summary)
        # 互換用の一覧も、今回の実行分だけにする。古い結果は実行別フォルダに保持。
        write_json(output_root / 'latest.json', reports)
        write_json(output_root / 'latest-run.json', {
            'run_id': run_id, 'summary': str(out / 'summary.json'),
            'scope': summary['scope'], 'complete': summary['complete'], 'ok': summary['ok'],
        })

    def record(test, code, output, start):
        (out / (test + '.log')).write_text(output)
        report = {'test': test, 'ok': code == 0, 'code': code, 'seconds': round(time.monotonic() - start, 2)}
        reports.append(report)
        save()
        print(json.dumps(report), flush=True)

    def run(test, command):
        start = time.monotonic()
        try:
            result = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True, timeout=120)
            record(test, result.returncode, result.stdout + result.stderr, start)
        except subprocess.TimeoutExpired as error:
            record(test, 124, '制限時間を超えました。\n' + str(error), start)
        except OSError as error:
            record(test, 127, str(error), start)

    save()
    print('結果: ' + str(out / 'summary.json'), flush=True)
    try:
        # 接続確認だけを行い、既存サーバーや利用者の画面を起動/終了しない。
        urllib.request.urlopen(base + '/book.css', timeout=5).read()
        if selected & browser_tests.keys():
            subprocess.run(['node', '-e', 'require(process.argv[1])', env['PLAYWRIGHT_MODULE']],
                           cwd=ROOT, env=env, capture_output=True, text=True, check=True, timeout=20)
    except (OSError, subprocess.SubprocessError) as error:
        detail = str(error)
        if isinstance(error, subprocess.CalledProcessError):
            detail += '\n' + (error.stdout or '') + (error.stderr or '')
        summary['setup_error'] = str(error)
        (out / 'setup.log').write_text(detail)
        save()
        print('試験の準備を確認してください: ' + str(error), file=sys.stderr)
        return 1

    for name in sorted(selected & api_tests.keys()):
        value = port if name in ['metadata_notes_api.py', 'colophon_api.py'] else base
        run(name, [sys.executable, str(api_tests[name]), value])
    for name in sorted(selected & browser_tests.keys()):
        command = ['node', str(browser_tests[name])]
        if name == 'reader_layout.browser.cjs':
            start = time.monotonic()
            try:
                payload = {'title': '境界確認', 'identifier': 'urn:test:browser-suite',
                           'writing_mode': 'vertical_rl', 'source': '前\n［＃章扉（a.gif）：章］\n\n［＃改ページ］\n後'}
                request = urllib.request.Request(base + '/api/preview', data=json.dumps(payload).encode(),
                                                 headers={'Content-Type': 'application/json'})
                data = urllib.request.urlopen(request, timeout=20).read()
                layout = out / 'reader-layout.preview.json'
                layout.write_bytes(data)
                command.append(str(layout))
            except OSError as error:
                record(name, 1, '配置試験の入力生成に失敗: ' + str(error), start)
                continue
        run(name, command)
    summary['complete'] = len(reports) == len(selected)
    summary['ok'] = summary['complete'] and bool(reports) and all(r['ok'] for r in reports)
    save()
    return 0 if summary['ok'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
