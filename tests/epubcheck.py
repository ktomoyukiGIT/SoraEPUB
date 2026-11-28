"""代表EPUBを生成し、EPUBCheckで警告も含めて検証する。

python3 tests/epubcheck.py /path/to/epubcheck.jar [--offline] [--epub book.epub]
Javaと公式EPUBCheck配布一式が必要。原稿をネットワークへ送信しない。
"""
import argparse
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('jar', type=Path)
parser.add_argument('--offline', action='store_true')
parser.add_argument('--epub', type=Path, action='append', default=[])
parser.add_argument('--output', type=Path, default=Path('target/epubcheck'))
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
jar = args.jar.resolve()
if not jar.is_file():
    parser.error('EPUBCheckのjarが見つかりません')
output = args.output.resolve()
output.mkdir(parents=True, exist_ok=True)
command = ['cargo', 'run', '--locked']
if args.offline:
    command.append('--offline')
command += ['--example', 'validation_samples', '--', str(output)]
subprocess.run(command, cwd=root, check=True)
books = [output / f'{name}.epub' for name in ('vertical', 'horizontal', 'empty-metadata')]
books += [p.resolve() for p in args.epub]
failed = []
for index, book in enumerate(books, 1):
    print(f'検証: {book.name}', flush=True)
    report = output / f'{index}-{book.stem}.json'
    result = subprocess.run(['java', '-jar', str(jar), str(book), '--failonwarnings', '--json', str(report)], cwd=root)
    if result.returncode:
        failed.append(book.name)
if failed:
    raise SystemExit('EPUBCheck失敗: ' + ', '.join(failed))
print(f'EPUBCheck: {len(books)}冊すべてエラー・警告なし。レポート: {output}')
