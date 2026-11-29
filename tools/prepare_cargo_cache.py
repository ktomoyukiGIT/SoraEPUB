"""lock固定のアーカイブを検証してCargoの一時キャッシュを再準備する。

通常はローカルのみ。--download-missingを指定した場合だけ不足分を取得する。
依存の更新・Cargo.lockの変更・ビルドは行わない。
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
from desktop_paths import cargo_cache
import shutil
import tempfile
import tomllib
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
REGISTRY = 'index.crates.io-1949cf8c6b5b557f'


def checksum(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def matching_index(path, required):
    if not path.is_file():
        return False
    available = {}
    for field in path.read_bytes().split(b'\0'):
        if field.startswith(b'{'):
            try:
                entry = json.loads(field)
                available[entry['vers']] = entry['cksum']
            except (ValueError, KeyError):
                continue
    return all(available.get(version) == expected for version, expected in required.items())


def install(source, destination):
    if source == destination:
        return
    if destination.is_file() and checksum(source) == checksum(destination):
        return
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as temporary:
        staging = Path(temporary.name)
    try:
        shutil.copyfile(source, staging)
        staging.replace(destination)
    finally:
        staging.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--download-missing', action='store_true')
    args = parser.parse_args()
    cargo_home = Path(cargo_cache())
    persistent = ROOT / '.local-cache/cargo/registry'
    target = cargo_home / 'registry'
    user_registry = Path.home() / '.cargo/registry'
    packages = {}
    for lock in [ROOT / 'Cargo.lock', ROOT / 'desktop/src-tauri/Cargo.lock']:
        for package in tomllib.loads(lock.read_text())['package']:
            source = package.get('source', '')
            if not source.startswith('registry+'):
                continue
            if source != 'registry+https://github.com/rust-lang/crates.io-index':
                raise SystemExit('未対応の依存レジストリです。取得せず停止します。')
            key = (package['name'], package['version'])
            previous = packages.setdefault(key, package['checksum'])
            if previous != package['checksum']:
                raise SystemExit('lock間のチェックサムが一致しません: ' + str(key))
    restored, downloaded, missing = [], [], []
    scratch = ROOT / 'target/cargo-cache-preparation'
    scratch.mkdir(parents=True, exist_ok=True)
    for (name, version), expected in sorted(packages.items()):
        filename = f'{name}-{version}.crate'
        candidates = [persistent / 'cache' / REGISTRY / filename, target / 'cache' / REGISTRY / filename]
        candidates.extend(sorted((user_registry / 'cache').glob('*/' + filename)))
        source = next((p for p in candidates if p.is_file() and checksum(p) == expected), None)
        if source is None and args.download_missing:
            url = f'https://static.crates.io/crates/{name}/{filename}'
            temporary = scratch / (filename + '.download')
            try:
                with urllib.request.urlopen(url, timeout=45) as response, temporary.open('wb') as output:
                    shutil.copyfileobj(response, output)
                if checksum(temporary) != expected:
                    raise ValueError('Cargo.lockのSHA-256と一致しません')
                source = temporary
                downloaded.append(f'{name}@{version}')
                print('取得・SHA照合: ' + downloaded[-1], flush=True)
            except (OSError, ValueError) as error:
                missing.append({'package': f'{name}@{version}', 'reason': str(error)})
                temporary.unlink(missing_ok=True)
                continue
        if source is None:
            missing.append({'package': f'{name}@{version}', 'reason': '検証可能なローカルアーカイブなし'})
            continue
        install(source, persistent / 'cache' / REGISTRY / filename)
        install(source, target / 'cache' / REGISTRY / filename)
        restored.append(f'{name}@{version}')
        if source.parent == scratch:
            source.unlink(missing_ok=True)

    # 初回導入済みの索引を再利用する。初回の索引取得は別の準備工程。
    indices = []
    missing_indices = []
    for package_name in sorted({name for name, _ in packages}):
        name = package_name.lower()
        relative = (f'1/{name}' if len(name) == 1 else f'2/{name}' if len(name) == 2
                    else f'3/{name[0]}/{name}' if len(name) == 3 else f'{name[:2]}/{name[2:4]}/{name}')
        candidates = [persistent / 'index' / REGISTRY / '.cache' / relative,
                      target / 'index' / REGISTRY / '.cache' / relative]
        candidates.extend(sorted((user_registry / 'index').glob('*/.cache/' + relative)))
        required = {version: expected for (package, version), expected in packages.items() if package == package_name}
        source = next((p for p in candidates if matching_index(p, required)), None)
        if source:
            install(source, persistent / 'index' / REGISTRY / '.cache' / relative)
            install(source, target / 'index' / REGISTRY / '.cache' / relative)
            indices.append(package_name)
        else:
            missing_indices.append(package_name)
    candidates = [persistent / 'index' / REGISTRY / 'config.json', target / 'index' / REGISTRY / 'config.json']
    candidates.append(user_registry / 'index' / REGISTRY / 'config.json')
    config = next((p for p in candidates if p.is_file()), None)
    if config:
        install(config, persistent / 'index' / REGISTRY / 'config.json')
        install(config, target / 'index' / REGISTRY / 'config.json')
    report = {'cargo_home': str(cargo_home), 'verified_archives': len(restored), 'index_entries': len(indices),
              'registry_config_available': config is not None,
              'downloaded': downloaded, 'missing': missing, 'missing_indices': missing_indices, 'locks_changed': False}
    (scratch / 'latest.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps(report, ensure_ascii=False), flush=True)
    return 1 if missing or missing_indices or config is None else 0


if __name__ == '__main__':
    raise SystemExit(main())
