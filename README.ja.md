<p align="center"><a href="README.md">简体中文</a> &nbsp;·&nbsp; <a href="README.en.md">English</a> &nbsp;·&nbsp; <strong>日本語</strong></p>
<p align="center"><img src="docs/images/mark.svg" width="80" alt=""></p>
<h1 align="center">DownKyi Native</h1>
<p align="center"><strong>macOS・Windows・Linux で使える、軽快な Bilibili ダウンローダー</strong><br>Rust と NSH で開発したネイティブアプリです。リンクやライブラリから動画を選び、映像・音声・字幕・弾幕をまとめて保存できます。</p>

<p align="center">
  <a href="https://github.com/hinextxx/downkyi/releases/latest"><img alt="最新リリース" src="https://img.shields.io/github/v/release/hinextxx/downkyi?color=1674ce"></a>
  <a href="https://github.com/hinextxx/downkyi/releases"><img alt="リリースファイルの累計ダウンロード数" src="https://img.shields.io/github/downloads/hinextxx/downkyi/total?color=087e8b"></a>
  <a href="https://github.com/hinextxx/downkyi/actions/workflows/build.yml"><img alt="デスクトップ版のビルド状況" src="https://github.com/hinextxx/downkyi/actions/workflows/build.yml/badge.svg?branch=main"></a>
  <a href="#installation"><img alt="macOS · Windows · Linux" src="https://img.shields.io/badge/macOS-Windows%20%7C%20Linux-445774"></a>
  <a href="https://github.com/longbridge/nsh"><img alt="Rust + NSH" src="https://img.shields.io/badge/Rust-NSH-087e8b?logo=rust"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-525b70"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/hinextxx/downkyi/releases/latest">最新版をダウンロード ↓</a></strong>
  &nbsp;·&nbsp; <a href="#gallery">画面紹介</a>
  &nbsp;·&nbsp; <a href="#installation">インストール</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/releases">リリース履歴</a>
  &nbsp;·&nbsp; <a href="docs/development.md">開発ガイド</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/issues">不具合を報告</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/ja/tasks-dark.png">
  <img src="docs/images/ja/tasks-light.png" width="100%" alt="作品ごとにまとめた 6 件のダウンロード。進捗、転送速度、残り時間と各話の操作ボタンを表示">
</picture>

## 主な機能

| 機能 | できること |
| --- | --- |
| **ネイティブ UI** | [NSH](https://github.com/longbridge/nsh) を通じて OS 標準のコントロールを使用。必要に応じて進捗表示を更新し、一括ダウンロード中の描画負荷を抑えます。 |
| **ライブラリ** | ログインすると「お気に入り」「後で見る」「視聴履歴」「フォロー中」から動画を選べます。投稿者のページやお気に入りフォルダのリンクにも対応しています。 |
| **一括ダウンロード** | 複数のリンクや番号を 1 行に 1 件ずつ貼り付けたり、ライブラリでページをまたいで選択したりできます。画質とコーデック（AVC、HEVC、AV1）は全話一括でも各話ごとでも設定できます。 |
| **未取得分を選択** | ダウンロード履歴と保存先を照合し、新しい話とファイルが見つからない話をまとめて選択できます。再ダウンロード時には元のファイルを残します。 |
| **転送とキュー** | 中断した位置から再開でき、全体と 1 件ごとに速度制限を設定できます。グループや選択した項目を一括で一時停止・再開・再試行・削除したり、待機中の項目をキューの先頭に移動したりできます。 |
| **ダウンロード履歴** | 履歴はページ単位で読み込み、検索は全件が対象です。「設定 → 一般」で完了通知を有効にすると、同じタイミングで完了した項目をまとめて通知します。 |
| **映像・音声と関連ファイル** | DASH と DURL に対応。音声のみの保存、MP4 へのサムネイル埋め込み、SRT 字幕や XML・ASS 弾幕の保存が可能です。分岐のある動画もオフラインで楽しめます。 |
| **ファイル整理** | 作品ごとのフォルダやファイル名を自由に設定できます。話数は総話数に合わせて桁を揃え、同名ファイルには連番を付けます。NFO は動画と一緒に、または単独で保存できます。 |
| **ツール** | メディア情報の確認、音声抽出、映像と音声の分離・結合、MP4 と MKV へのコンテナ変換、BV 番号と AV 番号の相互変換をオフラインで行えます。 |
| **プロキシ** | 「設定 → 転送」でシステム設定、直接接続、手動設定を選べます。HTTP、HTTPS、SOCKS5、SOCKS5H に対応し、保存前に接続を確認できます。 |
| **外観と言語** | 各 OS に合わせた操作画面で、ライト・ダーク・システム設定から外観を選べます。簡体字中国語、繁体字中国語、英語、日本語をいつでも切り替えられます。 |
| **ツールと更新機能** | FFmpeg と ffprobe を同梱。アップデートの署名を検証し、差分があれば優先してダウンロードします。アプリ終了時にインストールできます。 |

<a name="gallery"></a>

## 画面紹介

macOS 上で動作する画面です。作品名やアカウント、進捗はサンプルデータです。画像を選ぶと原寸で表示できます。

<table>
  <tr>
    <td width="50%" align="center"><strong>新規ダウンロード · 全話の画質とコーデック</strong><br>
      <a href="docs/images/ja/episodes-light.png"><img src="docs/images/ja/episodes-light.png" width="100%" alt="新規ダウンロード · 全話の画質とコーデック"></a>
    </td>
    <td width="50%" align="center"><strong>一括選択 · 複数の動画をまとめて設定</strong><br>
      <a href="docs/images/ja/selection-dark.png"><img src="docs/images/ja/selection-dark.png" width="100%" alt="一括選択 · 複数の動画をまとめて設定"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>お気に入り · 作成・保存したフォルダ</strong><br>
      <a href="docs/images/ja/favorites-light.png"><img src="docs/images/ja/favorites-light.png" width="100%" alt="お気に入り · 作成・保存したフォルダ"></a>
    </td>
    <td width="50%" align="center"><strong>視聴履歴 · 再生位置を確認</strong><br>
      <a href="docs/images/ja/history-dark.png"><img src="docs/images/ja/history-dark.png" width="100%" alt="視聴履歴 · 再生位置を確認"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>後で見る · ページ内の動画を選択</strong><br>
      <a href="docs/images/ja/later-light.png"><img src="docs/images/ja/later-light.png" width="100%" alt="後で見る · ページ内の動画を選択"></a>
    </td>
    <td width="50%" align="center"><strong>フォロー中 · 配信中のエピソード</strong><br>
      <a href="docs/images/ja/anime-dark.png"><img src="docs/images/ja/anime-dark.png" width="100%" alt="フォロー中 · 配信中のエピソード"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>ファイル名 · 投稿者とシリーズ別に整理</strong><br>
      <a href="docs/images/ja/naming-light.png"><img src="docs/images/ja/naming-light.png" width="100%" alt="ファイル名 · 投稿者とシリーズ別に整理"></a>
    </td>
    <td width="50%" align="center"><strong>ツール · ローカルの映像と音声を結合</strong><br>
      <a href="docs/images/ja/toolbox-dark.png"><img src="docs/images/ja/toolbox-dark.png" width="100%" alt="ツール · ローカルの映像と音声を結合"></a>
    </td>
  </tr>
</table>

<details>
<summary><strong>ほかの画面を見る · 投稿動画、ログイン、設定、ツール、更新、インタラクティブ動画</strong></summary>

<table>
  <tr>
    <td width="50%" align="center"><strong>投稿者別の動画一覧</strong><br>
      <a href="docs/images/ja/space-light.png"><img src="docs/images/ja/space-light.png" width="100%" alt="投稿者別の動画一覧"></a>
    </td>
    <td width="50%" align="center"><strong>Bilibili アカウント · QR コードと Cookie</strong><br>
      <a href="docs/images/ja/account-light.png"><img src="docs/images/ja/account-light.png" width="100%" alt="Bilibili アカウント · QR コードと Cookie"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>ダウンロード設定 · 画質と保存内容</strong><br>
      <a href="docs/images/ja/defaults-dark.png"><img src="docs/images/ja/defaults-dark.png" width="100%" alt="ダウンロード設定 · 画質と保存内容"></a>
    </td>
    <td width="50%" align="center"><strong>転送 · プロキシ、接続数と速度制限</strong><br>
      <a href="docs/images/ja/network-light.png"><img src="docs/images/ja/network-light.png" width="100%" alt="転送 · プロキシ、接続数と速度制限"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>一般 · 外観、言語、保存先</strong><br>
      <a href="docs/images/ja/general-light.png"><img src="docs/images/ja/general-light.png" width="100%" alt="一般 · 外観、言語、保存先"></a>
    </td>
    <td width="50%" align="center"><strong>アップデート · リリースノート</strong><br>
      <a href="docs/images/ja/update-dark.png"><img src="docs/images/ja/update-dark.png" width="100%" alt="アップデート · リリースノート"></a>
    </td>
  </tr>
</table>

<p align="center"><strong>インタラクティブ動画 · ブラウザでオフライン再生して分岐を選択</strong><br>
  <a href="docs/images/ja/player-dark.png"><img src="docs/images/ja/player-dark.png" width="84%" alt="インタラクティブ動画 · ブラウザでオフライン再生して分岐を選択"></a>
</p>

<sub>更新画面は v0.7.1 で導入したダイアログのプレビューです。インストール後、次の更新が見つかるとウィンドウの中央に表示されます。オフライン再生にはオリジナルのサンプル動画を使用しています。</sub>

</details>

<a name="installation"></a>

## ダウンロードとインストール

OS とプロセッサに合うファイルを[最新リリース](https://github.com/hinextxx/downkyi/releases/latest)から 1 つ選んでください。FFmpeg を別途インストールする必要はありません。

| 環境 | ダウンロード | インストール方法 |
| --- | --- | --- |
| macOS 14+ · Apple Silicon | [DMG · ARM64](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-arm64.dmg) | DMG を開き、DownKyi を「アプリケーション」にドラッグしてからディスクイメージを取り出します。 |
| macOS 14+ · Intel | [DMG · x86_64](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-x86_64.dmg) | DMG を開き、DownKyi を「アプリケーション」にドラッグします。 |
| Windows · x64 | [ZIP](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-windows-x86_64.zip) | ZIP 全体を展開し、フォルダ構成を変えずに `DownKyi.exe` を実行します。 |
| Linux · x64 | [TAR.GZ](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-linux-x86_64.tar.gz) | Ubuntu 24.04 デスクトップで展開し、`./DownKyi/DownKyi` を実行します。GTK 4 が必要です。 |

> [!IMPORTANT]
> macOS 版はアドホック署名のみで、Apple の公証を受けていません。Windows 版は未署名です。初回起動時に OS が実行をブロックする場合があります。同じリリースの `SHA256SUMS` でファイルを検証できます。

## 使い方

1. 「新規ダウンロード」に動画・シリーズ・講座のリンク、または BV 番号・av 番号を入力し、「解析」を押します。リンクをコピー済みの場合は「貼り付けて解析」を使えます。
2. 保存する話とファイルを選びます。「全話」で画質とコーデックをまとめて設定し、必要に応じて各話の設定を変更します。
3. 「ダウンロードに追加」を押します。「ダウンロード」画面で `⌘F`（Windows と Linux では `Ctrl+F`）を押すと検索できます。完了した項目の「表示」を押すと、ファイルマネージャーで保存したファイルが選択されます。

プロキシ設定は保存後、Bilibili へのログイン、リンクの解析、新規ダウンロードに適用されます。`http://127.0.0.1:7890` のようにポート番号を指定してください。認証には対応していません。実行中のダウンロードには一時停止して再開すると反映されます。アプリの更新は NSH が別途管理します。

**ライブラリからまとめて保存するには**　「Bilibili アカウント」でログインし、一覧から動画を選んで「エピソードと画質を選択」を押します。絞り込みと全選択の対象は現在のページです。ページを移っても選択は残り、一覧やアカウントを切り替えると解除されます。視聴履歴から 1 件だけ選ぶと、前回視聴したパートやエピソードが優先的に選択されます。

### ファイル整理とメディア処理

「設定 → ファイル名」に `{author}/{title}/{index} {episode}` と入力すると、`Nature/Planet Earth/01 Islands.mp4` という例が表示されます。保存後の新しいタスクに適用されます。空欄の場合、全 8 話なら `1`、全 15 話なら `01` から始まる従来の規則を使います。ライブラリ用の情報を保存するには「NFO メタデータ」を選びます。

「ツール」で操作とローカルファイルを選びます。分離・結合・コンテナ変換では元ファイルとコーデックを維持します。MP4 に対応しないコーデックの場合は MKV をお試しください。

不具合を調べるときは「設定 → 一般」で診断ログを出力できます。ローカルの JSON にはバージョン、動作環境、転送設定、タスク件数、今回の起動中の直近 200 件までのイベントのみを記録します。共有前に内容を確認してください。

### 自動アップデート

「設定 → 一般 → DownKyi について → アップデートを確認…」から確認できます。初期設定では起動時に自動で確認します。ダウンロードや結合の途中なら、処理が完了または一時停止するまで待ちます。次回から自動でダウンロードしてインストールするには、更新画面のチェックボックスをオンにします。

v0.3.0 以降はアプリ内で更新できます。直前のバージョンからは差分を優先し、利用できない場合は完全版を取得します。終了時のインストールを選ぶと、次の起動から新しいバージョンになります。アプリ一式は書き込み可能な場所に置いてください。v0.3.0 より前のバージョンをお使いの場合は、まず最新版を手動でインストールしてください。

## よくある質問

<details>
<summary>希望する画質を選べないのはなぜですか？</summary>

選べる画質、音声トラック、字幕は動画やアカウントの権限によって異なります。「全話」には選択中の全エピソードに共通する項目だけが表示されます。個別に設定するか、「設定 → 一般」で画質の自動切り替えを有効にしてください。

</details>

<details>
<summary>ダウンロードの既定値や速度制限はどこで設定できますか？</summary>

「設定 → ダウンロード設定」に保存した画質、コーデック、音質、関連ファイルの設定は、次にリンクを解析するときに適用されます。「設定 → 転送」で全体と 1 件ごとの速度制限を KiB/s 単位で指定できます。`0` は無制限です。保存後、転送中の動画と音声にもすぐに反映されます。

</details>

<details>
<summary>スマートフォンで承認したのにログインできず、コールバックのエラーが出ます。</summary>

v0.6.0 以前をお使いの場合は、v0.6.1 以降に更新して QR コードを再発行してください。ゲームサイトへの一部のコールバックでログインに失敗する問題は v0.6.1 で修正されました。解決しない場合はバージョンとエラーの文面をお知らせください。QR コード、コールバック URL、Cookie は共有しないでください。

</details>

<details>
<summary>再起動後にもう一度ログインを求められます。</summary>

OS の資格情報ストアが利用できないと、ログインはアプリを終了するまでしか有効になりません。ストアのロックを解除し、Linux では Secret Service が動作していることを確認してください。「Bilibili アカウント」から保存済みのログイン情報を確認し、必要に応じて再ログインします。

</details>

<details>
<summary>インタラクティブ動画をオフラインで見るには？</summary>

作品フォルダの `index.html` をブラウザで開きます。同じ場所にある `videos` フォルダは移動しないでください。複数の分岐に共通する映像は一度だけ保存されます。ブラウザで再生できない場合は、ダウンロード時に AVC を選んでください。

</details>

ダウンロードして保存する権利のあるコンテンツに限ってご利用ください。

## 使用技術とデータの保存先

ダウンロード処理は Rust、UI は [NSH](https://github.com/longbridge/nsh) と [shadcn-nsh](https://github.com/aningdev/shadcn-nsh) で実装しています。タスクと設定は端末内の組み込みデータベース [Turso](https://github.com/tursodatabase/turso) に保存します。ログイン情報は macOS のキーチェーン、Windows 資格情報マネージャー、Linux の Secret Service で管理します。

## ソースから実行する

macOS では Xcode Command Line Tools、Rust 2024 エディションに対応した安定版ツールチェーン、[NSH 0.12.0](https://github.com/longbridge/nsh/releases/tag/v0.12.0) を用意してください。

```sh
git clone \
  https://github.com/hinextxx/downkyi.git
cd downkyi
./scripts/dev check
./scripts/build-ffmpeg
./scripts/dev run
```

作業ディレクトリ、UI テスト、ビルド、リリースの手順は[開発ガイド](docs/development.md)（中国語）をご覧ください。[不具合の報告](https://github.com/hinextxx/downkyi/issues)には OS のバージョンと再現手順を添え、個人用のパスや Cookie、ログイン情報は伏せてください。

## Star History

[![Star History](https://api.star-history.com/chart?repos=hinextxx/downkyi&type=date)](https://star-history.com/#hinextxx/downkyi&type=date)

## 謝辞とライセンス

哔哩下载姬、[DownKyiCore](https://github.com/crazysmile-PhD/downkyicore) とその貢献者の皆さまに感謝します。DownKyi Native は Rust と NSH で書き直したアプリです。通信処理とダウンロードの挙動は[こちらの上流版](https://github.com/crazysmile-PhD/downkyicore/commit/b89d4a21fac7c489c902253c9d46a81829190683)を参考にし、オフライン用のインタラクティブ動画プレーヤーは同プロジェクトを基に改変しました。

[GPL-3.0-only](LICENSE) で公開しています。依存ライブラリ、メディアツール、上流プロジェクトの表記は[サードパーティに関する通知](THIRD-PARTY-NOTICES.md)をご覧ください。
