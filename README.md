# rsm-character-counter
<img src="assets/icon.png" height="200"><br>
文章作成を強力にサポートする高機能な文字数カウンターソフトウェアです。クリップボードの情報を取得し、コピーしたテキストを自動で表示・カウントする機能に特化しています。

本ソフトウェアは、Electron製の [CharacterCounter](https://github.com/eldomk/CharacterCounter) を **Rust** と **[Slint](https://slint.dev)** で作り直したものです。機能やボタンの配置はそのままに、より軽量で高速に動作するようになりました。デザインは **Material 3 Expressive** に準拠したものに刷新しています。

**主な機能:**

- **詳細なリアルタイムカウント:** 文字数（空白・改行の有無）、行数、英単語数、バイト数（UTF-8 / UTF-16 / Shift-JIS / EUC-JP / JIS）、原稿用紙の枚数をリアルタイムで表示します。
- **クリップボードの自動取得:** コピーしたテキストを自動で取得し、すぐにカウントします。
- **柔軟なテキスト編集:** 外部テキストファイル（.txt）の読み込みと書き出しに対応。テキストのコピーやクリアもワンボタンで実行できます。間違えて消してしまっても、Ctrl+Z（元に戻す）と Ctrl+Y / Ctrl+Shift+Z（やり直し）で戻せます。
- **便利な表示機能:** 「常に手前に表示」機能を使えば、他のウィンドウを操作しながらでも文字数を確認できます。
- **コンパクトモード:** 文字数のみを表示させたいときに、画面占有を減らすコンパクトモードが使用できます。Hyprland では、ウィンドウを自動でフローティングにして小さく表示します。
- **テーマ切り替え:** ライト・ダーク・システム設定に合わせる、の3つから選べます。
- **日本語・英語に対応:** システムの言語が日本語なら日本語、それ以外なら英語で表示します。「ツール」メニューから手動で切り替えることもできます。
- **ウィンドウの角:** 「ツール」メニューの「ウィンドウの角を丸める」で、角を丸くするか四角にするかを選べます（初期設定は丸）。最大化中は常に四角になります（Windows 10 と macOS では切り替えられません）。

ライター、開発者、学生など、文字数を正確に把握する必要があるすべての方の作業を効率化します。

**Electron版からの変更点**
- Rust + Slint で作り直し、起動の速さとメモリ使用量を改善しました。
- テーマを Material 3 Expressive 準拠に変更しました。
- テキストボックスの操作に「元に戻す」「やり直し」を追加しました。
- Hyprland でのコンパクトモードと、ウィンドウの正しい動作に対応しました。

**対応環境と機能**

対応 OS は、Windows 10 以降（x64）、macOS 11 以降（Apple シリコン搭載の Mac）、Linux（x86_64、Ubuntu 20.04 / Debian 11 相当以降）です。Linux は Wayland セッションでの対応状況です。

🟢 対応　🟡 制限あり　🔴 非対応

| 機能 | Windows 10〜 | macOS 11〜 | Linux（GNOME） | Linux（KDE Plasma） | Linux（Hyprland） |
| :-- | :-: | :-: | :-: | :-: | :-: |
| 文字数カウント・ファイルの読み書き・元に戻す / やり直し | 🟢 | 🟢 | 🟢 | 🟢 | 🟢 |
| クリップボードの自動取得 | 🟢 | 🟢 | 🟡 ¹ | 🟢 ² | 🟢 ² |
| 常に手前に表示 | 🟢 | 🟢 | 🔴 ³ | 🟢 | 🟢 ⁴ |
| コンパクトモード | 🟢 | 🟢 | 🟡 ⁵ | 🟢 | 🟢 ⁶ |
| ウィンドウの角を丸める | 🟡 ⁷ | 🔴 ⁸ | 🟢 | 🟢 | 🟢 |
| ライト / ダークテーマ・日本語 / 英語 | 🟢 | 🟢 | 🟢 | 🟢 | 🟢 |
| 自動アップデート | 🟢 ⁹ | 🟢 ¹⁰ | 🟢 ¹¹ | 🟢 ¹¹ | 🟢 ¹¹ |

1. ウィンドウがフォーカスされている間だけ取得します（GNOME の仕様）。他のアプリでコピーした後は、本ソフトウェアのウィンドウをクリックすると取り込まれます。
2. `wl-paste`（wl-clipboard）が必要です。
3. アプリから最前面に固定できないため、メニューバーの何もない部分を右クリックして開くウィンドウメニューの「常に手前に表示」を使ってください。
4. ウィンドウをフローティングにしてピン留めします（もしくはHyprland Plugins等を使用）。
5. 最前面には固定されません（³ のウィンドウメニューで固定できます）。
6. ウィンドウを自動でフローティングにして小さく表示します。
7. 角を丸くするのは Windows 11 だけです（Windows が角を丸めます）。Windows 10 では常に四角で、この項目はグレーアウトされます。
8. 常に macOS 標準の角丸のウィンドウで、四角には切り替えられません。
9. インストーラー版。
10. 「アプリケーション」フォルダなどに入れた場合。.dmg から直接開いた場合は、ダウンロードページをご案内します。
11. AppImage 版。

X11 セッションのクリップボードの自動取得には `xclip` が必要です。

**ビルド方法**

[Rust](https://www.rust-lang.org/tools/install) をインストールしたうえで、次のコマンドを実行してください。

```bash
cargo build --release
```

`target/release/rsm-character-counter` が生成されます。

配布用のパッケージ（Windows のインストーラー / Linux の AppImage）は、[cargo-packager](https://github.com/crabnebula-dev/cargo-packager) で作成できます。

```bash
cargo install cargo-packager --locked
```

```bash
cargo packager --release -f nsis
```

```bash
cargo packager --release -f appimage
```

古いディストリビューションでも動く AppImage を作る場合は、[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) と [Zig](https://ziglang.org) を使って glibc 2.31 向けにビルドしてから、パッケージにまとめます（Ubuntu 20.04 / Debian 11 相当以降で動作します）。

```bash
cargo install cargo-zigbuild --locked
```

```bash
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.31
```

```bash
NO_STRIP=true cargo packager --release --target x86_64-unknown-linux-gnu -f appimage
```

macOS 用のディスクイメージ（.dmg、中身は .app）は、Mac 上で次のスクリプトで作成します。.app を作り、アドホック署名（Apple Developer ID を使わない署名）を付けてから、「アプリケーション」フォルダへドラッグする案内の付いた .dmg にまとめます。ウィンドウの配置に Finder を使うため、初回は「ターミナルが Finder を制御しようとしています」と確認が出るので、許可してください。メニューバーなどに表示されるアプリ名は、.app にしたときに言語に合わせて「RSM文字数カウンター」/「RSM Character Counter」になります（`cargo run` で起動したときは実行ファイル名で表示されます）。

```bash
sh packaging/macos/make-dmg.sh
```

`target/packages` に出力されます。Windows のインストーラーは Windows 上で、AppImage は Linux 上で、.dmg は Mac 上でビルドしてください。

Linux から Windows のインストーラーを作る場合は、[cargo-xwin](https://github.com/rust-cross/cargo-xwin)（MSVC のライブラリを取得します。使用時に Microsoft のライセンスへ同意したものとみなされます）と、Wine で動かす Windows 版 NSIS（`~/.local/share/nsis-3.09` に展開）を使います。

```bash
rustup target add x86_64-pc-windows-msvc
```

```bash
cargo install cargo-xwin --locked
```

```bash
cargo xwin build --release --target x86_64-pc-windows-msvc
```

```bash
PATH="$PWD/packaging/windows/bin:$PATH" cargo packager --release --target x86_64-pc-windows-msvc -f nsis
```

### 自動アップデート用のリリースの作り方

アプリは起動時に GitHub のリリース（プレリリースを含む）から新しいバージョンを探し、そのリリースの `latest.json` に書かれたインストーラー（Windows）、AppImage（Linux）、.app をまとめた `.app.tar.gz`（macOS）をダウンロードして入れ替えます。改ざんされたファイルを入れないように、ファイルには署名を付け、アプリに埋め込んだ公開鍵で確認します。

1. 署名用の鍵を作ります（最初の一回だけ）。秘密鍵はリポジトリの外に置き、必ずバックアップしてください。秘密鍵をなくすと、それ以降のバージョンを自動アップデートで配れなくなります。

   ```bash
   cargo packager signer generate --path ~/.config/rsm-character-counter-signing/updater.key
   ```

   生成された公開鍵（`updater.key.pub`）の中身を `packaging/updater.pub` に書いてコミットします。このファイルが空のビルドは自動アップデートを行わず、ダウンロードページの案内だけを出します。

2. `Cargo.toml` のバージョンを上げてから、秘密鍵を環境変数に入れて、上記の手順で各パッケージを作ります（Linux で Windows と Linux、Mac で macOS）。それぞれの隣に `.sig` ファイルができます。Mac では `make-dmg.sh` が .dmg と一緒に `rsm-character-counter_<バージョン>_aarch64.app.tar.gz`（Intel Mac では `x86_64`）と、その `.sig` を作ります。

   ```bash
   export CARGO_PACKAGER_SIGN_PRIVATE_KEY="$(cat ~/.config/rsm-character-counter-signing/updater.key)"
   ```

   ```bash
   export CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD="（鍵のパスワード）"
   ```

3. Mac で作った `.app.tar.gz` と `.sig` を Linux 側の `target/packages` にコピーしてから、`latest.json` を作ります。`.app.tar.gz` がない場合、macOS 版は自動アップデートの対象から外れ、ダウンロードページの案内になります。

   ```bash
   sh packaging/make-latest-json.sh
   ```

4. GitHub に `v<バージョン>`（例: `v2.0.1`）のタグでリリースを作り、インストーラー、AppImage、.dmg、`.app.tar.gz`、`latest.json` を添付します（`.sig` は不要です。中身は `latest.json` に入っています）。`latest.json` はリリースごとに必要です。

**注意事項**
- Linuxで使用する場合は、クリップボードの自動取得機能を正常に動作させるために、'wl-paste' (Wayland) または 'xclip' (X11) が必要です。これらのライブラリがなくてもアプリケーションは基本的な機能を利用できますが、クリップボードの自動取得が正しく機能しない可能性があります。お使いのディストリビューションのパッケージマネージャを使用してインストールしてください。
例(Debian/Ubuntuなど): `sudo apt install wl-clipboard` または `sudo apt install xclip`
- Linux環境、特にWaylandセッションでは、OSの厳格なセキュリティ仕様により、'wl-paste' (Wayland)ライブラリをインストールしたとしても、クリップボードの自動取得機能が正常に動作しない場合があります。これは製品の不具合ではなく、環境に起因する制約となりますので、あらかじめご了承ください。
- **GNOME（Wayland）では、クリップボードの自動取得はウィンドウがフォーカスされている間だけ動作します。** GNOME はセキュリティ上の仕様で、フォーカスされていないアプリにクリップボードを読ませないためです。他のアプリでコピーした後は、本ソフトウェアのウィンドウをクリックするなどしてフォーカスを戻すと、その時点のクリップボードが取り込まれます（コンパクトモードでも同様です）。'wl-paste' などのライブラリは不要です。このため GNOME では、ツールバーの自動取得ボタンがオンのとき、黄色の警告表示（「!」付き）になります。
- Waylandセッションでは、アプリ側から「常に手前に表示」を指定する標準の仕組みがないため、デスクトップ環境ごとに対応しています。
  - KDE Plasma: KWin に指示して最前面に固定します。
  - Hyprland: ウィンドウをフローティングにしてピン留めします（ピン留め中はすべてのワークスペースに表示されます）。解除するとタイル配置に戻ります。
  - GNOME: アプリから最前面に固定する方法がないため、ツールバーのボタンとメニューの項目は無効になっています。代わりに、メニューバーの何もない部分を右クリックするか Alt+スペースで開くウィンドウメニューから、「常に手前に表示」を選んでください。
- 新しいバージョンがあると、起動時にお知らせします。Windows のインストーラー版、Linux の AppImage、「アプリケーション」フォルダなどに入れた macOS 版では、「今すぐ更新」を押すとダウンロードとインストールを行い、アプリを再起動します（v2.0.1 から。v2.0.0 からは一度だけ手動で入れ替えてください）。それ以外の場合は、ダウンロードページをご案内します。「後で」を選んだ場合は、メニューバー右上（ウィンドウのボタンの左）に黄色の更新ボタンが表示され、そこからいつでも更新できます。
- macOS 版は Apple の公証を受けていないため、初めて開くときに「開けません」と表示されます。その場合は、.dmg からアプリを「アプリケーション」フォルダにドラッグしてから一度開こうとし、表示を閉じたあと、「システム設定」→「プライバシーとセキュリティ」の下の方にある「このまま開く」を押してください。次回からは普通に開けます。
- 本ソフトウェアは、業務でお使いいただくこと（商用利用）を含め、無料で自由にご利用いただけます。
- 本ソフトウェアは **GNU Affero General Public License v3 (AGPL-3.0 license)**
  に基づいており、このライセンスの範囲内でソースコードの改変やフォークを自由に行っていただけます。ご利用の際は、必ずライセンスの条項を遵守してください。
- 本ソフトウェア（および、それを改変したもの）を再配布する場合は、有料・無料を問わず、AGPL-3.0 に従ってソースコードを公開し、受け取った方にも同じライセンスでの利用・再配布を認める必要があります。改変したものをネットワーク経由で利用させる場合も、その利用者にソースコードを提供する必要があります。
- 公式版は本リポジトリの [Releases](https://github.com/eldomk/rsm-character-counter/releases) から無料で配布しています。これ以外の場所で有料で販売されているものは公式版ではありません。
- 「文字数カウンター」の名称とアプリアイコンは、公式版を示すものです。改変版やフォークを配布する場合は、公式版と誤認されないよう、別の名称とアイコンを使用してください。
- アイコンの一部には [Material Symbols](https://github.com/google/material-design-icons)（Apache License 2.0）と [Lucide](https://lucide.dev)（ISC License）を使用しています。
