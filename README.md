# SoraEPUB

<p align="center">
  <img src="desktop/app-icon.svg" alt="SoraEPUBのアプリアイコン" width="320" height="320">
</p>

**日本語の本を、ここから。**

青空文庫形式の原稿を編集し、縦書き・横書きのEPUB 3へ書き出す日本語EPUB制作エディタです。現在のバージョンは **0.9.4（公開ベータ）** です。

0.9.2では、エディタのフォント・文字サイズ・文字色・背景色を別画面で設定できます。プレビュー下部の「−」「＋」で表示倍率を変え、「100%」で標準へ戻せます。原稿の対応段落には一時的な目印を表示します。表示設定はアプリ共通で保存し、原稿・制作データ・EPUBには影響しません。

0.9.4では、ルビ・青空文庫形式の注記・空行を保持した本文をUTF-8の.txtとして書き出せます。専用アプリとブラウザ版の「本文テキストを書き出す」を使用します。

0.9.3では、本文読み込み時に新しい本と本文の入れ替えを選べます。新規作成の表示、画像フォルダの互換性、EPUB保存と終了時の保護を改善し、窓見出しの2行／3行取りと表示設定の追加調整も含めました。

公開内容はソースとガイドです。ビルド済みアプリは配布しません。

## ガイド

[公開ガイドブック](https://ktomoyukigit.github.io/SoraEPUB/)から、操作マニュアル・対応注記リファレンス・PDF・制作サンプルを参照できます。オフラインでは[ガイドの入口](docs/index.html)を開いてください。

- [操作マニュアル](docs/SoraEPUB_User_Manual/index.html)
- [対応注記リファレンス](docs/SoraEPUB_Annotation_Reference/index.html)

## 主な機能

- ルビ・文字装飾・見出し・字下げ・図版・脚注/文末注・リンク・リスト・単純な表。
- 原稿とプレビューの連動、目次、注記の入力、検索・置換。
- 編集画面の選択文字をドラッグして移動。MacはOption、WindowsはCtrlを押しながらドロップするとコピー。移動・コピーは一度のUndoで取り消せます。Windowsのやり直しはCtrl+YまたはCtrl+Shift+Z。
- 書誌・表紙・奥付の設定、縦書き/横書きEPUB 3の出力。
- `.sora`形式での保存・別名保存、作業バックアップと確認付き復旧。

原稿が正本です。書名や本文の数字を自動で補正・挿入しません。未対応注記は原文と位置を保持して報告します。

## ビルドと起動

### デスクトップアプリ（macOS・Windows・Linux）

[OS別の詳しいビルド手順](desktop/README.md)に、必要なソフトの導入からソース取得・依存の準備・ビルド・起動まで記載しています。

[macOS](desktop/README.md#macos) / [Windows](desktop/README.md#windows) / [Linux（Ubuntu）](desktop/README.md#linux) / [最適化版](desktop/README.md#release) / [エラー対処](desktop/README.md#troubleshooting)

起動前に、使用中の原稿を保存して旧アプリを終了してください。

### ローカルブラウザ版・変換CLI

Rust 1.89以降を用意し、リポジトリのルートで実行します。初回の依存取得にはネットワーク接続が必要です。

```sh
cargo fetch --locked
cargo run --offline --locked -p soraepub-core --example gui
```

上のコマンドは各OSで共通です。CARGO_HOMEの準備はビルド手順に従ってください。

起動後に http://127.0.0.1:4317/ を開きます。終了は起動したターミナルでCtrl+Cです。

CLIでUTF-8の原稿を変換する場合：

```sh
cargo run --offline --locked -p soraepub-core --example convert -- input.txt output.epub ./images
```

画像フォルダの指定は省略可能で、省略時は原稿と同じフォルダを参照します。画像が不足する場合は出力を中止します。

## 公開ベータの対象と制限

macOS・Windows・Linuxを対象にしています。OSごとの前提とビルド方法は[ビルド手順](desktop/README.md)を参照してください。macOS Intelでは手元の確認を実施しています。OS別のビルド・試験は[自動検証](https://github.com/ktomoyukiGIT/SoraEPUB/actions/workflows/desktop-check.yml)の結果を参照してください。Windows/Linuxの実機操作や、すべてのCPU構成での動作を確認済みとするものではありません。

すべての青空文庫注記や複雑な表には対応していません。読書アプリによって表示が異なります。プレビューは読書端末の物理的なページ数を示しません。ブラウザ版のEPUB出力リクエストには32MBの制限があります。

原稿と画像は別途バックアップしてください。不具合を報告する場合は、OS・アプリの版、操作手順、期待した結果と実際の結果を添え、個人情報や原稿全文を含めず架空の最小例を使用してください。

## ライセンス

本プロジェクトが作成した部分は[MITライセンス](LICENSE)です。同梱コード・データの著作権と許諾原文は[権利表記一覧](THIRD_PARTY_NOTICES.txt)を参照してください。JIS対応表の[原本・生成条件](data/jisx0213/README.md)も保持しています。Cargo/npmの依存にはそれぞれのライセンスが適用されます。
