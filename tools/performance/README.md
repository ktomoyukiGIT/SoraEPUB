# 自作原稿による任意の性能・安定性測定

通常アプリと利用者の原稿から分離した開発用測定です。新しいライブラリ・辞書・ブラウザの取得は行いません。通常の回帰試験やCIで10分の測定を自動実行する構成にはしていません。

## 実行例（macOS）

既存のCargoキャッシュ、固定済みの開発用Playwright／Chromeを使います。出力先は存在しない新しいフォルダを指定してください。以下の各`target/performance-my-run`を、実行ごとに別名にします。

```sh
python3 tools/performance/prepare.py target/performance-my-run/fixtures
CARGO_HOME=/tmp/soraepub-cargo cargo build --release --offline --locked --example performance_probe --example gui
python3 tools/performance/core.py target/performance-my-run/fixtures target/performance-my-run/core
node tools/prepare_desktop.mjs
node tools/performance/stability.cjs target/performance-my-run/fixtures target/performance-my-run/continuous 600
```

連続操作の末尾引数は秒数です（30〜3600、既定600）。最初の原稿読込と最後の保存保護確認を別に行うため、全実行時間は指定秒数より長くなります。Chromeの場所は`SORAEPUB_CHROME`で指定できます。

## 測定対象と保存内容

- 固定seedの自作本文とPNGだけを生成。通常約10万字、大容量約100万字、約3万字＋256×256画像20枚の3原稿。manifestに字数・原稿SHA・画像バイト数を記録。
- `performance_probe`は製品と同じ`app::preview/export`をreleaseビルドで各3回実行。JSON読込時間、プレビュー生成、EPUB生成、最初の書込時間を保存。ビルド時間は測定に含めない。
- macOSの`core.py`は`/usr/bin/time -l`の最大RSSをバイトで記録。その他の環境でRSSを測定できない場合はnullとする。値がない状態を0と扱わない。
- `stability.cjs`は専用Chromeと空きポートのRust APIを起動。既存の専用UIとCodeMirrorで、原稿切替、編集、Undo/Redo、プレビュー、画像ページ移動、保存・再読込、EPUB出力、取消・模擬保存失敗、作業コピーの内容保持を確認。
- 画像はネイティブ参照と同様にパス情報だけを画面へ渡し、試験用接続から必要な画像を読む。保存／復旧のRustネイティブ処理とOSダイアログはこの接続では模擬する。Nodeの実ファイルI/Oを含む値を、本物のネイティブ保存時間と説明しない。
- 終了時に`result.json`、途中は`progress.json`、失敗時は`failure.json`を保存。各操作と専用API呼出しの時間、ブラウザのJSヒープ・DOM情報、専用Rust APIのRSS、ブラウザ関連プロセスのRSS合計を残す。
- RSSはチェックポイントでの観測値で、共有メモリの二重計上を含みうるプロセス合計。実RAMの専有量や全瞬間のピークではない。JSヒープは自然なGCの影響を受けるため、初回と最終値の差だけでリークと断定しない。
- ブラウザ合計RSSの観測値が3GiBに達した場合は試験を停止。`finally`で自分が起動したブラウザ・API・サーバーだけを終了する。通常アプリや他のChromeプロファイルは使わない。

長時間に相当する保証を作るために日付や回数だけを増やさず、測定時間・操作回数・原稿条件を結果に明記してください。問題を再現できたときだけ、試験用接続や測定誤差を切り分けてから製品コードの限定修正を検討します。未対応の環境・実IME・数時間の実運用・実機の異常終了復旧等を、ブラウザ試験の成功で代替しません。

## 実ネイティブ保存の別確認

既存の`tools/test_desktop.py`は専用アプリの試験モードに自作の大原稿を渡せます。`SORAEPUB_TEST_PROJECT`と`SORAEPUB_TEST_ROUNDTRIP`へ今回の生成物・新規出力先を指定し、`--binary`で通常アプリと分けたバンドル、`--output-dir`で新しい検証先を選びます。この既存総合試験は19万字以上の原稿を想定し、通常の回帰も続けて実行します。性能の単独比較値とは区別してください。

## 実ネイティブでの有限な連続操作（macOS）

`native.mjs`は試験専用バンドルの`desktop-smoke.mjs`に組み込むスクリプトです。製品のinvoke・保存・画像読込・復旧処理を模擬しません。既存の`--smoke-test`用コマンドで指定ファイルを読み、保存先を試験領域へ固定します。`native.py`が専用プロセスを起動し、本文・指定書誌・画像・作業コピーを実ファイルと照合します。通常のOSダイアログ選択・IME入力の試験ではありません。

準備した専用UIを別フォルダへコピーし、その中の`desktop-smoke.mjs`だけを`native.mjs`へ差し替えます。`TAURI_CONFIG`の`build.frontendDist`をその絶対パスに指定して、`cargo build --manifest-path desktop/src-tauri/Cargo.toml --features tauri/custom-protocol --release --offline --locked`を実行します。Cargoキャッシュは既存のものを使い、生成バイナリを**別名の試験用.appのコピー**へ配置します。通常の`.app`を上書きしないでください。元バンドルと試験バイナリのSHAを記録します。

```sh
python3 tools/performance/native.py target/performance-my-run/fixtures target/performance-my-run/native \
  --binary /absolute/path/to/test-only/SoraEPUB.app/Contents/MacOS/soraepub-desktop \
  --seconds 7200 --interval 30
```

先に新しい出力先で`--seconds 60 --interval 5`の予備試験を行ってください。秒数は30〜14400、工程間隔は1〜60秒。100万字と画像20枚の原稿を2工程ずつ交互に扱い、各工程で追記・Undo/Redo・明示プレビュー・実バックアップ・実保存・再読込を行います。自動プレビューと追従はOFFです。画像工程では20ページを巡回します。20工程ごとに実EPUBを生成し、末尾では画像入りEPUBを保存します。バックアップのflushは既存処理が進行中なら完了前に戻るため、試験側で完了表示を待ち、その後に監督スクリプトが実ファイルの本文・指定書誌・画像を照合して応答します。

2秒ごとの`ps`観測で主プロセス・PPIDから追跡できる子プロセスのRSS合計を`memory.jsonl`に保存します。起動前からいたWebKitは除外し、親子関係で帰属できない新規WebKitは別項目へ記録します。他アプリのメモリをSoraEPUBの値と断定しません。RSS合計は共有メモリの重複を含み、サンプリング間の瞬間ピークを保証しません。WebKitのJSヒープ量は取得していません。

操作開始位置・表示/フォーカス状態を記録し、フォント準備の待機にも期限を設けています。前景を固定していないため、前景/背景や省電力状態の影響を分けて評価してください。

試験フォルダに`app.log`、`events.jsonl`、`progress.json`、最終`result.json`（失敗時`failure.json`）、最後の原稿と画像フォルダ・EPUB・復旧領域を残します。180秒の進捗停止、主プロセス群または新規WebKit候補を加えたRSS合計6GiB、全体の指定時間＋600秒を停止条件とします。候補に他アプリの影響がある場合も安全側に停止します。`caffeinate -i -w`は専用アプリの存続中だけアイドルスリープを抑え、システム設定は変更しません。終了時は自分のアプリとcaffeinateだけを終了します。

専用アプリの画面操作、ディスク照合、2秒の監視と画像URL寿命の計装も負荷に含みます。`save_ms`は実際のUI保存開始から完了まで、`reopen_ms`はRust読込とUIプレビューを含む時間です。無負荷の純粋I/O速度、手操作の入力遅延、異常終了からの復旧成功を意味しません。途中失敗時の経過時間や工程数を隠して「長時間成功」と表現しないでください。

## 前景・背景の切分け用診断（macOS）

`build_native_probe.py`は新しい保存先へRustソースとUIをコピーし、そのコピーだけに独立時計と実IPCの開始/完了ログを組み込みます。通常の製品Rust/UIソースは変更しません。通信を模擬するものではありません。背景条件用の、ファイルを扱わない空のAppKitウインドウも同時に作ります。Rust/Cargo・Swift/SDK・既存のCargoキャッシュを使い、ネットワーク取得はしません。

```sh
node tools/prepare_desktop.mjs
python3 tools/performance/build_native_probe.py target/my-native-probe
python3 tools/performance/native.py target/my-fixtures target/my-foreground \
  --binary target/my-native-probe/SoraEPUB.app/Contents/MacOS/soraepub-desktop \
  --seconds 300 --interval 10 --condition foreground --diagnostics --heartbeat 5 --gate
```

`--gate`で開始を待ちます。`ready`/`start-gate`と試験モードのPID、生存、失敗ファイルがないことを先に確認し、実画面で専用ウインドウを前景にします。その後、専用`config.json`の`start`をtrueへ原子的に更新します。画面取得ツールに終了済みアプリを選択すると通常起動になりうるため、異常終了後に選択して原稿を操作しないでください。

背景は同じ専用アプリを使い、NativeCover.appの小さいウインドウで「背景だが見える」条件、同ウインドウの「画面を覆う」で覆われる条件を分けます。画面の前景化・ボタン操作は通常のUI操作で行い、既存のアプリの文書を使わないでください。`--condition`は予定条件のラベルです。前景化・被覆は実画面の操作記録と合わせて確認します。focusedは文書内フォーカスで、非表示でもtrueになった実測があるためOSの前景判定に単独で使いません。hidden/visibilityも併記し、条件が変わった区間を分けて扱ってください。

- `--diagnostics`: 実IPCの呼出し準備・完了と結果、フォーカス/表示の変化を記録。コピーしたバンドルではUIを実行しないRustスレッドの時計も5秒間隔で記録。
- `--heartbeat 5`: JavaScriptタイマーの遅延、待機位置、フォント/画像準備、通信中のコマンドを5秒間隔で記録。`0`は無効。通知が背景動作に影響する可能性があるため、必要に応じて無通知の対照も測定する。
- heartbeatと表示状態通知は作業進捗に数えず、180秒停止の監視をリセットしない。60秒停止時は自分のアプリPIDだけを1秒sampleして記録する。Rust時計・JS通知・IPCのどこまで進んでいるかを比較し、原因を推定だけで断定しない。

診断のI/Oとタイマーも負荷に含みます。前景/背景の比較には同じビルド・原稿・間隔・通知設定を使い、成功時間や未完了工程を明記してください。

開始待ちと作業中の停止は別に判定します。`--setup-timeout`（10〜180秒、既定180）の間に開始できなければ`measurement_started:false` / `status:blocked`です。原稿の受渡し要求が出た後だけ、作業進捗180秒停止の監視と60秒時点のsampleを使います。開始待ちの時間切れをアプリのハングと表現しないでください。`status:pass`は原稿の機能検証の成功であり、予定条件の厳密な維持や不具合の原因特定を意味しません。

可視性変化を調べる短い往復には`--condition background-hidden`で開始し、専用原稿の保存後に通常の「隠す」操作を行います。再表示は実画面とvisibility=falseの両方で確認します。操作接続が失効した場合や復帰を確認できなかった場合は、その区間を未確認に残します。CLIへ前景化の代替となる外部UI自動操作は追加していません。

プレビューの試験側待機は、iframe差替え・load・画像load/errorを契機に準備を確認します。短周期のポーリングは使わず、新しい文書・ソース連動の準備・全画像の正常読込・フォント準備という条件と90秒の期限は維持します。これは試験側の待機改善であり、実アプリの過去の90秒待機切れや180秒進捗停止の原因特定を意味しません。

```sh
node tests/native_preview_wait.browser.cjs
```

既存のChrome/Playwrightで、短周期タイマーを1秒へ制限した正常読込、準備済み文書、iframe交換と、未準備文書・壊れた画像・フォント停止の期限を確認します。実ネイティブの背景条件の代わりにはしません。
