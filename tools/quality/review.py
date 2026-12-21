"""指定EPUBを既存EPUBCheck/Aceで検査し、日本語の一覧と保存先を出力する。"""
import argparse
import html
import json
import math
import os
from pathlib import Path
import shutil
import sys
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tests'))
from epub_validation import (ace_report, epubcheck_report, fingerprint, new_run,
                             run_process, write_json)

LABELS = {'pass': '検査完了（指摘なし）', 'findings': '指摘あり', 'blocked': '検査不能'}


def aggregate(rows):
    if not rows or any(r['state'] == 'blocked' for r in rows):
        return 'blocked'
    return 'findings' if any(r['state'] == 'findings' for r in rows) else 'pass'


def blocked(tool, book, reason, **extra):
    return dict(tool=tool, book=str(book), state='blocked', reason=reason, **extra)


def collect(tool, books, directory, process):
    """新しい実行先の生レポートを既存パーサーで再確認。終了0だけで合格にしない。"""
    try:
        if process['status'] != 'finished':
            raise ValueError('検査プロセスが完了していません: ' + process['status'])
        summaries = list(directory.glob('*/summary.json'))
        if len(summaries) != 1:
            raise ValueError('今回の検査レポートがありません、または複数あります')
        summary_path = summaries[0]
        data = json.loads(summary_path.read_text(encoding='utf-8'))
        version = '5.4.0' if tool == 'EPUBCheck' else '1.4.6'
        if (data.get('tool') != tool or data.get('expected_version') != version
                or type(data.get('complete')) is not bool or data.get('setup_error')):
            raise ValueError('検査の準備またはレポート形式を確認してください: ' + str(data.get('setup_error', '')))
        results = data['results']
        if (not isinstance(results, list) or len(results) != len(books)
                or [r.get('book') for r in results] != [str(b) for b in books]):
            raise ValueError('今回の対象書籍と検査結果が一致しません')
        rows = []
        for book, result in zip(books, results):
            try:
                if result.get('status') not in ('pass', 'findings'):
                    reason = {'timeout': '時間切れ', 'tool_error': '検査器の起動・実行に失敗',
                              'invalid_report': '生レポートの欠落・形式不正'}.get(result.get('status'), '不明な検査状態')
                    raise ValueError(reason + ': ' + str(result.get('error', '実行ログを確認してください')))
                report = Path(result['report']).resolve()
                if not report.is_relative_to(directory.resolve()):
                    raise ValueError('生レポートが今回の保存先の外にあります')
                raw = json.loads(report.read_text(encoding='utf-8'))
                parsed = (epubcheck_report(raw, result['returncode'], version) if tool == 'EPUBCheck'
                          else ace_report(raw, result['returncode']))
                if parsed['status'] != result['status']:
                    raise ValueError('要約と生レポートの判定が一致しません')
                issues = parsed.get('findings', [m for m in parsed.get('messages', [])
                                               if m['severity'] in ('FATAL', 'ERROR', 'WARNING', 'WARN', 'USAGE')])
                reviews = parsed.get('review_required', [])
                row = dict(tool=tool, book=str(book), state=parsed['status'],
                           issues=issues, review_required=reviews,
                           counts=parsed.get('counts'), report=str(report),
                           summary=str(summary_path), reason=('要手動確認を含みます' if reviews else
                               '検査器が指摘ありと報告しています。生レポートを確認してください'
                               if parsed['status'] == 'findings' and not issues else ''))
                log = Path(result['log']).resolve()
                if log.is_relative_to(directory.resolve()) and log.is_file():
                    row['log'] = str(log)
                if report.with_suffix('.html').is_file():
                    row['html_report'] = str(report.with_suffix('.html'))
                rows.append(row)
            except (OSError, ValueError, TypeError, KeyError, AttributeError) as error:
                row = blocked(tool, book, str(error), summary=str(summary_path))
                log = Path(result.get('log', '')).resolve()
                if log.is_relative_to(directory.resolve()) and log.is_file():
                    row['log'] = str(log)
                rows.append(row)
        if data['complete'] != all(r.get('status') in ('pass', 'findings') for r in results):
            raise ValueError('検査完了フラグと結果が一致しません')
        if process['returncode'] not in (0, 1) or (process['returncode'] == 1 and aggregate(rows) == 'pass'):
            raise ValueError('検査の終了状態とレポートが一致しません')
        return rows
    except (OSError, ValueError, TypeError, KeyError, AttributeError) as error:
        return [blocked(tool, b, str(error)) for b in books]


def render(review, run):
    run = run.resolve()
    esc = lambda value: html.escape(str(value), quote=True)

    def link(filename, title):
        target = Path(filename).resolve()
        if not target.is_relative_to(run.resolve()) or not target.is_file():
            return ''
        href = quote(os.path.relpath(target, run).replace(os.sep, '/'), safe='/')
        return f'<a href="{href}">{esc(title)}</a>'

    rows = []
    for row in review['results']:
        links = ' ／ '.join(filter(None, [link(row[k], title) for k, title in
            [('html_report', '詳細HTML'), ('report', '生JSON'), ('summary', '検査要約'), ('log', '実行ログ'), ('launcher_log', '起動ログ')]
            if row.get(k)]))
        if not links:
            links = '検査未実施のため詳細レポートはありません'
        issues = []
        for issue in row.get('issues', []):
            code = issue.get('rule', issue.get('ID', '確認事項'))
            severity = issue.get('impact', issue.get('severity', ''))
            description = issue.get('description', issue.get('message', ''))
            location = issue.get('file') or issue.get('locations', [])
            pointer = issue.get('pointer', {})
            issues.append(f'<li><strong>{esc(code)}</strong> {esc(severity)}<p>{esc(description)}</p>'
                          f'<p>EPUB内の位置：{esc(location)} {esc(json.dumps(pointer, ensure_ascii=False)) if pointer else ""}</p></li>')
        manual = row.get('review_required', [])
        manual_text = f'<p>要手動確認：{len(manual)}項目。詳細は生レポートを確認してください。</p>' if manual else ''
        detail = (f'<details><summary>指摘の内容（{len(issues)}項目）</summary>{manual_text}<ul>{"".join(issues)}</ul></details>'
                  if issues or manual else '')
        rows.append(f'<tr><td>{esc(Path(row["book"]).name)}<br><small>{esc(row["book"])}</small></td>'
                    f'<td>{esc(row["tool"])}</td><td><strong>{LABELS[row["state"]]}</strong><p>{esc(row.get("reason", ""))}</p>{detail}</td><td>{links}</td></tr>')
    return ('<!doctype html><html lang="ja"><meta charset="utf-8">'
            '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; style-src \'unsafe-inline\'">'
            '<meta name="viewport" content="width=device-width,initial-scale=1"><title>EPUB検査結果</title>'
            '<style>body{font:16px/1.7 system-ui,sans-serif;max-width:1100px;margin:2em auto;padding:0 1em;color:#182c35;background:#fff}'
            'table{border-collapse:collapse;width:100%}th,td{border:1px solid #89999e;padding:.7em;text-align:left;vertical-align:top}'
            'small,pre{overflow-wrap:anywhere;white-space:pre-wrap}a{color:#005f70}td:first-child{max-width:24em}</style>'
            f'<h1>EPUB検査結果</h1><p><strong>{LABELS[review["state"]]}</strong></p>'
            f'<p>保存先：<code>{esc(run)}</code></p>'
            '<p>「検査不能」は検査が成立していない状態です。一部の検査が完了していても、全体を合格にはしません。'
            '指摘なしは自動検査の結果であり、内容・読み上げ・手動項目を含む適合性の宣言ではありません。</p>'
            '<p>EPUB内のファイル・行・CFI等を表示します。原稿行への推測変換や自動修正は行いません。</p>'
            '<table><thead><tr><th scope="col">書籍</th><th scope="col">検査器</th><th scope="col">結果</th>'
            '<th scope="col">レポート</th></tr></thead><tbody>' + ''.join(rows) + '</tbody></table>'
            '<p>' + link(run / 'summary.json', '一覧JSON') + '</p></html>')


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('epub', type=Path, nargs='+', help='検査するEPUB（原本は変更しません）')
    parser.add_argument('--tool', choices=['both', 'epubcheck', 'ace'], default='both')
    parser.add_argument('--epubcheck-jar', type=Path, default=ROOT / '.local-cache/tools/epubcheck-5.4.0/epubcheck.jar')
    parser.add_argument('--browser', type=Path, default=Path(os.environ.get('SORAEPUB_CHROME') or
                        (shutil.which('google-chrome') or shutil.which('chromium') or '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome')))
    parser.add_argument('--java', default='java')
    parser.add_argument('--node', default='node')
    parser.add_argument('--timeout', type=float, default=120, help='各書籍の検査時間上限（秒）')
    parser.add_argument('--output', type=Path, default=ROOT / 'target/quality-review')
    args = parser.parse_args(argv)
    if not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error('timeoutは正の有限値にしてください')
    books = [p.resolve() for p in args.epub]
    if len(set(books)) != len(books):
        parser.error('同じEPUBが重複しています')
    try:
        run = new_run(args.output)
    except OSError as error:
        print('検査不能：結果の保存先を作成できません: ' + str(error), file=sys.stderr)
        return 1
    hashes = {}
    for book in books:
        try:
            if book.is_file():
                hashes[str(book)] = fingerprint(book)
        except OSError:
            # 読めない対象も検査不能として一覧に残す。
            pass
    results = []
    for tool, script in [('EPUBCheck', 'epubcheck.py'), ('Ace', 'ace.py')]:
        if args.tool != 'both' and args.tool != ('epubcheck' if tool == 'EPUBCheck' else 'ace'):
            continue
        output = run / tool.lower()
        missing = ('EPUBCheck JARが見つかりません。--epubcheck-jarで指定してください' if tool == 'EPUBCheck' and not args.epubcheck_jar.is_file()
                   else 'Chrome/Chromiumが見つかりません。--browserで指定してください' if tool == 'Ace' and not args.browser.is_file() else '')
        if missing:
            rows = [blocked(tool, b, missing) for b in books]
        else:
            command = [sys.executable, str(ROOT / 'tests' / script)]
            command += ([str(args.epubcheck_jar.resolve()), '--java', args.java] if tool == 'EPUBCheck'
                        else ['--browser', str(args.browser.resolve()), '--node', args.node])
            command += ['--skip-generation', '--offline', '--timeout', str(args.timeout), '--output', str(output)]
            for book in books:
                command += ['--epub', str(book)]
            log = run / (tool.lower() + '-launcher.log')
            process = run_process(command, log, len(books) * args.timeout + 30)
            rows = collect(tool, books, output, process)
            for row in rows:
                row['launcher_log'] = str(log)
        results.extend(rows)
    for row in results:
        book = Path(row['book'])
        try:
            if str(book) not in hashes or fingerprint(book) != hashes[str(book)]:
                raise ValueError('対象EPUBが存在しないか、検査中に変更されています')
            row['sha256'] = hashes[str(book)]
        except (OSError, ValueError) as error:
            row.update(state='blocked', reason=str(error))
    review = dict(state=aggregate(results), complete=all(r['state'] != 'blocked' for r in results),
                  results=results, input_sha256=hashes, run=str(run))
    write_json(run / 'summary.json', review)
    (run / 'index.html').write_text(render(review, run), encoding='utf-8')
    print('全体: ' + LABELS[review['state']])
    for row in results:
        print(f'{row["tool"]} | {Path(row["book"]).name} | {LABELS[row["state"]]}')
        if row.get('reason'):
            print('  ' + row['reason'])
    print(f'一覧HTML: {run / "index.html"}\n一覧JSON: {run / "summary.json"}\n保存先: {run}')
    return {'pass': 0, 'findings': 2, 'blocked': 1}[review['state']]


if __name__ == '__main__':
    raise SystemExit(main())
