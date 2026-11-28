#!/bin/zsh
# Finderからダブルクリックして起動できます。
cd "$(dirname "$0")" || exit 1
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null; then
  echo 'Rust / Cargoをインストールしてください。'
  read 'reply?Enterキーで終了します'
  exit 1
fi
cargo build -p soraepub-core --example gui || exit 1
./target/debug/examples/gui &
sora_gui_pid=$!
trap 'kill "$sora_gui_pid" 2>/dev/null' EXIT INT TERM
for attempt in {1..50}; do
  if curl -fsS http://127.0.0.1:4317/ >/dev/null 2>&1; then
    open http://127.0.0.1:4317/
    break
  fi
  sleep 0.1
done
wait "$sora_gui_pid"
