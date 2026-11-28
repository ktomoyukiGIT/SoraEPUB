# macOSアプリのビルド

SoraEPUB 0.9.0公開ベータのソースから、手元で使用するアプリをビルドする手順です。ビルド済みアプリの配布は行いません。対象環境と制限は[README](../README.md)を参照してください。

## 必要なもの

- macOS 13以降（動作確認はIntel Mac）
- Xcode Command Line Tools
- Rust 1.89以降、Node.js/npm、Python 3.11以降

## 依存の準備

初回はネットワーク接続が必要です。リポジトリのルートから実行します。

```sh
cd desktop
npm ci
CARGO_HOME=/tmp/soraepub-cargo cargo fetch --locked --manifest-path src-tauri/Cargo.toml
cd ..
```

依存のバージョンはpackage-lock.jsonとsrc-tauri/Cargo.lockで固定しています。

## ビルド・起動

```sh
CARGO_HOME=/tmp/soraepub-cargo python3 tools/build_desktop.py
```

作成先は`target/desktop/debug/bundle/macos/SoraEPUB.app`です。Finderからアプリを開くか、ルートの`start-desktop.command`をダブルクリックしてください。これは署名・公証済みの配布物ではありません。

依存キャッシュを削除した場合は、依存の準備を再実行してください。使用中の原稿を保存し、旧アプリを終了してから起動します。

操作は[操作マニュアル](../docs/SoraEPUB_User_Manual/index.html)を参照してください。同梱コードの許諾は[権利表記一覧](../THIRD_PARTY_NOTICES.txt)に収録しています。
