"""固定したJIS X 0213表からRustデータを再生成する（ネットワーク不要）。"""
import argparse
import hashlib
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'data/jisx0213/jisx0213-2004-8bit-std.txt'
OUTPUT = ROOT / 'crates/soraepub-core/src/jisx0213_table.rs'
SHA256 = 'de7ffd9b847869adba9431474fa873af179595335294b8f18d7fabe0cd5a7615'


def generate():
    raw = SOURCE.read_bytes()
    if hashlib.sha256(raw).hexdigest() != SHA256:
        raise ValueError('対応表のSHA-256が固定値と一致しません')
    entries = []
    seen = set()
    reserved = 0
    for line in raw.decode('ascii').splitlines():
        if line.startswith('##') or not line:
            continue
        code, value, comment = line.split('\t', 2)
        if not re.fullmatch(r'0x[0-9A-F]{4}', code):
            raise ValueError(line)
        key = int(code, 16)
        hi, lo = key >> 8, key & 255
        if not (0x21 <= hi <= 0x7e and 0x21 <= lo <= 0x7e
                or 0xa1 <= hi <= 0xfe and 0xa1 <= lo <= 0xfe) or key in seen:
            raise ValueError(line)
        seen.add(key)
        if not value:
            if not comment.startswith('# <reserved>'):
                raise ValueError(line)
            reserved += 1
            continue  # Windows等のコメント内の代替コードは採用しない。
        if not re.fullmatch(r'U\+[0-9A-F]{4,6}(?:\+[0-9A-F]{4,6})?', value):
            raise ValueError(line)
        points = [int(v, 16) for v in value[2:].split('+')]
        if any(not (0x20 <= v <= 0x10ffff) or 0xd800 <= v <= 0xdfff for v in points):
            raise ValueError(line)
        encoded = ''.join('\\u{' + f'{v:x}' + '}' for v in points)
        entries.append((key, encoded))
    if len(entries) != 11233 or reserved != 39:
        raise ValueError('割当・予約数が想定と異なります')
    header = '''// tools/generate_jisx0213.pyで生成。直接編集しないこと。
// JIS X 0213:2004 / Project X0213 / 3 May 2009
// Copyright (C) 2001 earthian@tama.or.jp, All Rights Reserved.
// Copyright (C) 2001 I'O, All Rights Reserved.
// Copyright (C) 2009 Project X0213, All Rights Reserved.
// You can use, modify, distribute this table freely.
// 出典・SHA-256・生成手順: data/jisx0213/README.md
#[rustfmt::skip]
static MAPPING: &[(u16, &str)] = &[\n'''
    return header + ''.join(f'    (0x{k:04x}, "{v}"),\n' for k, v in sorted(entries)) + '];\n'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='生成済みファイルとの一致だけを検査')
    args = parser.parse_args()
    result = generate()
    if args.check:
        if OUTPUT.read_text() != result:
            raise SystemExit('生成済み対応表に差分があります')
        print('対応表のSHA-256・生成結果一致（11233割当・39予約）')
    else:
        OUTPUT.write_text(result)
        print('Rust対応表を生成（11233割当・39予約）')
