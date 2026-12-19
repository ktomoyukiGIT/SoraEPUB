"""公式EPUBCheckで代表EPUBと指定EPUBを検査。警告も失敗扱い。

python3 tests/epubcheck.py /path/to/epubcheck.jar --offline --self-test
検査器や依存の取得は行わない。実行ごとに出力を保存する。
"""
import argparse
import math
from pathlib import Path
from epub_validation import (broken_reference, check_epub, fingerprint, finish,
                             generate_samples, new_run)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('jar', type=Path)
    parser.add_argument('--offline', action='store_true')
    parser.add_argument('--epub', type=Path, action='append', default=[])
    parser.add_argument('--output', type=Path, default=Path('target/epubcheck'))
    parser.add_argument('--timeout', type=float, default=120)
    parser.add_argument('--java', default='java')
    parser.add_argument('--expected-version', default='5.4.0')
    parser.add_argument('--skip-generation', action='store_true', help='--epubの指定分だけ検査')
    parser.add_argument('--self-test', action='store_true', help='不明参照の負例を検出することも確認')
    args = parser.parse_args()
    if not math.isfinite(args.timeout) or args.timeout <= 0 or not args.jar.is_file():
        parser.error('正のtimeoutと存在する公式JARを指定してください')
    if args.skip_generation and (not args.epub or args.self_test):
        parser.error('--skip-generationは--epubが必要で、--self-testとは併用できません')
    run = new_run(args.output)
    summary = {'tool': 'EPUBCheck', 'expected_version': args.expected_version,
               'jar_sha256': fingerprint(args.jar), 'complete': False, 'ok': False, 'results': []}
    try:
        books = [] if args.skip_generation else generate_samples(run, args.offline, args.timeout)
        books += [p.resolve() for p in args.epub]
        for index, book in enumerate(books, 1):
            print(f'EPUBCheck: {book.name}', flush=True)
            result = check_epub(args.jar.resolve(), book, run / f'book-{index}', args.java,
                                args.timeout, args.expected_version)
            summary['results'].append(result)
        if args.self_test:
            book = run / 'broken-reference.epub'
            broken_reference(books[0], book)
            result = check_epub(args.jar.resolve(), book, run / 'self-test', args.java,
                                args.timeout, args.expected_version)
            summary['self_test'] = result
            summary['self_test_ok'] = result['status'] == 'findings' and any(
                m['ID'] == 'RSC-007' for m in result.get('messages', []))
        summary['complete'] = (all(r['status'] in ('pass', 'findings') for r in summary['results'])
                               and (not args.self_test or summary['self_test']['status'] in ('pass', 'findings')))
        summary['ok'] = (summary['complete'] and all(r['status'] == 'pass' for r in summary['results'])
                         and summary.get('self_test_ok', True))
    except (OSError, ValueError, RuntimeError) as error:
        summary['setup_error'] = str(error)
    finish(args.output, run, summary)
    return 0 if summary['ok'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
