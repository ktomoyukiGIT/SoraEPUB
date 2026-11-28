# JIS X 0213:2004対応表の固定と再生成

## 原本と利用条件

- 提供元: [Project X0213 対応表案内](https://x0213.org/codetable/index.en.html)。ボランティア作成で、標準化機関の公認表ではありません。
- 原本: [JIS X 0213:2004 8-bit code vs Unicode mapping table](https://x0213.org/codetable/jisx0213-2004-8bit-std.txt)
- ヘッダー版日付: **3 May 2009**。取得日: 2026年11月16日。
- 同梱ファイル: `jisx0213-2004-8bit-std.txt`（取得した311904バイトを改変せず保存）。
- `.gitattributes`で原本の改行変換を無効化し、原本由来の空白も保持します。
- SHA-256: `de7ffd9b847869adba9431474fa873af179595335294b8f18d7fabe0cd5a7615`

原本ヘッダーの著作権表示・許諾は次のとおりです。原本・生成物に表示を保持します。この表はプロジェクト本体のMITライセンスとは別の許諾によります。

```text
Copyright (C) 2001 earthian@tama.or.jp, All Rights Reserved.
Copyright (C) 2001 I'O, All Rights Reserved.
Copyright (C) 2009 Project X0213, All Rights Reserved.
You can use, modify, distribute this table freely.
```

## 再生成（Python 3標準ライブラリのみ、通信不要）

リポジトリのルートで実行します。

```sh
shasum -a 256 data/jisx0213/jisx0213-2004-8bit-std.txt
python3 tools/generate_jisx0213.py
python3 tools/generate_jisx0213.py --check
CARGO_HOME=/tmp/soraepub-cargo cargo test --workspace --all-targets --offline
```

出力は`crates/soraepub-core/src/jisx0213_table.rs`。生成時に原本のSHA-256、行書式、重複、8-bit値の範囲、Unicodeスカラー、11233割当・39予約を検査します。不一致なら生成前に失敗します。`--check`は生成物との一致を検査し、書き換えません。ビルド・通常実行にPythonやネットワークは不要です。

- 面1: `(区+0x20, 点+0x20)`、面2: `(区+0xA0, 点+0xA0)`を8-bitキーとします。区・点は1〜94。
- 第2列のUnicode値だけを採用。コメント中の`Windows` / `Fullwidth`値やCP932による代替は採用しません。したがって1-1-4はU+002C、1-1-33はU+301Cです。
- 25割当の複数Unicode列を順序どおり保存。結合文字・声調列・互換漢字・補助漢字を正規化しません。IVSを補いません。
- 39予約と原表にない位置は未割当として解決せず、原稿を保持して診断します。Windows代替値のある予約位置（例1-13-80）も同様です。
- Rust試験で全17672座標を原本の標準列と照合し、境界・予約・欠番・複数Unicode・補助漢字・互換漢字・ルビ装飾・診断位置を検証します。

再取得する場合も元ファイルを上書きせず一時ファイルへ取得し、固定SHA-256と照合してください。上流更新に追随する場合は、版・許諾・ハッシュ・差分・テストをレビューした上で、この文書と生成スクリプトを同時更新します。フォントと字形を同梱・保証するものではありません。
