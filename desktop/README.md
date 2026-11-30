# OS別の詳しいビルド・起動手順

SoraEPUBのソースから、自分のパソコンで起動できるアプリを作る手順です。macOSではMac用、WindowsではWindows用、LinuxではLinux用が作られます。

公開しているのはソースとガイドです。このページでは、初回の準備からアプリの起動まで説明します。以下のコマンドは、1行ずつ実行し、エラーが出たらその段階で止めてください。

| 使用するOS | 手順 |
| --- | --- |
| macOS 13以降 | [macOSで作る](#macos) |
| Windows 10/11（x64） | [Windowsで作る](#windows) |
| Linux（Ubuntu 24.04の例） | [Linuxで作る](#linux) |

[最適化版](#release) / [更新後の作り直し](#update) / [エラーへの対処](#troubleshooting) / [確認済みの範囲](#verification)

## 最初に確認すること

<a id="source"></a>
### 最新のmainからソースを取得する

1. [SoraEPUBの公開リポジトリ](https://github.com/ktomoyukiGIT/SoraEPUB)を開きます。
2. ブランチが **main** になっていることを確認します。
3. **Code → Download ZIP** を選びます。
4. ZIPを展開します。通常、`SoraEPUB-main`というフォルダになります。

この手順は0.9.1以降のソースが対象です。版を固定したい場合は、[v0.9.1のリリース](https://github.com/ktomoyukiGIT/SoraEPUB/releases/tag/v0.9.1)のSource codeからも取得できます。

ZIPを使う手順ではGitの導入は不要です。Gitで管理する場合は、次の方法でもmainを取得できます。

```sh
git clone --branch main https://github.com/ktomoyukiGIT/SoraEPUB.git
```

Gitで取得したフォルダ名は`SoraEPUB`です。以下の`SoraEPUB-main`をその名前に読み替えてください。

### 必要なソフトと役割

| ソフト | 要件・役割 |
| --- | --- |
| Rust / Cargo | Rust 1.90以降。stable推奨。変換処理とアプリ本体を作る |
| Node.js / npm | Node.js 22以降。編集画面を作る。自動検証は22系で実施 |
| Python | 3.11以降。ビルドの手順をまとめて実行する |
| OS固有の開発ツール | 各OSの手順で導入する |

必要なソフトの導入は原則として初回だけです。すでに導入している場合は、各OSの「バージョンを確認する」から進めます。

### コマンドを実行する場所

`Cargo.toml`、`desktop`、`tools`が並んでいるフォルダを「ソースのルート」と呼びます。特に記載がなければ、すべてのコマンドをこの場所で実行してください。

```text
SoraEPUB-main/
├─ Cargo.toml
├─ Cargo.lock
├─ desktop/
├─ tools/
└─ README.md
```

このページでは、出力先が揃うように`tools/build_desktop.py`を使います。

<a id="macos"></a>
## macOSで作る

### 1. 必要なソフトを導入する（初回）

「ターミナル」を開き、Appleの開発ツールを導入します。

```sh
xcode-select --install
```

インストール画面が出たら、完了するまで待ちます。導入済みと表示された場合は次へ進んでください。デスクトップ向けにはXcode Command Line Toolsを使用できます。[Tauri公式のmacOS準備手順](https://v2.tauri.app/start/prerequisites/#macos)

次に以下を導入します。

- [Node.js公式サイト](https://nodejs.org/en/download/)から、22系以降のmacOS用を導入します。Intel Macはx64、Apple SiliconはARM64向けを選びます。
- [Python公式サイト](https://www.python.org/downloads/)から、3.11以降のmacOS用を導入します。
- Rustは[公式手順](https://rust-lang.org/tools/install/)にある次のコマンドで導入し、標準のインストールを選びます。

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

インストール後はターミナルを一度閉じ、開き直してください。

### 2. バージョンを確認する

```sh
rustc --version
cargo --version
node --version
npm --version
python3 --version
```

Rustが1.90以上、Node.jsが22以上、Pythonが3.11以上であることを確認します。コマンドが見つからない場合は、[エラーへの対処](#troubleshooting)を参照してください。

### 3. ソースのフォルダへ移動する

[mainのZIPを取得して展開](#source)してください。ここでは、展開した`SoraEPUB-main`をホームフォルダの直下へ置いた例を使います。

```sh
cd "$HOME/SoraEPUB-main"
ls
```

`Cargo.toml`、`desktop`、`tools`が見えれば正しい場所です。別の場所へ展開した場合は、`cd`のパスを実際の場所に変更してください。

### 4. ビルドに必要な依存を取得する

インターネット接続が必要です。同じターミナルで順番に実行します。

```sh
export CARGO_HOME=/tmp/soraepub-cargo
npm ci --prefix desktop
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
```

`npm ci`は編集画面の依存を、2つの`cargo fetch`は変換部分とTauriアプリ部分の依存を、それぞれ固定されたバージョンで取得します。2つのRust workspaceは依存一覧が別なので、両方の取得が必要です。

### 5. 通常ビルドを実行する

```sh
python3 tools/build_desktop.py
```

初回は多数の`Compiling ...`が表示されます。最後まで処理が完了するのを待ちます。途中でエラーになった場合は、最後のエラーを確認してください。

### 6. アプリを起動する

```sh
open "target/desktop/debug/bundle/macos/SoraEPUB.app"
```

Finderから開く場合も、ソースフォルダ内の`target/desktop/debug/bundle/macos/SoraEPUB.app`を開きます。

ビルド終了時に`.app/Contents/MacOS/soraepub-desktop`と表示されても、Finderで開くのは上位の **SoraEPUB.app** です。最適化版は[こちら](#release)を参照してください。

<a id="windows"></a>
## Windowsで作る

以下は一般的なx64版Windows 10/11向けです。コマンドは **PowerShell** に入力します。ZIPはエクスプローラーの「すべて展開」で展開してから使用してください。

### 1. C++の開発ツールとWebView2を導入する（初回）

[Tauri公式のWindows準備手順](https://v2.tauri.app/start/prerequisites/#windows)のリンクから、次を導入します。

- **Microsoft C++ Build Tools**：インストーラーのワークロードで「C++によるデスクトップ開発」を選び、MSVCとWindows SDKを含めて導入します。[Rust公式のMSVC準備手順](https://rust-lang.github.io/rustup/installation/windows-msvc.html)も参照できます。
- **Microsoft Edge WebView2 Runtime**：アプリの編集画面に使用します。導入済みなら再インストールは不要です。

### 2. Rust・Node.js・Pythonを導入する（初回）

- [Rust公式サイト](https://rust-lang.org/tools/install/)からWindows用インストーラーを取得し、標準のMSVC版を導入します。
- [Node.js公式サイト](https://nodejs.org/en/download/)から22系以降のWindows x64用インストーラーを導入します。
- [Python公式サイト](https://www.python.org/downloads/)から3.11以降のWindows用を導入します。

導入が完了したらPowerShellを閉じ、開き直してください。

### 3. バージョンとRustの種類を確認する

```powershell
rustc --version
cargo --version
node --version
npm.cmd --version
python --version
rustc -vV
```

Rustが1.90以上、Node.jsが22以上、Pythonが3.11以上であることを確認します。`rustc -vV`の`host:`は、x64版では次の表示になります。

```text
host: x86_64-pc-windows-msvc
```

Pythonが`python`で見つからない場合は、次も確認します。

```powershell
py -3 --version
```

こちらで3.11以降が起動する場合は、以後の`python tools/build_desktop.py`を`py -3 tools/build_desktop.py`に置き換えられます。`--release`などの末尾の指定もそのまま付けます。

### 4. ソースのフォルダへ移動する

[mainのZIPを取得して展開](#source)します。ここでは、ドキュメントフォルダ内の`SoraEPUB-main`へ展開した例を使います。

```powershell
cd (Join-Path $env:USERPROFILE 'Documents\SoraEPUB-main')
Get-ChildItem
```

`Cargo.toml`、`desktop`、`tools`が見えれば正しい場所です。ドキュメントがOneDrive内にある場合など、展開先が違う場合は`cd`のパスを実際の場所に変更してください。

### 5. ビルドに必要な依存を取得する

インターネット接続が必要です。同じPowerShellで順番に実行します。

```powershell
$env:CARGO_HOME = Join-Path $env:TEMP 'soraepub-cargo'
npm.cmd ci --prefix desktop
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
```

Windowsでは`npm.cmd`を使い、PowerShellの`npm.ps1`実行ポリシーによる問題を避けます。`cargo fetch`は変換部分とTauriアプリ部分の両方が必要です。

### 6. 通常ビルドを実行する

```powershell
python tools/build_desktop.py
```

### 7. アプリを起動する

```powershell
.\target\desktop\debug\soraepub-desktop.exe
```

エクスプローラーからは、ソースフォルダ内の`target\desktop\debug\soraepub-desktop.exe`を開きます。

**通常版（debug）はログ用のターミナルも開く設定です。最適化版（release）は追加のターミナルを開かない設定です。** 最適化版の作り方は[こちら](#release)を参照してください。

<a id="linux"></a>
## Linuxで作る（Ubuntu 24.04）

既存の自動検証で使用したUbuntu 24.04の例です。デスクトップ画面へログインし、ターミナルを開いて操作します。ほかのディストリビューションでは、[Tauri公式のLinux準備手順](https://v2.tauri.app/start/prerequisites/#linux)に従ってパッケージ名を読み替えてください。

### 1. OS側の開発用パッケージを導入する（初回）

```sh
sudo apt update
sudo apt install build-essential curl wget file pkg-config libssl-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libxdo-dev patchelf xdg-utils fontconfig fonts-noto-cjk python3
```

これらはビルド、画面表示、メニュー操作、外部ブラウザ、日本語表示などに使用します。

### 2. RustとNode.jsを導入する（初回）

[公式手順](https://rust-lang.org/tools/install/)に従い、Rustを導入します。

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

標準のインストールを選び、ターミナルを開き直します。Node.jsは[公式ダウンロードページ](https://nodejs.org/en/download/)でLinux向けの22系以降を選び、表示される導入手順に従います。Ubuntuのパッケージから導入する場合も、実際のNode.jsの版を確認してください。

```sh
rustc --version
cargo --version
node --version
npm --version
python3 --version
```

Rustが1.90以上、Node.jsが22以上、Pythonが3.11以上であることを確認します。

### 3. ソースのフォルダへ移動する

[mainのZIPを取得して展開](#source)します。ここでは`SoraEPUB-main`をホームフォルダ直下へ置いた例を使います。

```sh
cd "$HOME/SoraEPUB-main"
ls
```

`Cargo.toml`、`desktop`、`tools`が見えることを確認します。展開先が違う場合は`cd`のパスを変更してください。

### 4. ビルドに必要な依存を取得する

インターネットへ接続した状態で実行します。

```sh
export CARGO_HOME=/tmp/soraepub-cargo
npm ci --prefix desktop
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
```

### 5. ビルドして起動する

```sh
python3 tools/build_desktop.py
./target/desktop/debug/soraepub-desktop
```

ビルドと起動には`sudo`を付けません。通常ビルドでは`.deb`やAppImageは作成しません。

<a id="release"></a>
## 最適化版（release）を作る

各OSの依存取得と通常版の起動を確認した後、同じソースフォルダ・同じCARGO_HOMEで実行します。

macOS・Linux：

```sh
python3 tools/build_desktop.py --release
```

Windows：

```powershell
python tools/build_desktop.py --release
```

最適化により通常ビルドより時間がかかる場合があります。作成先は`debug`から`release`へ変わります。

| OS | 起動するもの・コマンド |
| --- | --- |
| macOS | `open "target/desktop/release/bundle/macos/SoraEPUB.app"` |
| Windows | `.\target\desktop\release\soraepub-desktop.exe` |
| Linux | `./target/desktop/release/soraepub-desktop` |

Windowsで追加のターミナルが出ないことを確認するときは、エクスプローラーから **releaseフォルダの.exe** を開いてください。起動に使った既存のPowerShellはそのまま残ります。

<a id="update"></a>
## ソースを更新して作り直す

1. 原稿と画像を保存し、SoraEPUBを終了します。原稿と画像はソースフォルダの外にも保管してください。
2. 最新mainのZIPを新しいフォルダへ展開します。Gitで取得した場合は、ローカル変更を確認してから`git pull --ff-only`で更新できます。
3. 新しいソースのルートで、以下を実行します。

macOS・Linux：

```sh
export CARGO_HOME=/tmp/soraepub-cargo
npm ci --prefix desktop
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
python3 tools/build_desktop.py --release
```

Windows：

```powershell
$env:CARGO_HOME = Join-Path $env:TEMP 'soraepub-cargo'
npm.cmd ci --prefix desktop
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
python tools/build_desktop.py --release
```

キャッシュ不整合の対処で別のCARGO_HOMEを使った場合は、先頭の設定をその保存先へ変更してください。新しく開いたターミナルでもCARGO_HOMEの設定を実行する必要があります。

依存の取得にはネットワークを使用し、ビルド時のRust処理には`--offline --locked`を渡します。一時フォルダ内のキャッシュがOSなどによって削除された場合は、再取得が必要です。[Cargoの依存取得](https://doc.rust-lang.org/cargo/commands/cargo-fetch.html)・[保存先の説明](https://doc.rust-lang.org/cargo/guide/cargo-home.html)

<a id="troubleshooting"></a>
## エラーへの対処

### コマンドやファイルが見つからない

| 表示・症状 | 確認すること |
| --- | --- |
| `tools/build_desktop.py`が見つからない | `Cargo.toml`、`desktop`、`tools`が並ぶソースのルートへ移動する |
| `node`・`cargo`が見つからない | 導入後にターミナルを開き直し、バージョンを確認する |
| Pythonの版が古い・見つからない | 3.11以降を導入する。Windowsは`py -3 --version`も確認する |
| `Tauri CLIがありません` | ソースのルートで`npm ci --prefix desktop`を実行する。Windowsでは`npm.cmd`を使う |
| `npm.ps1`の実行が拒否される | PowerShellではこのページのとおり`npm.cmd`を使う |
| Windowsで`link.exe`が見つからない | MSVCとWindows SDKを含む「C++によるデスクトップ開発」を導入する |
| Linuxで`webkit2gtk-4.1`が見つからない | 使用OS向けのWebKitGTK 4.1開発用パッケージを導入する |
| `offline`関連で依存が見つからない | 同じCARGO_HOMEを指定し、ネット接続して両方の`cargo fetch --locked`を実行する |

### Windowsで「failed to find adler2 ... in path source」などのCargo内部エラーが出る

ローカルの依存キャッシュの不整合と、Cargo側の問題を切り分けます。既存キャッシュを削除せず、**新しい保存先へ依存を取得**して再試行できます。

ソースのルートで、同じPowerShellから順番に実行してください。`cargo fetch`が失敗したら、その段階で止めてエラーを確認します。

```powershell
$env:CARGO_HOME = Join-Path $env:TEMP ("soraepub-cargo-retry-" + [guid]::NewGuid().ToString("N"))
$env:CARGO_HOME
cargo fetch --locked
cargo fetch --locked --manifest-path desktop/src-tauri/Cargo.toml
python tools/build_desktop.py --release
```

表示されたCARGO_HOMEのパスを控えておくと、次のPowerShellでも同じ保存先を指定して使えます。次回のPowerShellでは`$env:CARGO_HOME = '控えた実際のパス'`として再設定できます（引用符内を控えたパスに置き換えます）。この切り分け手順ではCargo.lock、以前のキャッシュ、debugフォルダを削除しません。新しい保存先でも同じ内部エラーになる場合は、`cargo --version`とエラー全文を添えて確認してください。ログを公開する際は、ユーザー名などを含む個人パスを伏せてください。

### ビルドできたが、アプリの場所が分からない

通常版は`target/desktop/debug`、最適化版は`target/desktop/release`を確認します。Macではさらに`bundle/macos/SoraEPUB.app`を開きます。Windowsで最適化版を確認するときは、古いdebug版の.exeや、そのショートカットと取り違えないよう作成先を確認してください。

<a id="verification"></a>
## 確認済みの範囲と、配布について

| 環境 | 確認したこと |
| --- | --- |
| macOS Intel（ローカル） | ビルド・自動試験・実WebViewからの編集/保存/再読込/EPUB出力 |
| macOS Apple Silicon（CI） | 同上 |
| Windows x86_64/MSVC・Windows Server 2022（CI） | 同上 |
| Ubuntu 24.04 x86_64・Xvfb（CI） | 同上 |

自動試験の対象は通常ビルドです。[3 OSの検証結果](https://github.com/ktomoyukiGIT/SoraEPUB/actions/runs/46242501440)を参照してください。Windowsでは最適化版のビルド・起動についても確認報告がありますが、すべてのOS/CPU/最低OS版での確認ではありません。各環境のIME、ネイティブ保存ダイアログ、既定ブラウザ、強制終了からの復旧、縦書きの見た目は別途確認が必要です。

この手順は自分で使用するアプリをビルドするためのものです。インストーラーの作成・配布先の実行環境の導入・署名/公証・開発ツールのないPCへの設置確認は別の作業です。ここでは追加の`--bundle`指定を必須にしていません。

操作は[操作マニュアル](../docs/SoraEPUB_User_Manual/index.html)、同梱ソース等の許諾は[権利表記一覧](../THIRD_PARTY_NOTICES.txt)を参照してください。ガイドの画面例はmacOSで作成しており、Windows/Linuxでは⌘をCtrlに読み替えます。
