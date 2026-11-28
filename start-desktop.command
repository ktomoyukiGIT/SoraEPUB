#!/bin/zsh
cd "$(dirname "$0")" || exit 1
sora_desktop_app="$PWD/target/desktop/debug/bundle/macos/SoraEPUB.app"
if [[ ! -d "$sora_desktop_app" ]]; then
  echo '試作アプリがありません。先に python3 tools/build_desktop.py でビルドしてください。'
  read 'reply?Enterキーで終了します'
  exit 1
fi
open "$sora_desktop_app"
