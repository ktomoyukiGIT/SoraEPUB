# EPUB品質検査の開発用環境

アプリ本体のCargo/npm依存と分離した、任意の開発用ツールです。配布アプリへNode、Ace、Chromeを追加しません。SoraEPUBが生成した架空原稿のEPUBを検査します。インストールは準備時だけ行い、通常の検査で自動取得・更新はしません。

## 準備

Node 22以上、Python 3.11以上、Rust/Cargo、Java、Chrome/Chromiumの実行ファイルを用意します。EPUBCheckは公式5.4.0の配布一式を使用します。

```sh
PUPPETEER_SKIP_DOWNLOAD=true npm ci --prefix tools/quality --ignore-scripts --no-audit --no-fund
```

`package-lock.json`に全npm依存とintegrityを固定しています。Ace本体・Puppeteer runner・設定ストアは1.4.6。Playwrightは既存試験と同じ1.56.1です。ブラウザの自動取得とnpm install scriptは無効にしています。

[EPUBCheck 5.4.0公式配布](https://github.com/w3c/epubcheck/releases/tag/v5.4.0)のZIP SHA-256：

```
33350c61038e71dfb3d45a76aed04bf5481e6d5500cb780f6e98db8bbd15a28c
```

JARだけでなく同梱libも保持します。既存の開発環境では`.local-cache/tools/epubcheck-5.4.0/`を使用します。

## 実行

リポジトリのルートで、環境に合う`CARGO_HOME`とブラウザ実行ファイルを指定します。

```sh
CARGO_HOME=/tmp/soraepub-cargo python3 tests/epubcheck.py .local-cache/tools/epubcheck-5.4.0/epubcheck.jar --offline --self-test
CARGO_HOME=/tmp/soraepub-cargo python3 tests/ace.py --offline --self-test --browser '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
python3 -m unittest discover -s tests -p test_epub_validation.py
CARGO_HOME=/tmp/soraepub-cargo PLAYWRIGHT_MODULE="$PWD/tools/quality/node_modules/playwright-core" node tests/epub_typography.browser.cjs
```

Chromeの標準位置以外は、組版試験に`SORAEPUB_CHROME=/path/to/chrome`を指定します。Aceは`--browser`で明示します。通常のブラウザプロファイルや既存タブは使用しません。専用GUIを必要とする試験は、通常アプリと別の一時サーバーを `cargo run --offline --locked --example gui -- --port 0` で起動し、表示されたURLを試験スクリプトの環境変数へ渡します。書誌の画面試験は `node tools/prepare_desktop.mjs` の後、`SORAEPUB_TEST_API_URL=http://127.0.0.1:専用ポート PLAYWRIGHT_MODULE="$PWD/tools/quality/node_modules/playwright-core" node tests/accessibility_metadata.browser.cjs` です。

両検査スクリプトは7冊のサンプルを生成します。既存3冊に、表・リスト・脚注／文末注・共有注・章跨ぎ参照・複数作者・奥付を含む縦横／章分割on/offの4冊を追加しています。サンプル一覧は生成器の`samples.json`を参照します。

- EPUBCheckは警告も失敗です。`--self-test`は不明参照の負例で`RSC-007`が検出されることを確認します。
- Aceは既定でreport-onlyです。指摘があっても検査が完了すれば終了0ですが、`summary.ok`はfalseです。検査不能は終了1です。`--self-test`はalt欠落の負例で`image-alt`を検出します。
- 指摘をすべて失敗にする場合はAceの`--fail-on-findings`を使用します。
- 自作7冊の既知指摘からの悪化を検出する場合は`--baseline tools/quality/ace-baseline.json`を使用します。5つの書誌ルールだけを各1件まで認め、新規ルール・件数増加・サンプル不足・未完了を失敗にします。未知の書籍をこのbaselineで免除しません。
- 既存EPUBを追加検査するには`--epub /path/to/book.epub`。指定分だけなら`--skip-generation`を併用します。元EPUBは変更しません。初期検証での確認範囲は自作サンプルです。
- `--timeout`はサンプル生成／各検査プロセスの秒数（既定120）。時間切れは自分が起動したプロセス群を終了し、合格にしません。`--java`／`--node`で実行コマンドを指定できます。

## レポートの読み方

既定出力は`target/epubcheck/<実行ID>/`と`target/ace/<実行ID>/`です。`--output`で親フォルダを変更できます。実行ごとのログと生レポートを残し、以前の結果を再利用しません。`latest-run.json`は直近の結果への案内です。

`summary.json`には対象書籍、ツール版・JARまたはlockのSHA-256、コマンド、終了コード、所要時間、レポート位置、指摘を記録します。Aceの各`execution.json`にはNode・runner・Puppeteer版とブラウザのパスも記録します。

- `pass`：実検査の有効なレポートで指摘なし。
- `findings`：有効なレポートに指摘あり。Aceの要手動確認も黙って合格にしません。
- `tool_error`：起動失敗、usage error、異常終了。
- `timeout`：時間切れ。
- `invalid_report`：欠落／不正形式／想定外のツール版。

`complete`は通常検査と負例検査が完了したか、`ok`は通常書籍が全件合格したかを表します。Aceの`execution_ok`と`baseline_ok`は、アクセシビリティ適合とは別の値です。負例は通常書籍の合否へ混ぜません。

Ace APIの実戻り値`[jobId, report]`を確認し、生JSONを解析します。ルール名は実出力の`earl:test.dct:title`、位置はファイルと`earl:pointer`を保持します。EPUB位置を根拠なく原稿行へ置換しません。

設定隔離は固定版`@daisy/ace-config`のConfigStoreを使い、Aceをloadする前に検査プロセス内で出力先を差し替えます。通常のAce設定を読み書きしません。上流runnerのHTTP(S)遮断とheadless起動を利用しています。上流にはsandbox無効指定があるため、任意の未信頼EPUBを安全に実行するための隔離環境を保証するツールではありません。

## ライセンスと更新

自作の検査コードはSoraEPUBのMITです。外部コードを移植していません。Aceの本体はMIT、`@daisy/axe-core-for-ace`はMPL-2.0です。EPUBCheckのルートはBSD-3-Clauseで、配布libには別条件があります。Node、Chrome、生成HTMLレポートに含まれる第三者assetsも個別条件です。

```sh
node tools/quality/license-inventory.mjs > target/quality-licenses.json
```

この一覧は固定lockと実インストール版を照合し、各依存の許諾宣言、同梱LICENSE等の名前とハッシュを記録します。宣言のないものも列挙しますが、法的な配布許諾を自動判定しません。npm配布物に原許諾が含まれないものは上流の許諾も確認します。[Ace LICENSE](https://github.com/daisy/ace/blob/v1.4.6/LICENSE.txt)、[axe fork](https://github.com/daisy/axe-core)、[EPUBCheck LICENSE](https://github.com/w3c/epubcheck/blob/v5.4.0/LICENSE.md)。開発用依存をアプリや公開ZIPへ同梱する場合には、配布物全体のNOTICE・ライセンス・ソース提供条件を別途確認してください。

更新はpackage/lockとツール版検証を一組で行い、良／不良fixtureとbaseline差分を確認します。既知指摘が増えたからという理由だけでbaselineを増やしません。CIでは上流runnerの `ACE_TIMEOUT_INITIAL=30000` を指定し、初回ブラウザ起動の待機を30秒にしています。検査プロセス全体の上限（既定120秒）と失敗判定は維持します。ロールバックは旧lock・旧JARへ戻し、`npm ci`で開発環境を復元します。原稿・`.sora`のmigrationはありません。


## 明示入力したアクセシビリティ書誌

生成器は従来7冊と別に `explicit-accessibility-vertical.epub` / `explicit-accessibility-horizontal.epub` を出力します。文字のみの自作原稿について個別に書誌5項目を設定したサンプルです。未設定の既存7冊に値を補完しません。この2冊は `--skip-generation --epub ...` で個別に指定し、Aceでは `--fail-on-findings` を付けて指摘0を要求します。既知指摘のbaselineは適用しません。CI定義にも同じ厳格検査があります。

書誌の入力・保存世代6・旧版への戻し方は[操作の追補](../../docs/accessibility.html)を参照してください。発見用書誌やAceの成功を、支援技術との手動確認・適合性認証と同一視しません。

## 日本語組版の境界回帰

`tests/epub_typography.browser.cjs`の従来36配置に、`epub_typography_boundaries.cjs`の24配置を加えています。自作原稿から製品と同じpreview/exportで生成した縦横EPUBのXHTML/CSSを使い、圏点＋ルビ・長い両側ルビ・ルビ入り割り注・2/3行取り窓見出し・外字・縦中横と注番号・表・注参照を検査します。追加の依存・GUIサーバーは不要です。結果と失敗は同じ実行フォルダの`boundaries.json`へ、代表描画は実EPUBの段落とCSSを残した単独表示のPNGへ保存します。画像は一部の組合せだけの確認用で、全配置の目視確認や読書アプリでの実表示を代替しません。

## 指定したEPUBの結果を一覧で見る

既存のEPUBCheck／Aceを一度の入口から実行し、日本語のHTML一覧を作ります。検査器・ブラウザの自動取得やアプリへの同梱は行いません。通常の編集・保存・EPUB生成は検査器がなくても使えます。

```sh
python3 tools/quality/review.py '/path/to/book.epub'
python3 tools/quality/review.py '/path/to/book.epub' --epubcheck-jar '/path/to/epubcheck.jar' --browser '/path/to/chrome'
```

EPUBは複数指定できます。既定は両検査器、`--tool epubcheck`／`--tool ace`で一方だけを選べます。`--java`／`--node`、各書籍の`--timeout`（秒）、親保存先の`--output`も指定できます。未設定の任意書誌は補完しません。既知サンプル専用baselineは適用しません。

実行後に「一覧HTML」「一覧JSON」「保存先」の絶対パスを表示します。既定は`target/quality-review/<実行ID>/index.html`です。このHTMLをブラウザで開くと、書籍・検査器ごとの結果、指摘内容、EPUB内の位置、生JSON、詳細HTML、実行ログへ移動できます。原稿の行位置へ推測で変換しません。HTMLはローカルの静的ファイルで、外部通信やJavaScriptは使いません。

| 表示 | 意味 | この入口の終了コード |
|---|---|---|
| 検査完了（指摘なし） | 選択した検査が成立し、有効な生レポートに指摘なし | 0 |
| 指摘あり | 有効なレポートに警告・エラー・アクセシビリティ指摘、または要手動確認あり | 2 |
| 検査不能 | ツール欠落、時間切れ、不正・欠落レポート、対象不一致、対象EPUBの変更等 | 1 |

一部が検査不能でも、他の検査器で完了した結果は一覧へ残します。全体の表示は「検査不能」を優先します。「指摘なし」は自動検査の結果であり、手動項目を含む適合性の宣言ではありません。従来の`tests/epubcheck.py`／`tests/ace.py`の引数・終了コード・report-only動作は変更していません。

通常の原稿とEPUBは書き換えません。指定EPUBの検査前後のSHA-256を比較し、検査中に変わった対象は合格にしません。毎回新しい保存先で実行し、以前の`latest-run.json`を今回の結果として利用しません。切り戻す場合はこの入口を使わず、従来の検査コマンドをそのまま使用できます。
