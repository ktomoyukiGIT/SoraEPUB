# デスクトップアプリのビルド

SoraEPUBはRust + Tauri 2によるmacOS・Windows・Linux向けアプリです。公開内容はソースとガイドで、ビルド済みアプリは配布しません。対象OS上でビルドしてください。

## 必要なもの

共通でRust 1.90以降（推奨: stable）、Node.js 22以降/npm、Python 3.11以降を用意します。OS固有の前提は[Tauri公式手順](https://v2.tauri.app/start/prerequisites/)に従ってください。

| OS | 必要な環境 |
| --- | --- |
| macOS | macOS 13以降、Xcode Command Line Tools |
| Windows | Windows 10/11、Visual Studio C++ Build Tools（MSVC）、WebView2。GNU版ではなくMSVC版Rustを使用 |
| Linux | WebKitGTK 4.1、GTK 3、C/C++開発環境、AppIndicator、librsvg、libxdo、既定ブラウザ用xdg-utils、日本語フォント |

Ubuntu 24.04の例：

```sh
sudo apt-get install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libxdo-dev xdg-utils fonts-noto-cjk
```

## 依存の準備

リポジトリのルートで実行します。初回の取得にはネットワークが必要です。macOS/Linux：

```sh
export CARGO_HOME=/tmp/soraepub-cargo
npm ci --prefix desktop
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
```

Windows PowerShell：

```powershell
$env:CARGO_HOME = Join-Path $env:TEMP 'soraepub-cargo'
npm ci --prefix desktop
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
```

以後は同じCARGO_HOMEを使用してください。キャッシュを削除した場合は依存を再取得します。

## ビルドと起動

macOS/Linuxでは`python3`、Windowsでは`python`を使用します。

```sh
python3 tools/build_desktop.py
```

```powershell
python tools/build_desktop.py
```

| OS | debug実行ファイル |
| --- | --- |
| macOS | `target/desktop/debug/bundle/macos/SoraEPUB.app` |
| Windows | `target/desktop/debug/soraepub-desktop.exe` |
| Linux | `target/desktop/debug/soraepub-desktop` |

`--release`で最適化ビルド、`--bundle`で現在のOS向けパッケージも作成できます。通常ビルドはoffline/locked・未署名で実施し、Windows/Linuxではパッケージ作成を省略します。OSごとにインストーラー生成の追加依存が必要になる場合があります。

`cd desktop`から`npm run dev`でも開発画面を起動できます。`npm run build`は現在のOS用実行ファイルをパッケージ化せずビルドします。`.command`の起動補助はmacOS専用です。

使用中の原稿を保存し、旧アプリを終了してから起動してください。操作は[操作マニュアル](../docs/SoraEPUB_User_Manual/index.html)、許諾は[権利表記一覧](../THIRD_PARTY_NOTICES.txt)を参照してください。ガイドの画面例はmacOSで作成しています。Windows/Linuxでは⌘をCtrlに読み替え、ネイティブメニューやダイアログの外観差を考慮してください。

## 確認範囲

macOS Intelではローカルの確認を実施しています。Windows/Linuxと他アーキテクチャの実機操作を完了したという意味ではありません。OS別のビルド・コア/デスクトップ試験・WebView接続はGitHub Actionsの「デスクトップのOS別検証」で確認できる構成です。結果が成功しているOS/コミットを個別に確認してください。縦書き・IME・保存ダイアログ・強制終了からの復旧は各OSの実環境でも確認が必要です。
