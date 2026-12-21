"""release版のコア測定。ビルド時間を含めず、macOSではtime -lの最大RSSも保存。"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]

if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('fixtures', type=Path)
    p.add_argument('output', type=Path)
    args = p.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    records = []
    for item in json.loads((args.fixtures / 'manifest.json').read_text()):
        name = item['name']; destination = args.output / name
        command = [str(ROOT / 'target/release/examples/performance_probe'), str((args.fixtures / f'{name}.input.json').resolve()), str(destination.resolve())]
        if sys.platform == 'darwin': command = ['/usr/bin/time', '-l'] + command
        print('コア測定: ' + name, flush=True)
        start = time.monotonic()
        with (args.output / f'{name}.stdout.log').open('w') as stdout, (args.output / f'{name}.time.log').open('w') as stderr:
            subprocess.run(command, stdout=stdout, stderr=stderr, check=True, timeout=180)
        result = json.loads((destination / 'metrics.json').read_text())
        text = (args.output / f'{name}.time.log').read_text()
        maximum = re.search(r'(\d+)\s+maximum resident set size', text)
        result.update(name=name, process_seconds=time.monotonic()-start,
                      peak_rss_bytes=int(maximum[1]) if maximum else None,
                      rss_method='macOS /usr/bin/time -l (bytes)' if maximum else 'unmeasured')
        records.append(result)
        (args.output / 'summary.json').write_text(json.dumps(records, ensure_ascii=False, indent=2)+'\n')
