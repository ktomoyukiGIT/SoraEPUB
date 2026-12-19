"""EPUB検査用共通処理。アプリや利用者の原稿を変更しない。"""
from datetime import datetime, timezone
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import time
import uuid
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


def fingerprint(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def new_run(output):
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    run = Path(output).resolve() / (stamp + '-' + uuid.uuid4().hex[:8])
    run.mkdir(parents=True)
    return run


def run_process(command, log, timeout, cwd=ROOT):
    """自分の子プロセスだけを起動し、時間切れは子孫も終了する。"""
    start = time.monotonic()
    result = {'command': [str(x) for x in command], 'log': str(log)}
    with Path(log).open('w', encoding='utf-8') as output:
        try:
            process = subprocess.Popen(command, cwd=cwd, stdout=output, stderr=subprocess.STDOUT,
                                       start_new_session=os.name != 'nt',
                                       creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == 'nt' else 0)
        except OSError as error:
            result.update(status='tool_error', error=str(error), returncode=None)
        else:
            try:
                code = process.wait(timeout=timeout)
                result.update(status='finished', returncode=code)
            except subprocess.TimeoutExpired:
                if os.name == 'nt':
                    subprocess.run(['taskkill', '/PID', str(process.pid), '/T', '/F'],
                                   stdout=output, stderr=subprocess.STDOUT, check=False)
                else:
                    try:
                        os.killpg(process.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                process.wait()
                result.update(status='timeout', returncode=process.returncode)
    result['seconds'] = round(time.monotonic() - start, 3)
    return result


def generate_samples(run, offline, timeout):
    destination = run / 'samples'
    command = ['cargo', 'run', '--locked']
    if offline:
        command.append('--offline')
    command += ['--example', 'validation_samples', '--', str(destination)]
    result = run_process(command, run / 'generation.log', timeout)
    if result['status'] != 'finished' or result['returncode'] != 0:
        raise RuntimeError('サンプル生成失敗: ' + json.dumps(result, ensure_ascii=False))
    names = json.loads((destination / 'samples.json').read_text(encoding='utf-8'))
    if not names or not all(isinstance(n, str) and n.replace('-', '').isalnum() for n in names):
        raise ValueError('不正なサンプル一覧')
    return [destination / (name + '.epub') for name in names]


def broken_reference(source, destination):
    """自作サンプルのnavに不明参照を追加した負例。原本は変更しない。"""
    with ZipFile(source) as original, ZipFile(destination, 'w') as output:
        for entry in original.infolist():
            data = original.read(entry.filename)
            if entry.filename == 'OEBPS/nav.xhtml':
                data = data.replace(b'</ol>', b'<li><a href="missing-quality.xhtml">Missing</a></li></ol>', 1)
            output.writestr(entry, data)


def epubcheck_report(data, returncode, expected_version):
    if not isinstance(data, dict) or not isinstance(data.get('checker'), dict):
        raise ValueError('不正なEPUBCheck JSON')
    checker = data.get('checker', {})
    messages = data.get('messages')
    counts = [checker.get(key) for key in ('nFatal', 'nError', 'nWarning', 'nUsage')]
    if (not isinstance(messages, list) or any(type(n) is not int or n < 0 for n in counts)
            or checker.get('checkerVersion') != expected_version
            or any(not isinstance(m, dict) or not isinstance(m.get('ID'), str)
                   or m.get('severity') not in ('FATAL', 'ERROR', 'WARNING', 'WARN', 'INFO', 'USAGE', 'SUPPRESSED')
                   for m in messages)):
        raise ValueError('EPUBCheck JSONの形式またはバージョンが一致しません')
    findings = [m for m in messages if m['severity'].upper() in ('FATAL', 'ERROR', 'WARNING', 'WARN', 'USAGE')]
    if counts[3]:
        status = 'tool_error'
    elif any(counts[:3]) or findings:
        status = 'findings'
    elif returncode == 0:
        status = 'pass'
    else:
        status = 'tool_error'
    return {'status': status, 'version': checker['checkerVersion'],
            'counts': dict(zip(('fatal', 'error', 'warning', 'usage'), counts)), 'messages': messages}


def check_epub(jar, book, directory, java, timeout, expected_version):
    directory.mkdir()
    report = directory / 'report.json'
    result = run_process([java, '-jar', str(jar), str(book), '--failonwarnings', '--json', str(report)],
                         directory / 'process.log', timeout)
    result.update(book=str(book), report=str(report))
    if result['status'] == 'finished':
        try:
            result.update(epubcheck_report(json.loads(report.read_text(encoding='utf-8')),
                                          result['returncode'], expected_version))
        except (OSError, ValueError, TypeError, AttributeError) as error:
            result.update(status='invalid_report', error=str(error))
    return result


def finish(output, run, summary):
    write_json(run / 'summary.json', summary)
    write_json(Path(output).resolve() / 'latest-run.json', {'run': str(run), **summary})
    print(f"結果: {run / 'summary.json'}", flush=True)


def accessibility_negative(source, destination):
    """画像の代替テキストを欠落させる負例。生成した書籍の複製専用。"""
    changed = False
    with ZipFile(source) as original, ZipFile(destination, 'w') as output:
        for entry in original.infolist():
            data = original.read(entry.filename)
            if entry.filename.endswith('.xhtml'):
                text = data.decode('utf-8')
                text, count = re.subn(r'(<img\b[^>]*?)\s+alt="[^"]*"', r'\1', text)
                changed |= count > 0
                data = text.encode('utf-8')
            output.writestr(entry, data)
    if not changed:
        raise ValueError('負例用サンプルに画像がありません')


def ace_report(data, returncode):
    if not isinstance(data, dict):
        raise ValueError('不正なAce JSON')
    version = data.get('earl:assertedBy', {}).get('doap:release', {}).get('doap:revision')
    outcome = data.get('earl:result', {}).get('earl:outcome')
    assertions = data.get('assertions')
    if (data.get('@type') != 'earl:report' or version != '1.4.6'
            or outcome not in ('pass', 'fail') or not isinstance(assertions, list) or not assertions):
        raise ValueError('Ace JSONの形式またはバージョンが一致しません')
    findings = []
    review_required = []

    def visit(node, subject=''):
        if not isinstance(node, dict):
            raise ValueError('不正なAce assertion')
        subject = node.get('earl:testSubject', {}).get('url', subject)
        node_outcome = node.get('earl:result', {}).get('earl:outcome')
        if node is not data and node_outcome not in ('pass', 'fail', 'cantTell', 'untested', 'inapplicable'):
            raise ValueError('結果のない、または未知のAce assertion')
        if node_outcome in ('cantTell', 'untested'):
            review_required.append({'file': subject, 'outcome': node_outcome})
        if 'assertions' in node:
            if not isinstance(node['assertions'], list):
                raise ValueError('不正なAce assertions')
            for child in node['assertions']:
                visit(child, subject)
        else:
            result = node.get('earl:result', {})
            if result.get('earl:outcome') in ('fail', 'cantTell', 'untested'):
                test = node.get('earl:test', {})
                rule = test.get('dct:title')
                if not isinstance(rule, str) or not rule:
                    raise ValueError('ルール名のないAce指摘')
                findings.append({'rule': rule, 'outcome': node_outcome, 'impact': test.get('earl:impact', 'unknown'),
                                 'file': subject, 'description': result.get('dct:description', ''),
                                 'pointer': result.get('earl:pointer', {})})

    visit(data)
    return {'status': 'tool_error' if returncode else ('findings' if findings or review_required or outcome == 'fail' else 'pass'),
            'version': version, 'outcome': outcome, 'findings': findings,
            'review_required': review_required,
            'a11y_metadata': data.get('a11y-metadata', {})}


def check_ace(book, directory, node, browser, timeout):
    directory.mkdir()
    report = directory / 'report.json'
    result = run_process([node, str(ROOT / 'tools/quality/ace-runner.cjs'), str(book),
                          str(directory), str(browser), str(int(timeout * 1000))],
                         directory / 'process.log', timeout)
    result.update(book=str(book), report=str(report))
    if result['status'] == 'finished':
        # 起動失敗でレポートが無い場合は検査未完了であり、指摘ゼロではない。
        if result['returncode'] != 0:
            result['status'] = 'tool_error'
        else:
            try:
                result.update(ace_report(json.loads(report.read_text(encoding='utf-8')), result['returncode']))
            except (OSError, ValueError, TypeError, AttributeError) as error:
                result.update(status='invalid_report', error=str(error))
    return result


def compare_ace_baseline(results, baseline):
    """自作サンプルだけの既知指摘を上限件数で比較。新規の指摘は免除しない。"""
    allowed = baseline.get('allowed_rule_counts', {})
    if (baseline.get('version') != '1.4.6' or not isinstance(allowed, dict)
            or any(type(count) is not int or count < 0 for count in allowed.values())
            or not isinstance(baseline.get('samples'), list) or not baseline['samples']):
        raise ValueError('不正なAce baseline')
    actual_names = Counter(Path(result['book']).name for result in results)
    expected_names = Counter(baseline['samples'])
    differences = []
    if actual_names != expected_names:
        differences.append({'samples': dict(actual_names), 'expected': dict(expected_names)})
    for result in results:
        counts = Counter(f['rule'] for f in result.get('findings', []))
        excess = {rule: count for rule, count in counts.items() if count > allowed.get(rule, 0)}
        if (result['status'] not in ('pass', 'findings') or excess or result.get('review_required')
                or result.get('outcome') == 'fail' and not counts):
            differences.append({'book': result['book'], 'status': result['status'], 'excess': excess,
                                'review_required': result.get('review_required', [])})
    return differences
