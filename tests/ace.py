"""Ace 1.4.6で生成EPUBを検査。既定はreport-onlyで保存機能を制限しない。"""
import argparse
import math
import json
from pathlib import Path
from epub_validation import (ROOT, accessibility_negative, check_ace, compare_ace_baseline, fingerprint,
                             finish, generate_samples, new_run)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--browser', type=Path, required=True, help='専用headless起動に使うChrome/Chromium')
    parser.add_argument('--node', default='node')
    parser.add_argument('--offline', action='store_true')
    parser.add_argument('--epub', type=Path, action='append', default=[])
    parser.add_argument('--skip-generation', action='store_true')
    parser.add_argument('--self-test', action='store_true')
    parser.add_argument('--fail-on-findings', action='store_true')
    parser.add_argument('--baseline', type=Path, help='自作サンプルの既知指摘上限と比較し、新規指摘を失敗にする')
    parser.add_argument('--timeout', type=float, default=120)
    parser.add_argument('--output', type=Path, default=Path('target/ace'))
    args = parser.parse_args()
    if not math.isfinite(args.timeout) or args.timeout <= 0 or not args.browser.is_file():
        parser.error('正のtimeoutと存在するブラウザ実行ファイルを指定してください')
    if args.skip_generation and (not args.epub or args.self_test):
        parser.error('--skip-generationは--epubが必要で、--self-testとは併用できません')
    run = new_run(args.output)
    summary = {'tool': 'Ace', 'expected_version': '1.4.6', 'report_only': not args.fail_on_findings,
               'complete': False, 'ok': False, 'results': []}
    try:
        summary['lock_sha256'] = fingerprint(ROOT / 'tools/quality/package-lock.json')
        books = [] if args.skip_generation else generate_samples(run, args.offline, args.timeout)
        books += [p.resolve() for p in args.epub]
        for index, book in enumerate(books, 1):
            print(f'Ace: {book.name}', flush=True)
            result = check_ace(book, run / f'book-{index}', args.node, args.browser.resolve(), args.timeout)
            summary['results'].append(result)
        if args.self_test:
            book = run / 'missing-alt.epub'
            accessibility_negative(books[0], book)
            result = check_ace(book, run / 'self-test', args.node, args.browser.resolve(), args.timeout)
            summary['self_test'] = result
            summary['self_test_ok'] = result['status'] == 'findings' and any(
                f['rule'] == 'image-alt' for f in result.get('findings', []))
        summary['complete'] = (all(r['status'] in ('pass', 'findings') for r in summary['results'])
                               and (not args.self_test or summary['self_test']['status'] in ('pass', 'findings')))
        summary['ok'] = (summary['complete'] and all(r['status'] == 'pass' for r in summary['results'])
                         and summary.get('self_test_ok', True))
        if args.baseline:
            summary['baseline_sha256'] = fingerprint(args.baseline)
            summary['baseline_differences'] = compare_ace_baseline(
                summary['results'], json.loads(args.baseline.read_text(encoding='utf-8')))
            summary['baseline_ok'] = not summary['baseline_differences']
    except (OSError, ValueError, RuntimeError) as error:
        summary['setup_error'] = str(error)
    summary['execution_ok'] = summary['complete'] and summary.get('self_test_ok', True) and 'setup_error' not in summary
    finish(args.output, run, summary)
    return 0 if (summary['execution_ok'] and (summary['ok'] or summary['report_only'])
                 and summary.get('baseline_ok', True)) else 1


if __name__ == '__main__':
    raise SystemExit(main())
