"""OSごとのローカルビルド先。ユーザーの原稿や通常アプリを操作しない。"""
import os
from pathlib import Path
import platform
import tempfile


def cargo_cache():
    default = Path(tempfile.gettempdir()) / 'soraepub-cargo' if os.name == 'nt' else Path('/tmp/soraepub-cargo')
    return os.environ.get('CARGO_HOME', str(default))


def desktop_binary(root, release=False, system=None):
    system = system or platform.system()
    directory = Path(root) / 'target/desktop' / ('release' if release else 'debug')
    if system == 'Darwin':
        return directory / 'bundle/macos/SoraEPUB.app/Contents/MacOS/soraepub-desktop'
    return directory / ('soraepub-desktop.exe' if system == 'Windows' else 'soraepub-desktop')
