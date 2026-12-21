"""固定seedの自作原稿・画像で測定用の新規フォルダを準備。既存原稿を読まない。"""
import hashlib
import json
from pathlib import Path
import random
import struct
import sys
import zlib

def fixtures(out):
    out.mkdir(parents=True, exist_ok=False)
    def text(size):
        unit = '庭の道を歩くと、風と光が静かに広がります。青空《あおぞら》を見上げ、次の章へ進みます。'
        lines, length, n = [], 0, 0
        while length < size:
            n += 1
            line = (f'［＃章：確認の章{n // 100 + 1}］\n' if n % 100 == 1 else '') + f'段落{n:05}：' + unit * 4 + '\n'
            lines.append(line); length += len(line)
        return ''.join(lines) + '【終端】末尾だけの確認語。\n'
    def png(seed):
        pixels = random.Random(seed).randbytes(256 * 256 * 3)
        raw = b''.join(b'\0' + pixels[y*768:(y+1)*768] for y in range(256))
        def chunk(kind, data):
            return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
        return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 256, 256, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')
    manifest = []
    for name, size, images in [('normal', 100000, 0), ('large', 1000000, 0), ('images', 30000, 20)]:
        assets = [dict(path=f'noise-{i:02}.png', media_type='image/png', data=list(png(i))) for i in range(images)]
        source = text(size)
        for a in assets:
            source += f'［＃色のノイズを示す確認図（{a["path"]}）入る］\n画像の後の本文です。\n'
        item = dict(title=f'自作の性能確認・{name}', creator='SoraEPUB試験原稿', identifier=f'urn:soraepub:performance:{name}',
                    writing_mode='vertical_rl', source=source, assets=assets, metadata={'languages':['ja']})
        (out / f'{name}.input.json').write_text(json.dumps(item, ensure_ascii=False, separators=(',', ':')), encoding='utf-8')
        (out / f'{name}.sora').write_text(json.dumps(dict(format='soraepub-project', version=4, **item), ensure_ascii=False, separators=(',', ':')), encoding='utf-8')
        manifest.append(dict(name=name, characters=len(source), utf8_bytes=len(source.encode()), images=images,
                             asset_bytes=sum(len(a['data']) for a in assets), source_sha256=hashlib.sha256(source.encode()).hexdigest()))
    (out / 'manifest.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')
    return manifest


if __name__ == '__main__':
    print(json.dumps(fixtures(Path(sys.argv[1]).resolve()), ensure_ascii=False))
