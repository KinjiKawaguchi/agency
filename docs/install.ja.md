# ノードのインストール

この文書では、Agency のノードを Mac か Linux のマシンにソースから、またはリリースビルドからインストールし、launchd の LaunchAgent か systemd のユニットとして動かし、最初の端末を追加するまでを説明します。
続いて、そのノードを Cloudflare Access の背後に置き、ほかのマシンから使えるようにする方法を説明します。
対象は macOS（launchd）と Linux（systemd）で、手順が違う箇所にはどちらの手順かを書いています。

英語版は [install.md](install.md) で、節の構成は同じです。
内容が食い違うときは英語版が正です。

例ではアカウント `alice`、組織 `acme`、チーム `app`、ホスト名 `agency.example.com` を使います。
実際には自分の名前に置き換えてください。
ID に使えるのは英小文字、数字、ハイフンです（`[a-z0-9][a-z0-9-]{0,39}`）。

## 必要なもの

- macOS（Apple シリコンでも Intel でもかまいません）、または glibc 2.34 以降の Linux（x86_64 か arm64）。ノードをサービスとして動かすには systemd も要ります。
- macOS では Xcode Command Line Tools。`xcode-select --install` で入ります。Linux では C コンパイラ、`curl`、`ca-certificates` パッケージ（ノードは通信先の証明書を、システムが信頼するルート証明書で確かめます）。たとえば `sudo apt install build-essential curl ca-certificates` で入ります。
- Rust の stable 版、1.89 以降。[rustup](https://rustup.rs) で入れ、`rustc --version` で確かめます。
- Web クライアントのビルドに使う Node.js 24 と npm。`node --version` で確かめます。
- チームのハーネスと、ハーネスが使うツール（[チームランタイム](#チームランタイム)を参照）。

リポジトリ、データディレクトリ、チームの状態ディレクトリは、`~/Documents`、`~/Desktop`、`~/Downloads` の外に置いてください。
macOS は、フルディスクアクセスを与えていない launchd の LaunchAgent にこれらのフォルダを読ませません。

## ソースからのビルド

先に Web クライアントをビルドします。
ノードはビルド時に Web クライアントを取り込むためです。

```sh
git clone <このリポジトリの URL> ~/src/agency
cd ~/src/agency/web
npm ci
npm run build
cd ..
cargo build --release -p agency-node
```

できたバイナリは、再ビルドや `cargo clean` の影響を受けない場所に置きます。Cargo はバイナリを、リポジトリの `target/release/` に、`CARGO_TARGET_DIR` を設定しているときは `$CARGO_TARGET_DIR/release/` に作ります。
いったん別名でコピーしてから名前を変えるのは、動いているノードのバイナリをその場で書き換えないためです。

```sh
mkdir -p ~/.local/bin
cp target/release/agency ~/.local/bin/agency.new && mv ~/.local/bin/agency.new ~/.local/bin/agency
~/.local/bin/agency --help
```

以下ではこれを `agency` と書きます。
`~/.local/bin` を `PATH` に入れるか、フルパスで実行してください。
`agency` は `--dir` を指定しないと `$AGENCY_DIR` に、それも未設定なら `~/.agency` にデータを置きます。

### リリースビルド

ソースからビルドする代わりに、リリースビルドを使えます。リリースごとに、macOS 用（Apple シリコンの `arm64` と Intel の `x86_64`）と Linux 用（`x86_64` と `arm64`）があります（`uname -m` は、`x86_64` か、Linux の arm64 では `aarch64` を表示します）。Linux のビルドには glibc 2.34 以降が必要です。Debian 12 以降と Ubuntu 22.04 以降なら Debian パッケージを入れられます。リリースの作り方は [releasing.md](releasing.md) にあります。

#### Debian パッケージ（Linux）

Debian とその派生ディストリビューションでは、まず使っているアーキテクチャ向けのパッケージを入れます。`agency` は `/usr/bin/agency` に、この文書とライセンスは `/usr/share/doc/agency/` に入ります。システムサービスは入らず、アカウントも作りません。

1. リリースから `.deb` とその `.sha256` をダウンロードします。GitHub CLI なら `gh release download <タグ> --repo <このリポジトリ> --pattern 'agency_*_<arch>.deb*'` です。`<arch>` は `amd64` か `arm64` です。
2. 確かめてインストールします。

```sh
sha256sum -c agency_*.deb.sha256
sudo apt install ./agency_*.deb
agency --version
```

次に、[systemd で動かす](#systemd-で動かすlinux)の手順で systemd の個人用ユニットを作ります。そのときは `/usr/share/doc/agency/systemd-unit.sh` を使い、`--agency /usr/bin/agency` を指定してください。
新しいダウンロード済みパッケージに `sudo apt install ./agency_*.deb` を実行すると、その場でアップグレードできます。`sudo apt remove agency` を実行しても、`~/.agency` と systemd の個人用ユニットは残ります。

#### tarball（macOS または Linux）

1. お使いのマシンに合った tarball とその `.sha256` を、リリースからダウンロードします。GitHub CLI なら `gh release download <タグ> --repo <このリポジトリ> --pattern 'agency-*-<os>-<arch>.tar.gz*'` です。`<os>` は `macos` か `linux` です。
2. 確かめて展開し、前の節と同じ方法でバイナリを置きます。

```sh
shasum -a 256 -c agency-*.tar.gz.sha256   # Linux では sha256sum -c
tar xzf agency-*.tar.gz
mkdir -p ~/.local/bin
cp agency-*/agency ~/.local/bin/agency.new && mv ~/.local/bin/agency.new ~/.local/bin/agency
```

tarball には、ノードをサービスとして動かすスクリプト（macOS では `launchd-plist.sh` と `deploy-macos.sh`、Linux では `systemd-unit.sh`。[launchd で動かす](#launchd-で動かす)と[systemd で動かす](#systemd-で動かすlinux)を参照）、この文書、ライセンスも入っています。バイナリには Web クライアントがすでに入っています。

macOS のビルドは、署名も公証もしていません。ブラウザでダウンロードしたファイルは macOS が隔離し、そのままでは開けません。`xattr -d com.apple.quarantine ~/.local/bin/agency` で印を外してください（`gh release download` と `curl` では印は付きません）。

## ローカル専用のノード

ローカル専用のノードは、1 台のマシンの中だけで動きます。
待ち受けるのは `127.0.0.1` だけなので、Web クライアントはそのマシンでしか開けず、ノードもそのマシンからのリクエストしか受け付けません。
ほかのノードとは行き来がなく、トンネルも Cloudflare もプッシュ通知も使いません。

[ノードが保存するもの](data.md)（英語）に、ノードが書くすべてのファイル、その中身、保存期間、消し方、鍵、マシンの外に出るものをまとめています。
ノードが保存するものはすべてデータディレクトリの中に残ります。

### ノード、組織、チームを作る

```sh
agency init --account alice --label "Alice" \
  --url http://127.0.0.1:4400 --listen 127.0.0.1:4400 \
  --scrum "$(command -v scrum)"
agency org-create --org acme --label "Acme"
agency team-add --org acme --team app --label "App" --state-dir ~/teams/app
agency status
```

- `--url` は、ほかのノードがこのノードに届くときのアドレスです。ローカル専用のノードでは自分のループバックアドレスを指定し、ポートは `--listen` とそろえます。
- `--scrum` はハーネスのコマンドです。上の例のようにフルパスで指定するか、ノードが自分の `PATH` から探すコマンド名だけを指定します。
- `--state-dir` は、ハーネスがチームの状態を置くディレクトリです。相対パスを渡しても絶対パスで保存されます。
- `org-create` は、新しい組織のためのルートキーを作り、このノードをそのルートのノードにします。`--node` を付けない `team-add` は、このノードのアカウントを既定の回答者として、チームをこのノードで動かします。

`agency status` に、アカウント、`Org acme (Acme), version 2, root key`、`Team on this node: acme/app (owner alice) runs <scrum> runtime` が表示されれば成功です。`agency audit --org acme` は、組織のすべての版を古い順に、誰が署名し、何を変えたかとともに一覧します。

データディレクトリには、ノードのアカウント鍵である `account.key` ができています。
この鍵はノードの読み取り、参加のリクエスト、組織での最初の端末の追加に署名するので、このファイルを読める人は、あなたが読めるものを読めます。
組織のすべての版（メンバー、端末、チーム）に署名する組織のルートキーは、これとは別に `~/.config/agency/root-keys/` に置かれます（組織と鍵ごとに 1 ファイルで、ファイルの所有者だけが読めます）。読み出されるのは版に署名するときだけです。
どちらもこのマシンの外に持ち出さず、同期や共有をするフォルダにも置かないでください。
データディレクトリのバックアップには、組織のルートキーは入っていません。組織のルートキーがなくなると誰も組織を変更できなくなるので、別にバックアップしてください。`~/.config/agency/root-keys/` を、オフラインで暗号化された保管先（たとえば、この Mac の外に置く暗号化ディスクイメージ）にコピーします。`agency root-rotate` は新しい鍵を作って古い鍵を消すので、そのあとにもう一度コピーしてください。
組織のルートキーを分ける前に作った組織は、`agency root-rotate --org acme` で専用の鍵に移すまで、`account.key` を組織のルートキーとして使います。

組織のルートキーと一緒に組織を失わないよう、組織ごとにリカバリーキーを作ってください。`agency root-recovery --org acme` を実行すると、24 個の単語のリカバリーフレーズが、一度だけ表示されます。紙に書き取ってこの Mac から離れた場所に保管し、求められた 3 つの単語を入力し直してください。単語があれば、`agency root-recover --org acme` で、実行したノードで作る新しい組織のルートキーに組織を移せます。移るのは 72 時間後です（同じノードで `agency root-recover --org acme --finish` を実行します）。この 72 時間のあいだ、あなたの端末に通知が届き、`agency status` とノードのログにも表示されます。組織のルートキーで何かに署名すれば、組織のルートキーの回復は取り消されます（たとえば `agency root-cancel-recovery --org acme`）。単語を持つ人は誰でも組織のルートキーの回復を始められ、それを止められるのは、この 72 時間のあいだのあなたの対応だけです。

組織のルートキーがあなたの本人確認を求める場合、ノードはほかの人に頼まれたからといって署名しません。組織のメンバーの新しい端末、招待による参加、スマートフォンから承認した端末は、この Mac で `agency root-sign` を実行するまで待ちます。このコマンドは待っている変更をすべて表示し、それらを名指しした Touch ID の確認 1 回で、まとめて署名します。待っている変更は `agency status` とアプリのデスクに表示され、7 日間待った変更は破棄されます。

組織が複数あるときは、既定では組織ごとに別の単語になります。`agency root-recovery --org beta --same-words-as acme` を使うと、acme の単語を入力して、beta にも同じリカバリーキーを設定できます。1 組の単語で両方を回復できますが、その単語を手に入れた人は両方の組織のルートキーの回復を一度に始められます（どちらも 72 時間待ち、あなたに通知が届きます）。ほかの人の仕事を含む組織には、別の単語を使ってください。

Mac では、組織のルートキーをファイルではなくログインキーチェーンに置けます。`config.json` に `"rootKeys": "keychain"` を設定し、ノードを再起動してください。以後、組織のルートキーで署名するたびに Touch ID かログインパスワードを求められ、何に署名するかが表示されます。ほかのプログラムは、キーチェーンがあなたに尋ねない限り鍵を読めません。キーチェーンの鍵は外へコピーできないので、ノードはリカバリーキーを持つ組織のルートだけをキーチェーンに移します。先に `agency root-recovery --org acme` を実行し、次に `agency root-rotate --org acme` を実行してください。鍵を読むのはルートとして署名するコマンド（`root-sign`、`root-rotate`、`root-recovery`）だけで、そのたびに `agency` が鍵を使ってよいかをキーチェーンが尋ねます。「許可」と答え、「常に許可」は選ばないでください。実行ファイルの署名のされ方によっては、「常に許可」にすると、`agency` と差し替えられた実行ファイルが Touch ID なしで鍵を読めてしまうおそれがあります。最初の `root-sign` のあとと次の更新のあとに、キーチェーンが尋ねてくることを確かめ、尋ねてこない場合はノードの保守担当に伝えてください。また、自分で端末から始めていない組織のルートキーの Touch ID の確認は、拒否してください。Touch ID を求められる場面：組織のルートキーがまだ `account.key` のあいだは、`root-recovery` と `root-rotate` では求められません（ノードがそのまま署名するため）。新しい組織のルートキーを作るときも同じです。それ以後は、キーチェーンにある組織のルートキーで署名するたびに求められ、ふつうは最初の `agency root-sign` が 1 回目になります。組織のルートキーがすでにファイルにある組織（切り替える前の `org-create` や `root-rotate` で作られたもの）は、まだキーチェーンに移せません。キーチェーンの設定はファイルの保管場所を置き換えるためで、そうした組織は切り替える前にルートを交代させてください。組織のルートキーを分ける前に作った組織は `account.key` を組織のルートキーとしているので、切り替えたあとに `root-rotate` でキーチェーンに移せます。切り替える前に、保留中の変更を表示し、端末の承認がこの Mac を待っていると伝える版の iPhone アプリにしておいてください。

### launchd で動かす

LaunchAgent の定義ファイルは `scripts/launchd-plist.sh` で作ります。
LaunchAgent にはスクリプトを実行したシェルの `PATH` が渡るので、チームランタイムはターミナルと同じツールを見つけられます。
`scrum` とハーネスのツールが動くターミナルで実行してください。

この `PATH` は、スクリプトを実行した時点のシェルの値の写しです。チームランタイムが実行するコマンドは、すべてその `PATH` のどれかのディレクトリになければなりません。scrum のハーネスなら、`scrum` のほかに `node` と `gh` も必要です（そのターミナルで `command -v scrum node gh` を実行して確かめます）。あとから入れたり動かしたりしたツールや、スクリプトを実行したシェルが読み込まなかったファイルでターミナルの `PATH` を設定している場合、そのコマンドは LaunchAgent にありません。するとランタイムは `spawnSync gh ENOENT`（`ENOENT` は「見つからない」の意味）で失敗し、ノードは `a command the team runtime runs was not found` とログに書きます。そのときは、すべてが動くターミナルから、スクリプトを実行し直してください。

```sh
scripts/launchd-plist.sh --agency ~/.local/bin/agency --dir ~/.agency \
  --out ~/Library/LaunchAgents/local.agency.node.plist
plutil -lint ~/Library/LaunchAgents/local.agency.node.plist
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.agency.node.plist
```

LaunchAgent はログイン時に `agency serve` を起動し、止まったら起動し直します。
ノードのログは `~/.agency/logs/node.jsonl` です（[ログ](#ログ)を参照）。`~/.agency/logs/serve.log` には、LaunchAgent が受け取るもの（起動時の行とクラッシュ）が残ります。

| したいこと | コマンド |
|---|---|
| 動いているか確かめる | `launchctl print gui/$(id -u)/local.agency.node \| grep state` |
| 再起動する | `launchctl kickstart -k gui/$(id -u)/local.agency.node` |
| 次に読み込むまで止める | `launchctl bootout gui/$(id -u)/local.agency.node` |

ハーネスの置き場所を変えたときなど、`PATH` が変わったら、スクリプトを実行し直してから `bootout` と `bootstrap` をやり直します。

### systemd で動かす（Linux）

ユニットの定義ファイルは `scripts/systemd-unit.sh` で作ります（Debian パッケージでは `/usr/share/doc/agency/systemd-unit.sh`、リリースの tarball では `systemd-unit.sh` という名前で入っています）。
ユニットにはスクリプトを実行したシェルの `PATH` が渡るので、チームランタイムはターミナルと同じツールを見つけられます。systemd の `--user` のサービスには、そのままでは短い既定の `PATH` しか渡らないためです。
`scrum` とハーネスのツールが動くターミナルで実行してください。

`node` や `gh` のように、チームランタイムが実行するコマンドがすべてこの `PATH` にあることも、上の launchd の節と同じく必要です。

```sh
# Debian パッケージで入れたときは /usr/share/doc/agency/systemd-unit.sh と /usr/bin/agency を使います。
scripts/systemd-unit.sh --agency ~/.local/bin/agency --dir ~/.agency \
  --out ~/.config/systemd/user/agency-node.service
systemctl --user daemon-reload
systemctl --user enable --now agency-node
```

ユニットはログイン時に（次のとおり linger を有効にすれば、マシンの起動時に）`agency serve` を起動し、止まったら 10 秒後に起動し直します。
ノードのログは `~/.agency/logs/node.jsonl` です（[ログ](#ログ)を参照）。`~/.agency/logs/serve.log` には、ユニットが受け取るもの（起動時の行とクラッシュ）が残ります。systemd が起動と停止をいつ行ったかは、`journalctl --user -u agency-node` でわかります。

| したいこと | コマンド |
|---|---|
| 動いているか確かめる | `systemctl --user status agency-node` |
| 再起動する | `systemctl --user restart agency-node` |
| 次に起動するまで止める | `systemctl --user disable --now agency-node` |

ハーネスの置き場所を変えたときなど、`PATH` が変わったら、スクリプトを実行し直してから `systemctl --user daemon-reload` と `systemctl --user restart agency-node` を実行します。

systemd がサービスを動かすのは、ログインセッションがあるあいだだけです。マシンの起動時にノードを始め、ログアウトしても動かし続けるには、一度だけ linger を有効にします。

```sh
loginctl enable-linger "$USER"
loginctl show-user "$USER" --property=Linger
```

2 つ目のコマンドは `Linger=yes` を出力するはずです。有効でないと、最後のセッションからログアウトした時点でノードが止まります。
`systemctl --user` はログインセッション（ターミナルや SSH のログイン）で実行してください。`su` や `sudo -u` からでは自分のサービスに届かず、`Failed to connect to bus` と表示されます。

### 他のアカウントもログインするマシン

ノードは、直接のローカルのリクエスト（`127.0.0.1` や `localhost` から）をノードの管理者として受け入れます。自分だけがログインするマシンなら、それで問題ありません。他の人もログインするマシンでは、どのローカルアカウントも同じように `127.0.0.1` に届くので、ローカルのクライアントを受け入れないようにします。`~/.agency/config.json` の最上位に次を書いてノードを再起動するか、ノードを作るときに `agency init` に `--no-local-clients` を渡します。

```json
"localClients": false
```

こうすると、Client API と Web クライアントはすべてのローカルのリクエストを 403 で断ります（`/metrics` も含みます）。連合は同じポートで動き続けます。チームを置くだけのノードには、ローカルのクライアントは要りません。ホームノードから連合を通して届き、そのマシンの `agency` コマンド（`status`、`funding`、`metrics`）はデータディレクトリを直接読みます。チームのランタイムは Client API ではなく、標準入出力でノードとやりとりします。設定が有効なあいだ、`agency status` は `Local clients: refused` と表示します。

### 最初の端末としてブラウザを追加する

決定に署名するのは自分の端末で、ノードは署名しません。
最初の端末だけは、ノードのターミナルでノードのアカウント鍵を使って追加します。

1. ブラウザで `http://127.0.0.1:4400/` を開きます。アドレスは常にこれを使ってください。ブラウザにとって `http://localhost:4400/` は別のサイトなので、そちらには別の鍵ができてしまいます。
2. 「端末」を開き、「この端末を追加」を選びます。`8945-bea8-e6d8` のような照合コードが表示されます。
3. ターミナルで `agency device-add` を実行します。`Add "<名前>" with pairing code 8945-bea8-e6d8?` と聞かれるので、ブラウザのコードと 1 文字残らず一致するときだけ `y` と答えます。
4. ブラウザの画面に、端末を追加したと表示されます。

ターミナルからも決定したい（`agency decide` を使う）ときは、`agency device-add --cli` で CLI の端末を追加します。
ブラウザを追加したあとでこれを実行すると、CLI の端末は追加のリクエストとして登録されます。
ブラウザの「端末」でコードを見比べてから承認してください。

### 動作を確かめる

```sh
agency status
curl -s http://127.0.0.1:4400/api/me
curl -s -w ' %{http_code}\n' http://127.0.0.1:4400/api/orgs/acme/teams/app/view | tail -c 200
agency logs --since 10m
```

- `/api/me` には、アカウントと、チーム `app` を含む組織が `"location":"local"` 付きで出ます。
- チームのビューの末尾が `200` なら正常です。`503` のときは、応答の `error` にノードがチームランタイムを動かせなかった理由が書かれています（[トラブルシューティング](#トラブルシューティング)を参照）。
- ブラウザの「あなた宛てのリクエスト」に、チームが自分の判断を待っているものが並びます。1 件答えてから、「最近決めたもの」で「反映済み」になっていること、チームの側にも届いていることを確かめます。

チームランタイムだけを確かめるには、ノードと同じ形で呼び出します。

```sh
echo '{"runtime":"agency-runtime/1","org":"acme","team":"app","op":"describe"}' \
  | SCRUM_STATE_DIR=~/teams/app scrum runtime
```

JSON が 1 行出力され、その `result.runtimes` に `agency-runtime/1` が含まれていれば正常です。

## Cloudflare Access の背後に置いて外から使う

スマートフォンやほかのマシンからノードを使うとき、またはほかのノードから届くようにするときは、ノードを Cloudflare Tunnel と Cloudflare Access の背後に置きます。
ノードは引き続き `127.0.0.1` で待ち受け、同じマシンで動くトンネルがそこへつなぎます。
クライアントは Access にサインインし、ノードはリクエストのたびに Access のトークンを検証します。
ほかのノードは Access にサインインできないため、リクエストごとに自分の鍵で署名します。
そのため、連合のルートは Access を通さずに受け付けます。

### ノードのアドレスを変える

ほかのノードは、ノードの `url` を宛先にします。
組織定義には、各チームがどのノードで動いているかが記録されています。
公開ホスト名が決まったら、`~/.agency/config.json` の `url` を `"https://agency.example.com"` に変えてノードを再起動し、チームの置き場所を移します。
この操作は組織のルートキーを持つノードで行い、自分で作った組織ならこのノードがそれにあたります。

```sh
agency team-move --org acme --team app --node https://agency.example.com
```

移すまでのあいだも、ノードは動き続けてチームを提供します。
ほかのノードがチームを別の場所に探していることは、ログに出ます。
自分の端末からしか使わず、ほかのノードが届く必要のないノードなら、`url` はループバックのままでかまいません。

### Cloudflare Tunnel

1. `cloudflared` を入れます（macOS では `brew install cloudflared`。Linux では、お使いのディストリビューション向けの Cloudflare のパッケージです）。
2. Cloudflare Zero Trust でトンネルを作り、公開ホスト名 `agency.example.com` を追加して、そのサービスを `http://127.0.0.1:4400` にします。
3. トンネルについての Cloudflare の手順に従い、マシンの起動時に始まるサービスとして `cloudflared` を動かします。

トンネルを通ったリクエストには Cloudflare のヘッダーが付きます。
ノードはこのヘッダーを見て外からのリクエストとして扱い、`127.0.0.1` から届いていても Access のサインインを求めます。

### Access アプリケーション

Cloudflare Zero Trust で、`agency.example.com` のセルフホスト型 Access アプリケーションを追加します。
ポリシーでは自分だけを許可します（たとえば自分のメールアドレス）。
ノードの設定に使うので、次の二つを控えておきます。

- アプリケーションの Audience（AUD）タグ。16 進数 64 文字です。
- チームドメイン。`<チーム名>.cloudflareaccess.com` の形です。

### Access を通さないパス

次の三つのパスは、Access のサインインなしでノードに届く必要があります。
それぞれのパスについて、アクションが Bypass の Access アプリケーション（またはポリシー）を追加します。

- `agency.example.com/fed/*`：連合のルートです。ほかのノードは Access にサインインできないので、ノードは代わりに署名を検証します（[protocol.md](protocol.md) の「Federation routes」を参照）。
- `agency.example.com/.well-known/apple-app-site-association`：iPhone アプリのサインインのために、Apple のサーバーがサインインなしで取得します。下の `appId` を設定するときだけ必要です。
- `agency.example.com/app/redeem`：Apple のアプリが、サインインで受け取ったコードを Access のトークンに引き換えます。この時点のアプリは Access にサインインしていません（求めているのがそのトークンだからです）。ノードが受け付けるのは、サインインが作ったコードと、アプリだけが持つ検証値の組だけです。コードは 1 回しか使えず、1 分で切れ、クライアントのアドレスごとに 1 分あたり数回しか試せません。下の `appId` を設定するときだけ必要です。

これ以外のパスは Bypass にしないでください。
外から届いたリクエストのうち、ほかのパスへのものは、正しい Access トークンがなければノードが拒否します。

### access の設定

`~/.agency/config.json` に `access` を追加し、ノードを再起動します。

```json
"access": {
  "publicHost": "agency.example.com",
  "teamDomain": "acme.cloudflareaccess.com",
  "audience": "<16 進数 64 文字>",
  "ownerEmail": "alice@example.com"
}
```

- `ownerEmail` は、自分が Access にサインインするときのメールアドレスです。ノードが受け入れるのは、このアドレスと、ゲスト（このノードにつながる、ノードを持たないメンバー）のアドレスだけです。ほかのサインインは、Access のポリシーが通していても 403 になります。ノードの管理者として書き込める（決定する、端末を追加する）のは `ownerEmail` だけです。
- このノードがつなぐ、ノードを持たないメンバーが見て答えられるのは、このノードで動くチームのリクエストだけです。別のノードで動くチームのリクエストは、そのメンバーには表示されません。
- `access` を設定すると、ノードの Mac 上の `http://127.0.0.1:4400/` は読むためだけのものになります。決定や端末の追加は、その Mac の上でも Access にサインインして `https://agency.example.com/` から行います。同じ Mac のほかのプログラムが、あなたとして書き込めないようにするためです。
- iPhone アプリが Web ビューの外で Access にサインインできるようにするには、`"appId": "ABCDE12345.com.example.agency"`（`<チーム ID>.<バンドル ID>`）を追加し、上の二つ目の Bypass も設定します。`appId` だけでサインインできるのは、アプリのビルドの関連ドメインに入っているホスト名だけです。そのときアプリは、ノード自身のホスト名のユニバーサルリンクでサインインし、それを受け取れるのは、関連付けファイルが名指しするアプリだけです。自分でアプリをビルドするなら、ホスト名を `AGENCY_ASSOCIATED_HOST` に入れ、`allowSchemeSignIn` は無効のままにします。これが安全な方法です。関連ドメインを自分では決められないビルドのアプリを使うなら、ホスト名はその中にありません。その場合は、`access` の中の `appId` の隣に `"allowSchemeSignIn": true` を設定するか（既定は無効で、`appId` がなければ効きません）、アプリからはそのノードにサインインしないでください（ノードのアドレスのページはブラウザで使え、通知も届きます）。スキームのコールバックは、サインインを始めたアプリに届きます。それがどのアプリでも同じです。サインインする全端末の全アプリが信頼できる場合にだけ、有効にしてください。詳しくは [apple.md](apple.md) を参照してください。
- 新しいリクエスト、追加を待つ端末、拒否された決定を iPhone に通知するには、アプリの APNs キーを指定した `push` の設定を追加します。書き方は README にあります。タイトルやラベルを Apple に送りたくないときは、`push` に `"hideTitles": true` を加えます。
- ブラウザにも通知するには（Android、Windows、Linux、macOS の Chrome、Edge、Firefox、Mac の Safari、インストールしたアプリ。iPhone のブラウザは対象外で、iPhone には専用のアプリがあります）、`config.json` に `"webPush": {}` を加えて再起動します。ノードがデータディレクトリに自分の鍵（`web-push-vapid.key`。アカウント鍵と同じように人に見せないでください）を作り、**端末**の画面にブラウザごとに通知を入れるボタンが出ます。通知は、そのブラウザのプッシュサービス（Google、Mozilla、Apple、Microsoft）を通り、ブラウザ宛てに暗号化されます。`"subject"` は、そのプッシュサービスの運営者にノードの運営者への連絡先を伝えます。既定では、`access` に公開ホスト名があるときは `https://<publicHost>`、`access` がないときはノード自身のアドレスです。Google、Mozilla、Apple、Microsoft はこれを読めるので、どのノードかが伝わります。ノードをこれより特定させたくないときは、`"subject": "mailto:push@example.com"` や `"subject": "https://example.com/contact"` のような連絡先を指定します。空の値、空白、`mailto:` でも `https://` でも始まらない値は設定の検査が拒否します。`access` がないとき、Apple のプッシュサービスはノード自身の `http` のアドレスを受け付けないので、`mailto:` の連絡先を指定してください。`"extraHosts"`（許すプッシュサービスを増やす）は任意です。タイトルやラベルをどのサービスにも送りたくないときは（Apple にも）、`config.json` の一番上に `"hideTitles": true` を加えます。iPhone への通知でも隠れます。

設定の形式が正しくないと、起動時にログに出ます（[トラブルシューティング](#トラブルシューティング)を参照）。
その場合、ノードは Cloudflare を通ったリクエストをすべて拒否します。
ノードが何を検証するかは、[protocol.md](protocol.md) の「Who is let in」に詳しく書かれています。

## OpenID Connect のプロバイダで外から届くようにする

組織が Cloudflare Access ではなく、自前の OpenID Connect のプロバイダでサインインさせるときに使います。ノードが外からのサインインに使うのは `access` か `oidc` のどちらか一方で、両方は使えません。両方が書かれているとき、またはどちらかの形が正しくないときは、ノードは起動せず、どのフィールドが違うかを言います。

### 必要なもの

- このノードのためにプロバイダに登録したアプリケーション。そのクライアント ID がトークンの audience で、トークンは、RS256 で署名された JWT です。ノードの管理者はトークンの `sub` で、ゲストは、プロバイダが確認済みとしたクレーム（指定しなければ `email`。`email_verified` が true）のメールで決まります。プロバイダの issuer は、そのトークンの `iss` と完全に同じ文字列です。
- 組織が承認したゲートウェイ（リバースプロキシやアクセスプロキシ）。ノードの公開ホスト名で受け、プロバイダでサインインさせ、署名されたトークンを、すべてのリクエストのヘッダでノードに渡します。ノードはトークンを自分で確かめ、リクエストがどう届いたかを信用しません。ゲートウェイがノードに「誰からか」を伝えるのではなく、トークンを運ぶだけです。
- 「ノードのアドレスを変える」のとおりのノードの `url` と公開ホスト名（ネットワークでの呼び名は何でも構いません）。

### oidc の設定

`~/.agency/config.json` に `oidc` を書き（`access` は書かない）、ノードを再起動します。

```json
"oidc": {
  "publicHost": "agency.example.com",
  "issuer": "https://login.example.com/realms/acme",
  "audience": "agency-node",
  "ownerSubject": "00000000-0000-0000-0000-00000000a11c"
}
```

- `issuer` と `keysUrl` は `https://<ホスト名>[:<ポート>][/<パス>]` の形で、`user@` のような認証情報、クエリ、フラグメントは付けません。ノードは、プロバイダの鍵を `keysUrl` から取ります。省略すると、`<issuer>/.well-known/openid-configuration` に尋ねて `jwks_uri` を得ます。リダイレクトには従わず、待つのは最長 10 秒で、知らない鍵 ID のときだけ、1 分に 1 回までもう一度取りに行きます。プロバイダが鍵を入れ替えても追えます。
- `tokenHeader`（既定は `authorization`。`Bearer <トークン>` として読みます）は、ゲートウェイがトークンを入れるヘッダです。`emailClaim`（既定は `email`）は、メールを持つクレームです。
- `ownerSubject` は、プロバイダのトークンにあるノードの管理者の `sub` です。ノードがトークンをノードの管理者のものとするのは、`iss` が `issuer` で、`sub` が `ownerSubject` のときだけです。どちらも末尾のスラッシュまで含めて、完全に一致する必要があります。ここではメールはノードの管理者を決めません。プロバイダによっては、人が自分でメールを入力できるからです。`sub` は、このノード自身のアプリケーション登録（ゲートウェイ経由）で一度サインインして、そのトークン、またはプロバイダの userinfo エンドポイントから読みます。トークンを `$TOKEN` に入れて次のとおりにします。

  ```sh
  printf '%s' "$TOKEN" | cut -d. -f2 | tr '_-' '/+' | awk '{ while (length($0) % 4) $0 = $0 "="; print }' | base64 -d | jq '{iss, sub, email, email_verified}'
  ```

  ほかのアプリケーションのトークンから取った `sub` は一致しません。プロバイダによっては、アプリケーションの登録ごとに、同じ人に別の `sub` を付けます。
- ゲスト（このノードが受け持つメンバー）はメールで決まりますが、トークンが確認済みとしたメールだけです。`email_verified` が `true`（または文字列の `true`）のときです。メールがあっても確認済みと示されていないトークンは、ゲストを決めず、ログにそう出ます。`email_verified` を送らないプロバイダ（有効にしないと送らないものがあります）は、`sub` でノードの管理者をサインインさせられますが、ゲストをメールで通すことはできません。プロバイダでそのクレームを有効にしてください。しないと、そのノードのゲストは使えません。ほかのトークンも、トークンのないリクエストも 403 です。ノードの管理者として書き込める（決定する、端末を足す）のはノードの管理者だけです。
- Access と同じく、`oidc` を書くと、ノードのマシンの `http://127.0.0.1:4400/` は読み取り専用になります。書き込みは、公開ホスト名からサインインして行います。
- iPhone アプリ自身のサインイン（`appId`）は Cloudflare Access のもので、`oidc` では使えません。ブラウザの Web クライアントを使います。

### 経路が守ること

ブラウザとノードの間に何を置くかは、それぞれの運用の選択ですが、次のことは守ってください。

- ブラウザからゲートウェイまで、同じマシンでなければゲートウェイからノードまでも TLS にします。ノード自身は平文の `http` で待ちます。
- トークンのヘッダは、そのまま渡します。書き換えず、消さず、ゲートウェイが作ったトークンに替えません。
- ブラウザが使ったホスト名（`Host`）と、送られたパスをそのままにします。エンコードされた区切りやドットのセグメントを含むパスは、ノードが拒みます。
- `/fed/*` は、サインインなしでノードに届くようにします。ほかのノードは、プロバイダではなく署名で認証されます。

### 動くことを確かめる

ノードの管理者についてプロバイダが出したトークンで `curl -s -o /dev/null -w '%{http_code}\n' -H "Authorization: Bearer $TOKEN" https://agency.example.com/api/me` を実行すると `200` が出ます。ヘッダがないとき、またはほかの人のトークンのときは `403` です。設定が正しくないときの起動時のメッセージは「ログの行」にあります。

## スマートフォンやブラウザを端末として追加する

### 招待リンクを送る

ルートのノードで、まだ誰も受け取っていない 1 つのポジションと 1 つのメールアドレスの招待リンクを作ります。

```sh
agency seat-invite --org acme --seat finance --email carol@example.com
```

出力には、Access のポリシーへ手で加えるメールアドレスと、7 日間使えるリンクが出ます。ノードは Cloudflare を呼ばず、メールアドレスはこのノードだけに置きます。Access があるときは公開ホスト名のリンクになり、ないときはこのマシンでだけローカルのリンクを使います。同じポジションに新しいリンクを作ると、前のリンクは置き換わります。

相手がリンクを開き、そのメールアドレスでサインインして、ブラウザが鍵を作ると、申請はルートのノードで承認待ちになります。相手の画面の照合コードとノードが持つコードを見比べて、ターミナルで承認するか、断ります。

```sh
agency claims
agency claim-confirm --org acme --seat finance --pairing 3f2a-9c01-77be
agency claim-reject --org acme --seat finance
```

`agency claims` は待っている申請を、ブラウザの名前と照合コードつきで一覧します（メールアドレスは出しません）。`agency status` に件数も出ます。承認には相手が読み上げたコードが必要なので、差し替えられた申請や、見比べていない申請は承認できません。承認すると、ポジションはこのノードがつなぐ組織のメンバーになり、そのブラウザが端末になって、相手はそのメンバーとして入れます。断ると申請は消えますが、リンクは使用済みのままなので、やり直すときは新しいリンクを作ります。

自分の代わりに決定するブラウザやスマートフォンは、それぞれ自分の鍵を作って持ちます。
鍵が端末の外に出ることはありません。

1. 新しい端末で Web クライアントを開きます。ノードのマシンなら `http://127.0.0.1:4400/`、それ以外なら Access にサインインしてから `https://agency.example.com/` です。iPhone アプリも同じページを開きます（[apple.md](apple.md)）。
2. 「端末」を開き、「この端末を追加」を選びます。照合コードが表示されます。
3. 次のどちらかでコードを確かめて承認します。
   - 追加済みの端末で「端末」を開き、リクエストを見つけ、コードが一致すれば承認します。
   - ノードのターミナルで `agency device-add` を実行します。端末がまだ一つもなければノードのアカウント鍵で、追加済みの CLI の端末があればそれで署名します。

リクエストは 1 時間有効で、ノードが保持するのは 10 件までです。
ブラウザが鍵を作れるのは、`https` のページか、ノードのマシン上の `127.0.0.1` のページだけです。
それ以外では、鍵を作れないと画面に表示されます。

### 人のアクセスを終わらせる

辞めた人や、端末をなくした人のアクセスは、ルートのノードで終わらせます。このノードが引き受けているメンバーと端末の数（メールアドレスは出ません）を一覧してから、1 人を終わらせます。

```sh
agency guests --org acme
agency guest-remove --org acme --member carol
```

署名済みの版が 1 つ作られ、メンバーが組織から外れ、端末の鍵が失効します。以後、その人が署名したものは組織のどのノードでも受け付けられません。ノードは、その人のサインイン、プッシュ通知の登録、通知済みのリクエストの一覧を消します。決定のログには、決めた内容が残ります。

組織のメンバーがまだ名指しされている間は、コマンドは拒否されます。このノードのチームが宛先にしている、代わりに答えているポジションがある、部署の責任者になっている、などです。その人宛てのリクエストを失わずにアクセスを終わらせるには、`--to-seat` を付けます。同じ版の中で、メンバーの id のポジションがその人の代わりに置かれ（ラベル、部署、何を聞くかはメンバーのもの）、受け取っていたポジションも 1 つずつ戻ります。戻るポジションは、そのポジションがまだあったノードの最後の保管済みの版にあったとおりです（どの版にも残っていなければメンバーのラベルなどになり、コマンドがそう表示します）。それらのポジションに前もって作った招待リンクは使えなくなります。

```sh
agency guest-remove --org acme --member carol --to-seat --answered-by bob
```

`--answered-by` はポジションの代わりに答える組織のメンバーを、優先する順に指定します（複数なら繰り返します）。省略すると、既定の回答者が答えます。Access のポリシーにあるメールアドレスは、自分でそこから消すまで残ります。ノードは Access を変更しません。

## Web クライアントをアプリとして入れる

Web クライアントはアプリとして入れられます。
ネイティブのビルドがなくても、Android、Windows、Linux で使えます。
専用の窓で開き、専用のアイコンが付き、入れたブラウザのサインインをそのまま使います。
**端末**の画面に、ブラウザが対応していれば「Agency を入れる」が出ます（Android、Windows、Linux、Mac の Chrome と Edge）。
Mac の Safari では、ファイルメニューから「Dock に追加」を選びます。
iPhone には専用のアプリがあります（[apple.md](apple.md)）。

**端末**の画面の「このブラウザの通知」には、スイッチが 2 つあります。1 つ目は、ページが隠れているあいだ、新しいことをオペレーティングシステムの通知で知らせます。2 つ目の「アプリを閉じているとき」は、ノードに `webPush`（下を見てください）があり、ブラウザが Web Push に対応しているときだけ出ます（iPhone のブラウザは対象外で、iPhone には専用のアプリがあります）。ページを開いていなくても、ノードがブラウザのプッシュサービスを通して知らせます。許可はスイッチを押したときにブラウザが尋ね、1 つの許可が両方に使われます。ブラウザごとに別々に登録され、ホームノードごとに登録は別です。ノードの鍵が作り直されたときは、画面が登録し直すよう伝えます。

入れたアプリが覚えるのは、Web クライアントのビルド済みファイル（`/assets/` と `/icons/`）だけです。
開くのを速くするためです。
ページは覚えません。ページにはノードの書き込みトークンが入っているからです。
API の答えも覚えません。組織のデータが入っているからです。
ノードに届かないときは、届かないと伝えるページを出します。
サインインが切れたら、覚えたものを消します。

Cloudflare Access の背後では、ノードは、マニフェストやアイコンを含むすべての要求にサインインを求めます。
そのため、ページはブラウザの資格情報つきでマニフェストを取りに行きます。
このために Access を通さないパスを増やす必要はありません。
ノードをデプロイしたあと、次の手順で確かめます。

1. Chrome（Android とデスクトップ）で `https://agency.example.com/` を開き、サインインして「端末」を開きます。「Agency を入れる」が出ます。
2. 入れます。アプリが専用の窓であなた宛てのリクエスト（デスク）を開きます。印鑑のアイコンが見えて（空白でなく）、サインイン済みです。
3. アプリを閉じ、Access からサインアウトします（またはセッションが切れるのを待ちます）。もう一度アプリを開くと、古いページではなく Access のサインインが出ます。
4. ネットワークを切ってアプリを開くと、ノードに届かないと表示されます。

手順 2 でアイコンが空白なら、ブラウザがアイコンの要求にサインインを付けませんでした。
チームに知らせてください。アイコンをマニフェストに埋め込みます。

### アプリを閉じているときの通知: 確認と止め方

ノードの `config.json` に `webPush` を入れると（初めて起動したときに、ノードがデータディレクトリに自分の鍵 `web-push-vapid.key` を作ります。読めるのはそのアカウントだけです）、あなたのブラウザに通知できます。通知したいブラウザごとに、次の手順で確認します（デスクトップや Android の Chrome、Edge、Firefox。iPhone のブラウザは対象外で、iPhone には専用のアプリがあります）。

1. **ノードで。** `https://<ノードのアドレス>/api/push/vapid` が鍵を返します（404 は、ノードに `webPush` がないということです）。起動時のログに `agency: web push is off: …` の行がありません（「ログの行」を見てください）。`access` がないときは、`"subject"` に自分の `mailto:` のアドレスを入れてください。Apple のプッシュサービスは、ノード自身の `http` のアドレスを受け付けず、ログがそう伝えます。
2. **ブラウザで。** **端末**を開きます。「このブラウザの通知」で、「通知を有効にする」を押して許可し（ブラウザが 1 回尋ねます）、続けて「閉じているときも通知する」を押します。カードに「有効です。ページを閉じていても、新しいことがあるとノードがこのブラウザに知らせます。」と出ます。
3. **通知を見る。** アプリのページをすべて閉じます（ブラウザ自体は動いたままにします。終了したブラウザは、プッシュサービスが 1 時間は預かるので、起動し直したときに知らされます）。リクエストがあなたを待ち始めたとき、端末が追加を求めたとき、あなたの決定が断られたときに、1 分ほどで通知が届きます（ノードは 30 秒ごとに調べます）。「Agency」の下に、チームとリクエストのタイトルが出ます。タイトルを隠すノードでは「あなたを待っているリクエストがあります」だけです。押すと、そのリクエストがデスクで開きます（端末なら端末の画面）。テスト用のボタンはありません。すぐに見たいときは、チームの AI エージェントに、あなたを待つ質問を出してもらってください。
4. **届かないとき。** ノードが送った通知を、ブラウザのプッシュサービスが受け付けなかったときは、カードが「有効です」の行の下で、そう伝えます。最後の通知を受け付けなかったこと、その日時と理由（プッシュサービスのホスト名と、返したステータス。つながらなかったときは、そう書きます）、最後に受け付けた日時（または、まだ 1 件も受け付けていないこと）です。カードはページを開いたときに読むので、新しい答えを見るには開き直します。ノードの鍵が作り直されたときは、カードに「登録し直す」と出るので、それを押します。「このブラウザの通知」が、このブラウザでは通知が許可されていないと言うときは、ブラウザのサイトの設定でこのアドレスの通知を許可し、もう一度有効にします。プッシュサービスが通知を受け付けなかったときは、ノードのログに `agency: a push notification was not sent: …` が出ます（そのブラウザだけに、1 日のあいだ再送します）。

止めるには、ブラウザごとにカードの「閉じているときの通知をやめる」を押します（そのブラウザはノードから外れ、通知は止まります）。ノードごと止めるには、`config.json` から `webPush` を外して再起動します。何も送られなくなり、ブラウザの登録は、また有効にしたときのために残ります。ブラウザを開かずに 1 つだけ止めるには、その登録を消します。`GET /api/push/subscriptions` が `id` つきで一覧を返し、`DELETE /api/push/subscriptions/<id>`（ページの書き込みトークンつき）が 1 つ消します。iPhone のプッシュトークンも同じ形で、`GET /api/push/tokens` が `id` とトークンの末尾 8 文字を返し、`DELETE /api/push/tokens/<id>` が 1 つ消します。端末の id（`device`）をつけて登録したブラウザや iPhone は、その端末を外すとノードが登録を消し、ノードのログに残ります（トークンやエンドポイントは書きません）。端末の id をつけていない登録は、自分で消すまで残ります。

## AI サブスクリプションと使用量

概要画面には、ノードの資金源と、それぞれのサブスクリプションの上限をどれだけ使ったかが並びます。
資金源は一人の人が自分で契約しているサブスクリプションです。ノードはその人自身のログインで読み、別のアカウントと共有することはありません。
ノードは、Claude のサブスクリプションの使用量を自分で読めます。マシンにログインがあるだけ、いくつでも読めます。

### 1 台のマシンで複数の Claude にログインする

Claude Code は、設定ディレクトリごとに 1 つのログインを持ちます。設定ディレクトリは `CLAUDE_CONFIG_DIR` として渡したものです。ログインを増やすには、専用のディレクトリを用意し、そこで一度ログインします。

```sh
CLAUDE_CONFIG_DIR=$HOME/.claude-accounts/personal-2 claude
```

開いたら `/login` を実行します。そのログインを使うときは、いつも同じ `CLAUDE_CONFIG_DIR` を付けて Claude Code を起動します。

Claude Code はログインを次の場所に保存します。

| マシン | 保存先 |
|---|---|
| macOS | キーチェーンの項目 `Claude Code-credentials-<16 進 8 文字>`。`CLAUDE_CONFIG_DIR` に設定した文字列の SHA-256 の先頭 8 桁です。`CLAUDE_CONFIG_DIR` を設定しない場合（`~/.claude` のログイン）は `Claude Code-credentials` です。キーチェーンが書き込みを断ったときは、次のファイルを使います。 |
| Linux | `<ディレクトリ>/.credentials.json`（モード `0600`）。`CLAUDE_CONFIG_DIR` がなければ `~/.claude/.credentials.json` です。 |

数えられるのはディレクトリの文字列そのものです。末尾にスラッシュを付けた `/home/alice/.claude-work/` は、`/home/alice/.claude-work` とは別の項目になります。
ノードの設定には、`CLAUDE_CONFIG_DIR` に設定したとおりの文字列を、絶対パスで書いてください。

### 使用量を読む

`~/.agency/config.json` に資金源を並べ、ノードを再起動します。設定には秘密を書きません。

```json
"funding": [
  { "id": "personal-1", "label": "Claude (personal 1)", "kind": "subscription",
    "collector": { "type": "claude" } },
  { "id": "personal-2", "label": "Claude (personal 2)", "kind": "subscription",
    "collector": { "type": "claude", "configDir": "/Users/alice/.claude-accounts/personal-2" } }
]
```

- `collector` を書くと、ノード自身がその資金源を読みます。`configDir` を省くと、`~/.claude` のログインを読みます。
- 使用量はデータディレクトリの `usage/<id>.json` に書かれます。資金源に `usageFile` があるときは、そこに書かれます。`usageFile` だけの資金源は、これまでどおり別のツールが保ちます。
- ノードは資金源ごとに、必要なときにそのログインのアクセストークンを読み、`https://api.anthropic.com/api/oauth/usage` に 5 時間窓と 7 日窓を問い合わせ、その 2 つの窓だけを書きます。トークンは保持せず、ファイルにもログにも書きません。
- 同じ資金源への問い合わせは、5 分に 1 回までです。失敗すると、そのたびに待ち時間を倍にし、最長 1 時間まで延ばします。サービスがもっと長く待つよう求めたときは、それに従います。読み取りに失敗しても最後のファイルは残り、概要画面にはファイルを最後に書いた時刻が出ます。
- ノードは、トークンを自分では更新しません。更新トークンは 1 回使うと新しいものに差し替わるので、同じログインを 2 つのプログラムが同時に更新すると、片方の持つトークンが使えなくなり、Claude Code はそのログインを忘れます。アクセストークンは数時間もち、そのログインで Claude Code を動かしたときに Claude Code が更新します。誰も使わないログインは期限切れのままで、使用量は `unknown` になり、そこへ移されることもなくなるので、ノードが `claude` に更新させます。
  - ログインのトークンが期限切れから 10 分たつと（そのログインを使うセッションがあれば、それまでに更新されています）、ノードは `claude -p "Reply with the single word: ok" --model haiku --no-session-persistence` を 1 回、そのログインの `CLAUDE_CONFIG_DIR` で、空のディレクトリ（データディレクトリの `renewals/work`）から実行します。`claude` がログインではなく別の認証を使わないよう、`ANTHROPIC_API_KEY`、`ANTHROPIC_AUTH_TOKEN`、`CLAUDE_CODE_OAUTH_TOKEN` は外します。60 秒で止め、出力は捨て、ログインを読み直します。認証情報にはノード自身は触れません。
  - 1 つのログインに対する上限は、3 時間に 1 回、24 時間に 4 回までで、失敗した実行のあとは 6 時間実行しません。実行の記録はデータディレクトリの `renewals/` にあるので、ノードを再起動しても数え直しにはなりません。1 回の実行で、サブスクリプションのトークンを数個使います。実行するとログに出ます（event は `usage` で、`running claude once to renew an expired login`）。失敗した実行は、読み取りの失敗の行に理由とともに出ます。`claude` が見つからない（launchd の LaunchAgent や systemd のユニットの `PATH` にそのディレクトリを入れるか、`command` を設定します）、終わらない、エラーで終了した（多くは、ログインが拒否された場合で、その `CLAUDE_CONFIG_DIR` で `claude` を起動して `/login` をやり直します）のどれかです。
  - Claude Code とぶつかりうるのは、同じログインで開いているセッションが、実行と同じ秒に更新する場合だけです。これは、2 つの Claude Code のセッションがお互いに起こす衝突と同じです。10 分待つので、起こりにくくなっています。資金源の `collector` に `"renew": false` を書くと、実行を止められます。`"command": "/path/to/claude"` でプログラムを指定します（既定は、ノードの `PATH` にある `claude`）。
- macOS では、キーチェーンの項目を最初に読むとき、`security` に使用を許可するか尋ねられます。**常に許可** を選んでください。ノードは答えを 20 秒待ち、あきらめて、あとでもう一度試します。

ChatGPT のプランを Codex 経由で使っている場合は、ChatGPT でログインし（`codex login`）、資金源として並べます。

```json
{ "id": "codex", "label": "ChatGPT (Codex)", "kind": "subscription",
  "collector": { "type": "codex" } }
```

- `codexHome` には、別のログインの `CODEX_HOME` を書きます（既定は `~/.codex`）。`command` には、ノードの動く `PATH` に `codex` がないときの、`codex` のパスを書きます。
- ノードは `codex app-server` を起動し、プランのレート制限（`account/rateLimits/read`）を尋ねます。5 時間窓と週の窓が、Claude と同じ間隔で使用量ファイルに書かれます。
- Codex は自分でログインを持つので、ノードは Codex のトークンを読みません。ログインの更新は、Codex が自分の実行のときと同じように行います。
- API キーのログインにはプランの窓がなく、ログがそう伝えます。Codex は `app-server` を実験的な機能としています。確かめたのは Codex CLI 0.151 です。

### 新しいセッションで使うサブスクリプションを選ぶ

AI エージェントのセッションを起動するプログラムは、新しいセッションをどのサブスクリプションで動かすかを、ノードに尋ねられます。`funding` の並び順がそのまま優先順で、`collector` を持つ資金源ごとに、7 日窓のしきい値を決められます。

```json
{ "id": "personal-1", "label": "Claude (personal 1)", "kind": "subscription",
  "sevenDayThreshold": 90, "collector": { "type": "claude" } }
```

`sevenDayThreshold` は 1 から 100 までの百分率です（既定は 80）。

```sh
agency funding pick --tool claude
```

JSON を 1 つ出力します。`source` が使う資金源、`env` がセッションに設定する環境変数（`CLAUDE_CONFIG_DIR`。`--tool codex` では `CODEX_HOME`。既定のログインでは空）、`reason` がその理由です。`state` は次のとおりです。

| `state` | 意味 |
|---|---|
| `ok` | 7 日窓がしきい値を下回っている、先頭の資金源です。 |
| `unknown` | しきい値を下回っていると分かる資金源がなく、この資金源の使用量が読めません（ファイルが 30 分より古い、または窓がすでに更新されています）。読めないことは、超えていることとは違います。 |
| `overThreshold` | 読める資金源がすべてしきい値を超えています。これは 100% までの余裕が最も大きい資金源です。セッションは続け、概要画面でそのことを伝えます。 |
| `none` | すべての資金源が上限に達しています（どれかの窓が 100）。`source` はなく、コマンドは終了コード 3 で終わります。 |

`agency funding list` は、同じ資金源を優先順に、`env` としきい値、いまの状態とともに出力します。すべての設定ディレクトリと、どのログインがしきい値を超えているかを知る必要があるプログラム向けです。資金源ごとに 3 つの旗があり、いつも出力されます。

| 旗 | 真になるとき |
|---|---|
| `overThreshold` | 7 日窓がしきい値に達しているか超えている（100 のときも） |
| `blocked` | プラン自身の上限に達している。7 日窓が 100、または 5 時間窓が 100 でまだ更新されていない |
| `unknown` | いま使用量を読めない（ファイルがない、30 分より古い、窓がすでに更新されている）。このとき、ほかの 2 つは偽です。読めないことは、超えていることとは違うからです |

動いているセッションをログインから移すプログラムは、そのログインが `overThreshold` のときだけ移し、`blocked` や `overThreshold` のログインへは移さないでください。`pick` も、選んだ資金源について同じ旗を出力します。どちらのコマンドも、動いているノードもアカウントの鍵も要らず、秘密は出力しません。`env` にあるのはパスです。

動いているセッションは、始めた資金源のままです。移るのは新しいセッションだけです。使用量は最長 5 分遅れるので、資金源はしきい値を、5 分間の作業で使う分だけ超えることがあります。しきい値は 100 より低めにしてください。

資金源はそれぞれ一人の人が自分で契約しているサブスクリプションで、ノードが受け持つアカウントは 1 つです。したがって、切り替えは一人の人のサブスクリプションの中で行われます。ログインを別の人と共有したり、複数の人のログインをまとめて使ったりしてはいけません。Claude の個人向け規約は、アカウントの共有を禁じています。また、切り替えは上限を回避する手段ではありません。上限に達した資金源は、窓が更新されるまで選ばれません。

## 配送メトリクス

評価の画面には、各チームがどれだけ速く出荷しているかが出ます。種類別にマージした PR の数、開いてからマージするまでの時間、デフォルトブランチの CI が失敗していた時間、リバート、マージした PR 1 件あたりのトークンのコストです（すべての数の定義は [protocol.md](protocol.md#evaluation) にあります）。チームが動いているノードが、そのチームの GitHub のリポジトリから数を計算し、ほかのノードはそこから読みます。

チームで有効にするには、`~/.agency/config.json` の `teams[].delivery` にリポジトリ（`owner/name`）を書き、ノードを再起動します。

```json
"teams": [
  { "org": "acme", "team": "app", "owner": "owner",
    "runtime": { "command": ["scrum", "runtime"] },
    "delivery": { "repos": ["acme/app", "acme/web"] } }
]
```

- リポジトリが GitHub Enterprise Server にあるチームは、`delivery.host` にそのホスト名を書きます。スキーム、パス、ポートのないホスト名で、書かなければ `github.com` です。

  ```json
  "delivery": { "host": "git.example.com", "repos": ["acme/app"] }
  ```

  このとき `owner/name` は、そのホスト名の GitHub にあるリポジトリです。ホスト名として正しくない文字列（使えるのは英数字、ハイフン、ドットで、スキーム、ポート、パスは付けられません）を書くと、ノードは起動時に `teams[n].delivery.host` を名指しして止まります。ノードは `gh` にホスト名を伝え（`gh api --hostname`。`GH_HOST` より優先されます）、github.com と同じ問い合わせをするので、問い合わせが読むボードのプロジェクトの型を、そのホスト名の GitHub が知っている必要があります。確かめるには、ノードを動かすアカウントで次のコマンドを実行します。`a` と `b` の両方が名前を返せば大丈夫です。`null` なら、その型に対してその Server は古すぎます。その場合、チームの数の代わりに、ホスト名が要求に答えなかったという理由が出ます。

  ```sh
  gh api --hostname git.example.com graphql -f query='{ a: __type(name: "ProjectV2ItemStatusChangedEvent") { name } b: __type(name: "ProjectV2ItemFieldSingleSelectValue") { name } }'
  ```

  ノードに必要なログインは、そのホスト名のものです。ノードを動かすアカウントで `gh auth login --hostname git.example.com` を実行します。下の助言も同じです。ホスト名を書かないチームと `github.com` のチームは、これまでどおりに読みます。下の表の「the GitHub host the team names」で始まる理由は、そのホスト名を出しません。理由は、そのチームを読むすべての人に届くからです。
- `delivery.repos` には、`owner/name` の形のリポジトリを最大 50 件まで、同じものを 2 度（大文字小文字は区別しません）書かずに並べます。そうでないと、ノードは起動時に止まり、`teams[n].delivery.repos` を挙げて知らせます。2 つ以上のリポジトリで働くチームには、リポジトリごとの数も表示されます（`byRepository`。[protocol.md](protocol.md#evaluation) を参照）。
- ノードは、そのマシンの `gh` のログインで、読み取りだけを行って GitHub を読みます。使うのは `gh api` の読み取りだけです（マージされた PR、その PR が閉じる Issue と、そのラベルとボードの単一選択のフィールド（「Work type」と、チームを表すフィールド）、その Issue がボードで In Progress に動いた時刻の GraphQL クエリ、デフォルトブランチのワークフロー実行の読み取り）。トークンは保持せず、設定にも書きません。読んだものはリポジトリごとにメモリに保ちます（ディスクには書きません）。10 分より新しい数字はそのまま返し、それより古い数字は 1 日まで、すぐ返しながらノードが読み直します。返す数字には、読んだ時刻（`readAt`）が付くので、読み終えたものを画面が待つことはありません。ノードを起動した直後の、忙しいリポジトリの最初の読み取りには数十秒かかります。そのとき画面は、長くても 20 秒後に、各チームを「GitHub から数字をまだ読んでいます。少し待ってからもう一度お試しください」という理由で数字なしとして示し、読み取りは続くので、次に見るときには数字があります。`gh` が入っていて、launchd の LaunchAgent か systemd のユニットの `PATH`（「launchd で動かす」を参照）にあり、ノードを動かすアカウントでログインしている（`gh auth login`）必要があります。`GH_HOST` など `gh` の環境変数は、`gh` のとおりに働きます。
- 読み取りしかできないログインを使うほうが安全です。`gh auth login --with-token` に、リポジトリの Pull request、Issue、Actions、メタデータへの読み取り権限と、プロジェクト（Issue が In Progress に動いた時刻のため）への読み取り権限をもつ、きめ細かいトークンを渡します。
- 1 つのリポジトリに複数のチーム（たとえば 1 つの組織のノードのチーム、Web のチーム、Apple のチーム）がマージするときは、どのチームもリポジトリ全体の数を表示してしまいます。Issue がどのチームのものかを表す単一選択のフィールド（たとえば `Team`。選択肢はチームごと）をボードに作り、Issue に設定して、各チームの `delivery` に、そのフィールドの名前とチーム自身の選択肢を書きます。

  ```json
  "delivery": { "repos": ["acme/app"], "teamField": "Team", "teamValue": "Keel" }
  ```

  チームは、その選択肢をもつ Issue を閉じる PR だけを数えます。Issue を閉じない PR や、`Team` に値のない Issue を閉じる PR は、どのチームにも数えられないので、Issue を作るときにフィールドを設定します。そうした PR は、リポジトリと種類ごとの件数として数字にも出ます（チームの答えと、org の答えの `withoutTeam`。org の答えでは、各 PR を 1 回だけ数えます）。チームの PR とこれらを合わせると、マージされたすべての PR になります。2 つのキーは組で書きます。片方だけ書くと、ノードは設定の名前を挙げて起動を拒みます。main の CI はリポジトリのものなので、共有するチームには同じ CI の失敗の時間が出ます。キーがなければ何も変わらず、リポジトリの PR をすべて数えます。
- チームのランタイムがメンバーを報告する（`participantMetrics`）と、チームの数には、メンバーごとに、セッションが働いた時間、人の判断を待った時間、空いていた時間、トークンのコスト、マージされた PR のうちメンバーのものの数（`merged`。ランタイムが作者を知らないものは `unattributedMerged`）も入ります。ノードは、同じ日数を自分の時間帯で尋ねます。この op がないとき、またはランタイムの答えが尋ねたものと違うときは、メンバーは出さず、ほかは同じです。人の判断を待った時間は、ランタイムが一部の待ちしか見えない場合は下限です。
- GitHub の答えは、リポジトリごとにメモリに保持する（この一覧の最初の項目を参照）ので、画面を読んでもログインのレート制限を使いません。ディスクには何も書きません。
- 労力の画面で改善と新機能を区別するには、ボードに `Work type` という名前の単一選択のフィールドを作り、選択肢を `New feature`、`Improvement`、`Maintenance`、`Tech debt`、`Incident` として、Issue に値を設定します。値のない Issue を閉じる PR は、タイトルの種別で分けます。ラベル `incident` の付いた Issue の fix は障害対応になります。
- 労力の画面（チームのトークンがどの作業種別に使われたか。`/api/orgs/<org>/effort`）は、同じリポジトリと、チームのランタイムが報告するトークン使用量（`tokenUsage`）から求めます。これは推定です。ランタイムはコストを日ごとに報告するので、1 日のコストは、その日にマージした PR の種別に分けます。マージのない日は、次にマージのある日の種別に分けます（規則は [protocol.md](protocol.md#evaluation) にあります）。ランタイムがトークン使用量を報告しないチームは、0 ではなく理由とともに並びます。
- `delivery` のないチームや、数を読めないチームはエラーではありません。画面は、そのチームを理由とともに並べます。

| 画面に出る理由 | すること |
|---|---|
| no repositories are configured for this team | チームが動いているノードで、チームに `delivery` を足します。 |
| the GitHub CLI (gh) is not installed on the team's node | 入れて、LaunchAgent やユニットの `PATH` にそのディレクトリを入れます。 |
| the GitHub CLI (gh) on the team's node is not logged in | そのノードを動かすアカウントで `gh auth login` を実行します。 |
| the numbers are still being read from GitHub; ask again in a moment | 異常ではありません。忙しいリポジトリの最初の読み取りには数十秒かかり、画面が待つのをやめたあとも続きます。1 分ほどしてからもう一度見ます。 |
| GitHub's rate limit is used up for now | 待ちます。ノードは 10 分後にもう一度尋ねます。 |
| GitHub did not answer in time, or did not answer the request | そのマシンのネットワークと、ログインがリポジトリを読めることを確かめます。 |
| the GitHub CLI (gh) on the team's node is not logged in to the GitHub host the team names | そのノードを動かすアカウントで `gh auth login --hostname <ホスト名>` を実行します。 |
| the rate limit of the GitHub host the team names is used up for now | 待ちます。ノードは 10 分後にもう一度尋ねます。 |
| the GitHub host the team names did not answer in time, or did not answer the request | そのマシンからそのホスト名へのネットワークと、ログインがリポジトリを読めること、github.com と同じ問い合わせにそのホスト名が答えられることを確かめます。 |
| the team's node does not give delivery numbers | そのノードがこの機能より古いので、更新します。 |
| the team's node does not give delivery numbers to this account | このアカウントは組織の answerer で、読めません。 |
| the team's runtime does not report token usage | `tokenUsage` を持つランタイムを使います。それまで、このチームの労力は出ません。 |
| the team's node does not give effort numbers | そのノードがこの機能より古いので、更新します。 |
| the team's node does not give effort numbers to this account | このアカウントは組織の answerer で、読めません。 |
| a repository of the team is not written owner/name | チームが動いているノードの設定の `delivery.repos` を直します。 |
| the team's node did not answer | そのノードが止まっているか、届きません。 |

## 事業の数字

何を測るか（KPI）は組織定義に書かれますが、数字は含まれません。数字そのもの（売上、継続率、リードタイムなど）は事業のデータで、ノードのデータディレクトリの `outcomes/<組織>.jsonl` に、数字 1 件につき 1 行で保存されます。ディレクトリは所有者だけが読める権限（`0700`、ファイルは `0600`）です。ノードが返す他のどの答えにも数字は含まれず、読むのも入力するのもノードの管理者だけです。`agency outcome-add --org acme --kpi revenue --date 2026-11-24 --value 1350000` で 1 件入力し、`agency outcome-list --org acme --kpi revenue` でその KPI の数字を一覧します。

- **このディレクトリをバックアップし、共有するものには入れないでください。** データディレクトリのバックアップには数字が含まれるので、アカウント鍵と同じように扱います。
- 数字は指標の変化を読むためのもので、会計用ではありません。
- **ノードが自分で求める数字。** このノードで動くチームの delivery に関する KPI は、日ごとの数字を手で入力する代わりに、ノードの delivery の数字から取れます。`config.json` に書いて、ノードを再起動します。

  ```json
  "outcomes": { "connectors": [
    { "org": "acme", "team": "app", "kpi": "features-merged", "metric": "newFeaturesMerged" }
  ] }
  ```

  `metric` は、`newFeaturesMerged`（件数）、`newFeaturePrLeadMedianSeconds`、`prLeadMedianSeconds`、`mainRedSeconds`（秒）、`costPerMergedPrUsd`（USD の金額）のどれかです。KPI の単位はそれに合うものでなければならず、合わないと、ノードは `outcomes.connectors[n].metric` を挙げて起動を拒みます。チームはこのノードで動き、`delivery` が設定されている必要があります（「Delivery metrics」を参照）。1 つの KPI には 1 つの connector です。1 日が終わると（ノードの時間帯で）、ノードはその日の数字を、source を `connector`（名前は `delivery`）として入力します。初めて起動したときは、最大で過去 30 日です。何らかの数字がすでにある日には入力しないので、手で入れた数字は残ります。1 日に入力するのは 1 回だけで（しかも、その日が終わったあとに読んだ数字からだけです。GitHub を最後に読んだ時刻より後に終わった日は、新しい読み取りを待ちます）、あとで GitHub の事実が訂正されても、書き直しません（ほかの数字と同じく、訂正は手で入力します）。中央値や費用を求める材料がない日は、数字がありません（0 ではありません）。組織の定義にまだ載っていない KPI は、載るまで待ちます。ノードが読めなかったもの（GitHub が答えない、費用のためのトークン使用量をランタイムが報告しない）は、10 分後にもう一度試し、ノードのログに 1 回だけ書きます。
- **読み取り。** `GET /api/orgs/<組織>/outcomes/readings`（数字と同じくノードの管理者だけ）は、チームのプランが epic を狙わせた KPI が、その epic の出荷日の前後でどうだったかを返します。チームの view は完了した epic を限られた間（scrum harness では 30 日）しか載せないため、ノードは、狙われた epic が完了したと最初に見た日を `outcomes/<組織>.ships.jsonl`（同じディレクトリ、ファイルは `0600`。チーム、epic、時刻を持ち、数字は含みません）に書き、変更しません。数字と一緒に保管し、同じようにバックアップしてください。これがないと、チームの view から消えた epic の読み取りはできません。

## 組織を unit の形に移す

組織は、ルートが unit の形に移すまで、部署とチームで書かれています。unit は入れ子にできる区画で、ハーネスが動かす区画がチーム、ほかに組織の AI エージェントと、各 unit と組織の責任者があります。移行は署名つきの 1 つの版で、あとには戻せません（以後の版も unit の形で書かれます）。ルートのノードで実行します。

```sh
agency org-shape --org acme
```

このノードで動くチームのランタイムを読み、署名する内容を表示します。内容は、移行、各チームが挙げる AI エージェントごとの AI エージェント（名前を id にしたもので、組織にその id がすでにあるときはチームの id を前に付けます）、そして、チームのリーダーがその AI エージェントのとき、または人のときはチームの `people` が指す組織のメンバーのときに、そのリーダーを unit の責任者とすることです。この表示には、各 AI エージェントのランタイム上の名前、チーム、label を並べて示します。各値は引用符で囲み、引用符とバックスラッシュをエスケープするので、名前が自分の列を終わらせることはできません。label がメンバー、ポジション、外部の関係者の label に似ている（キリル文字の А をラテン文字の代わりに使うなど）、その label を含んでいる（`Owner (Alice)`）、またはラテン文字と別の文字体系の似た文字が混ざっている AI エージェントには、その下に警告を出します。最後の行には件数を示します（`org-apply` の表示も同じです）。AI エージェントの label は、組織のメンバー、ポジション、外部の関係者の label と同じ（大文字小文字と空白は無視）のとき、またはチームの `people` がそのランタイム上の名前を組織のメンバーに割り当てているときは、除外して理由を示します（label はランタイムが報告するもので、人に見せかけてはならないためです）。`agent-add` と `org-apply` も、そのような label を断ります。署名したあとで、作った各 AI エージェントについて、このノードの `config.json` のチームの `people` に項目を書きます（ランタイム上の名前をその id に対応させます。そのチームの `people` にその名前がまだないときだけです）。リーダーが unit の責任者になった場合に、チームのハーネスの食い違いとして印が付かないようにするためで、反映するにはノードを再起動します。署名の前に確認するので、ルートキーの確認は 1 回で済み、その確認の文言は、一覧がどれだけ長くても、削除とチームへの変更をすべて挙げます。別のノードで動くチームは読みません。そのノードの AI エージェントは `agent-add` か `org-apply` で足します。`--yes` は確認せずに署名し、`--plain` は移行だけを行います（AI エージェントも責任者も付けません）。

次の場合は、理由を添えて断られます。部署とチームが同じ id のとき（名前の変更はないので、別の id の部署を作り、古い部署の中身を移して、消します）、組織がすでに unit の形のとき、組織のノードに `unitShape` を持たないものがあるときです。最後の場合は、遅れているノードをすべて挙げます。そのノードを更新してから `agency sync` を実行し、もう一度試します。チームの id は移行しても変わりません。

unit の形になったあとは次のコマンドを使います。

- `unit-add --org acme --unit studio --label Studio [--parent product] [--head alice]` で、ハーネスが動かさない unit を足します。`unit-set` は `--label`、`--parent`（`--no-parent`）、`--head`（`--no-head`）を変え、`unit-remove` は何も持たない unit を消します。unit の入れ子は 16 段まで、組織の unit は 200 までで、超えると上限を挙げて断ります。
- `agent-add --org acme --agent app-lead --label "App lead" [--unit app]`、`agent-set`、`agent-remove` で、組織の AI エージェントを変えます。AI エージェントは鍵もアカウントも端末も持たず、署名も回答もしません。unit や組織の責任者になっている AI エージェントは、別の責任者を決めるまで消せません。
- `org-head --org acme --head alice` で組織の長を決めます。`--none` なら、ルートの人に任せます。
- 責任者は、組織の人か AI エージェントです。何も決める権限はなく、組織図で誰が誰に報告するかを示すだけです。
- 委任を使うと、組織のメンバーは、unit の下の変更を、毎回組織のルートキーを使わずに自分の鍵で署名できます（agency#684）。
  - `sequencer-key-set --org acme` は、ルートのノードに組織のシーケンサ鍵を作り、版に書きます。ノードは、unit の鍵が署名した版ごとに、この鍵で印を付けます。人の操作も組織のルートキーも要りません。鍵はデータディレクトリの外に置き、書き出しやバックアップには入れません。macOS では、ログインキーチェーンに専用の名前（「agency sequencer key」）の項目として置きます。この項目は、作った `agency` のバイナリだけが、キーチェーン自身の確認なしに読めます。同じ所有者の別のプログラムが、黙って読むことはできません。版に印を付けるときは、だれにも尋ねません（Touch ID も使いません）。Linux では専用のファイル（`~/.config/agency/sequencer-keys/`、ファイルの所有者だけが読めます）に置きます。macOS でもファイルに置きたいときは、鍵を作るときと、ノードを動かすたびに `AGENCY_SEQUENCER_KEYS_IN_FILES=1` を設定します。キーチェーンの項目とファイルは、互いを読みません。それ以外の環境では、`AGENCY_SEQUENCER_KEYS_IN_FILES=1` を設定しない限り断ります。`agency` を更新または作り直すと（署名の身元がないビルドは、キーチェーンから見て別のプログラムです）、キーチェーンは新しいプログラムに鍵を黙っては渡さなくなります。ノードは答えを待たないので、unit の鍵が署名した版には印が付かなくなり、`agency status` とエラーがその理由を示します。`sequencer-key-set --org acme` をもう一度実行してください。更新後のプログラムが自分で作った鍵を新しい版に書き、古い鍵は版が書けたあとで消します（キーチェーンが消させない古い項目はログインキーチェーンに残るので、キーチェーンアクセスで「agency sequencer key」を削除してください）。鍵を設定し直すと、置き換えた鍵と、書けなかった版のために作った鍵は、いつも消えます。
  - `unit-key-set --org acme --unit dev --account bob --public-key <鍵> --units 20 --agents 20` で、`dev` を bob の鍵に委任します。2 つの数は、その鍵が署名する版で `dev` の下に置ける unit の数と、`dev` の中に置ける AI エージェントの数の上限です。`unit-key-remove` は、版を作って委任を外します。
  - `unit-key-suspend --org acme --unit dev` は、なくしたかもしれない鍵のために、その鍵が署名したものにルートのノードが印を付けないようにします。すぐに効き、版は作りません。`unit-key-resume` で元に戻します。
  - 委任が名指しするメンバーや unit を消すと、委任を外すまで断られます。
  - メンバー自身のノードで `unit-key-create --org acme --unit dev` を実行すると、鍵を作り、その公開鍵を表示します。これをルートのノードの `unit-key-set` に渡します。鍵は組織のルートキーと同じように保管され、確認の表示には毎回その変更を、削除は必ず挙げて示します。キーチェーン（`rootKeys: keychain`）なら、署名のたびにあなたの操作を求めます。ファイルに置く場合は、所有者と同じ権限で動くプログラムが求めればそのまま署名するため、コマンドはそう伝え、Linux 以外では `AGENCY_UNIT_KEYS_IN_FILES=1` を設定しない限り断ります。
  - その後 `unit-apply --org acme --unit dev --file changes.json` で、`dev` の下の変更の一覧をその鍵で署名し、ルートのノードに送ります。ファイルの形式は `org-apply` と同じです。ルートのノードは印を付けて送り出し、その側では組織のルートキーも確認も使いません。ルートのノードに新しい版があれば、あなたのノードはそれを取り込み、変更を 1 回だけ署名し直します。古いリリースのルートのノードは、受け付けないと答えます。
- `dept-add`、`dept-set`、`dept-remove`、`team-add`、`team-dept`、`team-set`、`team-move`、`team-plan`、`team-remove` は、どちらの形でもそのまま使えます。unit の形では、チームを別のチームの下に置けます（`team-dept --dept <チームの id>`）。
- `org-apply --org acme --file changes.json` は、あとの組織替えのために、変更の一覧を 1 つの版として適用します。全部か、何もしないかのどちらかで、組織が断る変更が 1 つでもあれば何も書きません。ファイルは JSON で、書かなかった項目はそのままになり、`null` で空にできます（新しい unit と AI エージェントには `label` が要ります。ハーネスが動かす unit は、label、parent、head を変えられ、動く場所は `team-move` で変えます）。

  ```json
  {
    "units": [ { "id": "studio", "label": "Studio", "parent": "product", "head": "alice" } ],
    "agents": [ { "id": "planner", "label": "Planner", "unit": "studio" } ],
    "head": "alice",
    "remove": { "units": [], "agents": [] }
  }
  ```

  消す指定は最後に処理するので、1 つのファイルで、AI エージェントから責任者を外して、その AI エージェントを消せます。
- `config.json` のチームの `people` には AI エージェントを書けます。チームのハーネスがリーダーと呼ぶ相手を、組織図が示せるようにするためです。

チームのランタイムが、unit の責任者と別の人をリーダーとして挙げたとき、または unit に責任者がいないのにリーダーを挙げたときは、`agency status` が組織の下に、直すコマンドとともに表示します。ノードが定義を書き換えることはありません。組織の定義が優先され、組織図は責任者を描きます。

## ノードの更新

```sh
cd ~/src/agency
git pull
(cd web && npm ci && npm run build)
cargo build --release -p agency-node
cp target/release/agency ~/.local/bin/agency.new && mv ~/.local/bin/agency.new ~/.local/bin/agency
launchctl kickstart -k gui/$(id -u)/local.agency.node
```

Linux では、最後の行の代わりにユニットを再起動します。`systemctl --user restart agency-node` です。
リリースビルドを使っているなら、新しい tarball を展開し、「リリースビルド」と同じ方法でバイナリを置いてから、ユニットを再起動します。
macOS では、`scripts/deploy-macos.sh` がこれらの手順を行い、最後に確認し、失敗したら元に戻します。

```sh
scripts/deploy-macos.sh --agency ~/.local/bin/agency --dir ~/.agency --label local.agency.node
```

- スクリプトのあるリポジトリから、Web クライアントとノードをビルドします。コミットしていない変更がある作業ツリーは断ります（`--allow-dirty` で許可できます）。はじめに、新しいバイナリが使い捨てのデータディレクトリで起動して応答することを確かめます（ポート 4790、または `SMOKE_PORT`。`--skip-preflight` でこの確認を省けます）。`--binary <ファイル>` を付けると、ビルドせずに、用意したバイナリをデプロイします。
- 新しいバイナリを 1 回の名前変更で置き換え、置き換えられた側は隣に `agency.previous` として残します。動いているノードは、再起動するまで、起動したときのファイルを使い続けます。
- ジョブを再起動し、新しいプロセスが `listen` のアドレス（別の場所は `--url` で指定）で応答するのを、最長 60 秒（`--timeout`）待ちます。そのプロセスがさらに 5 秒（`--settle`）動き続けることも確かめます。起動してすぐ止まるノードを、正常と取り違えないためです。
- 応答しなければ、前のバイナリを戻し、ジョブをもう一度再起動して、もう一度確かめます。終了コードで結果がわかります。0 はデプロイ成功、1 は未デプロイで、前のバイナリが戻って応答している状態、2 は未デプロイで、前のバイナリも応答しない状態です（すぐノードを見てください）。
- `--rollback` は、置いてあるバイナリと前のバイナリを入れ替え、同じように再起動して確かめます。2 回実行すると元に戻ります。

ジョブは先に読み込んでおく必要があります（「launchd で動かす」を参照）。スクリプトはデータディレクトリにもジョブのファイルにも触れません。同時に動かせるデプロイは 1 つだけです。

データディレクトリには手を加えません。
ノードは起動のたびに書き込み用のトークンを作り直すため、開いていたページは次の書き込みの前に一度読み込み直します。

### 版の違うノード間の署名付き読み取り

同じ組織のノードは、署名付き読み取りでお互いを読みます。このリリースのノードは、相手が `readAudience` を持つと知ったあとは、特定のノードのための読み取りを作ります（そのノードの id も署名に含めます）。受け取るノードは、自分の名前が入っている読み取りだけを受け付けます。ノードはどの順番で更新してもかまいません。古いノードとは、これまでどおりの形で読み合います。ただし次の点に注意してください。

- あるアカウントから、自分の名前が入った読み取りを一度受け取ったノードは、そのアカウントの古い形の読み取りを、それ以後は受け付けません。1 つのアカウントがノードを 2 つ持っていて（たとえば Mac に 1 つ、別のマシンに 1 つ）、片方だけを更新すると、もう片方から更新済みのノードへの読み取りは、そちらも更新するまで拒否されます（拒否するほかの読み取りと同じく、ノードは `404` で答えます）。更新済みのノードは、理由をログ（`agency logs`）に書きます。`a read signed by alice that names no node; …` という行です。
- 更新するまで古いほうのノードを通したいときは、拒否しているノードの `config.json` にそのアカウントを書いて、再起動します。

  ```json
  "federation": { "unboundReadAccounts": ["alice"] }
  ```

  2 つとも更新できたら、この行は消してください。`readAudience` を持たないリリースに戻したノードのアカウントにも、同じ行が使えます。このような読み取りを受け取ったアカウントは、ノードのデータディレクトリの `bound-readers.json` に残るので、再起動しても元に戻りません。`agency status` にも一覧が出ます。
- 組織のすべてのノードを更新したら、各ノードに `"federation": { "requireReadAudience": true }` を設定すると、どのアカウントの古い形の読み取りも断ります。設定しないあいだは、古い形で作られ、そのアカウントが初めてノードの名前を入れる前に盗み見られた読み取りは、そのノードで再送できてしまいます。`requireReadAudience` を使うには、`url` がこのノードの origin を `https://<ホスト名>[:<ポート>]`（ループバックアドレスなら `http://`）の形で書いたものである必要があります。そうでないと、ノードは起動を断ります。

### 計測

ノードは、受けたすべてのリクエストの時間を計り、数字を `~/.agency/metrics/` に、UTC の日ごとに 1 ファイル、30 日分書きます。ノード自身のデータで、このマシンの中にだけあります。取りに来る（下のスクレイプ）ときのほかは、外には出ません。リクエストは、一致した route の名前（`GET /api/orgs/{org}/teams/{team}/usage`。id の入った path ではありません）で数えられ、どの route にも一致しないものは `unmatched` の 1 つの系列になり、本文、トークン、クエリ、アドレスは残りません。ノードの管理者は次のように読みます。

```sh
curl -s 'http://127.0.0.1:4400/api/metrics?days=1' | python3 -m json.tool | head
curl -s http://127.0.0.1:4400/metrics            # Prometheus が読むテキスト（ノードの起動から）
```

- `GET /api/metrics?days=<1 から 30>&kind=&name=` は、系列（route、ノードが行う呼び出し、クライアントが報告したもの）ごとに、呼び出しの数、そのうちエラーの数、中央値と 95 パーセンタイルと 99 パーセンタイルをミリ秒で返します。7 日までの範囲では時間ごとにも返します（`hourBuckets=1` を付けると、各時間のバケットも返します。画面が複数の系列の時間を足して全体のパーセンタイルを読むためで、答えは約 1.7 倍の大きさになります）。パーセンタイルは、そのバケットの**上限**です（1、2、5、10、25、50、100、250、500、1000、2500、5000、10 000、30 000 ms）。「p95 100」は、100 ms 以下という意味です。答えには、性能の予算が当てはまる系列（ノード自身の状態から答える読み取り。参照環境で 95 パーセンタイルが 100 ms 以下）と、予算そのものも入ります。
- ノードを自分の数字で縛るには、`config.json` に objectives を書いて、ノードを再起動します: `"metrics": { "objectives": [ { "group": "teams", "p95Ms": 200 } ] }`。`group` は `desk`、`teams`、`usage`、`evaluation`、`outcomes`、`devices`、`push`、`federation`、`metrics`、`other` のどれか（答えの各系列に、その group が書かれます）で、`p95Ms` は 1 から 30 000 です。範囲外の値があると、ノードは起動時に止まり、どれかを伝えます。`GET /api/metrics` は、それぞれについて、聞かれた日数で `met`（95 パーセンタイルが目標以内）、`notMet`（95 パーセンタイルのバケットの時間がすべて目標を超えている）、`undetermined`（目標がそのバケットの内側にあり、測定からは言えない）、`unknown`（その範囲に呼び出しがない）を、そのバケットの上限とともに返します。group 全体についての答えで、kind や name で絞った答えには付きません。
- `agency metrics [--days n] [--kind serve|call|client] [--name <名前>] [--json]` は、同じものを表にして、ファイルから出力します。ノードが止まっていても、鍵なしで動きます。`<=100` は 100 ms 以下（バケットの上限）、`>30000` は最後の境界より遅いこと、BUDGET の列は、性能の予算が当てはまる読み取りについて `ok` か `OVER` です。動いているノードは数字を 1 分に 1 回書くので、直近の 1 分は `GET /api/metrics` にだけあります。
- Web クライアントとアプリは、自分の呼び出しにかかった時間を `POST /api/telemetry` でノードに報告します（1 分ごとにまとめて）。設定は要りません。聞くのはノードの管理者のクライアントだけで、ノードのものでない route は捨てます。数字は `GET /api/metrics` の `client` 系列に出るので、ノードがかかった時間と並べて、人が待った時間を見られます。Web クライアントは、自分を配ったノードに報告します。アプリが報告するのは自分のホームノードだけなので、ノードが持つのは、そのノードをホームノードにしているアプリの数字です。報告するのは iPhone のアプリで、Mac のアプリは報告しません（ノードは系列を `web` か `ios` の名前で分けます）。報告する機能が入る前の版のアプリは、何も送りません。この route を持たないノード（404）に当たったアプリや、ノードの管理者ではないとノードに言われた（403）アプリは、開き直すまで報告をやめます。ノード自身の `serve` と `call` の系列は、報告がなくても揃っています。
- ノードの管理者だけが読めます。直接のローカルのリクエスト、またはノードの管理者として Access にサインインしたものです。Access が入れた他の人は 403 になります。`/metrics` は、ノードのあるマシンの上でだけ読めるので、Prometheus はそこで取りに来ます（トンネル経由ではありません）。
- `serve` 以外のコマンドは、データディレクトリに何も記録しません。ディレクトリに書けないノードは、持っているものをメモリに保ち、あとでもう一度試します。

### 決定の記録

チームのノードは、そのチームに適用した決定の記録を、長く残します。決定の写しがまだ拒否される 1 週間が過ぎたあとでも、「このリクエストを誰が、どの端末から、いつ決めたか」に答えられるようにするためです。設定は要りません。ノードは決定を適用するたびに、データディレクトリの `audit/<org>/<team>/` に書きます（UTC の日ごとに 1 ファイルで、追記だけです）。読めるのはノードのアカウントだけです。ノードで読むには:

```sh
agency decisions --org acme --team app --since 2026-11-01T00:00:00Z
agency decisions --org acme --team app --json | jq 'select(.member == "bob")'
```

1 行には、決定を適用した時刻、種類、リクエストまたはチケット、メンバー、署名した端末、代理で回答した場合はそのポジションまたは外部の相手が入ります。何を決めたかは入りません。決定の本文と選択は、オンにしたときだけ残します。`config.json` に書いて、ノードを再起動します。どちらのフィールドも省けます。範囲外の値があると、ノードは起動時に止まり、どれかを伝えます。

```json
"audit": { "keepDays": 365, "keepText": false }
```

| フィールド | 意味 | 値 | 既定値 |
|---|---|---|---|
| `keepDays` | 1 日分の行を残す日数。それより古い日のファイルは、次の行を書くときにまるごと削除されます | 1 から 3650 | 365 |
| `keepText` | 行に決定の本文と選択も入れるか | `true`、`false` | `false` |

行を書けなかったとき（ディスクが満杯など）も、決定は有効のままで、ログに書きます（`agency logs --event audit`）。その行は記録から欠けます。記録があるのは、チームを動かしているノードだけです。ほかのノードで動くチームの決定は、そのノードが持ちます。

### ログ

ノードは、動いているあいだに伝えるべきことを `~/.agency/logs/node.jsonl` に、1 行に 1 つの JSON オブジェクトとして書きます。

```json
{"ts":"2026-11-26T04:55:22.123Z","level":"warn","event":"runtime","message":"team acme/app: the team runtime fails: …"}
```

- `ts` は UTC です。`level` は `error`、`warn`、`info`、`debug` のどれかで、`logging.level` で変えない限り、ノードは `info` とそれより緊急なものを書きます。
- `event` は行を書いた部分の名前で、`start`、`runtime`、`refused`、`access`、`usage`、`push`、`placement`、`replicas`、`requests`、`outbox` のどれかです。`message` はノードについての文で、リクエストの本文、トークン、クエリ文字列は入りません。
- ファイルが `maxSizeMib` を超えると、ノードはそれを `node-<UTC の時刻>.jsonl` として閉じ、新しいファイルを始めます。閉じたファイルのうち `maxAgeDays` 日より古いものと、新しい `maxFiles` 個より前のものは、ノードの起動時と、ファイルを閉じるたびに削除されます。ファイルを読めるのはノードのアカウントだけです。
- ターミナルで動かすと、ノードは各行をそこにも表示します。ファイルに書けないときは、行は標準エラー出力へ行きます。launchd や systemd の下では、それが `serve.log` です。

`agency logs` は、閉じたファイルも含めてファイルを読み、ノードが止まっているときも、アカウントの鍵なしで、古い順に行を表示します。

```sh
agency logs --since 1h --level warn          # 直近 1 時間の warn と error
agency logs --event runtime                  # 1 つの部分だけ
agency logs --json | jq 'select(.event == "push")'   # ファイルにあるままの行
```

`--since` は整数と `s`、`m`、`h`、`d` のどれか（`90s`、`30m`、`2h`、`1d`）です。`--level` は、そのレベルとそれより緊急なものを残します。`--event` は 1 つの event を残します。ノードが書いている途中でクラッシュしたファイルの最後の行のように、1 行として完全でない行は飛ばします。

`config.json` に書いて、ノードを再起動します。どのフィールドも省けます。範囲外の値があると、ノードは起動時に止まり、どれかを伝えます。

```json
"logging": { "level": "info", "maxSizeMib": 20, "maxAgeDays": 14, "maxFiles": 50 }
```

| フィールド | 意味 | 値 | 既定値 |
|---|---|---|---|
| `level` | 書く行のうち、いちばん緊急でないレベル | `error`、`warn`、`info`、`debug` | `info` |
| `maxSizeMib` | ファイルを閉じるサイズ（MiB） | 1 から 1024 | 20 |
| `maxAgeDays` | 閉じたファイルを残す日数 | 1 から 365 | 14 |
| `maxFiles` | 残す閉じたファイルの数 | 1 から 1000 | 50 |

`serve.log` には、launchd や systemd が受け取るものが残ります。ノードの起動時に表示される行、ノードを止める失敗の行、クラッシュです。小さく、ローテーションはされません。

## トラブルシューティング

### ログの行

ノードは `~/.agency/logs/node.jsonl` に次の行を書きます。表は各行を、ターミナルと `serve.log` が表示する `agency: <message>` の形で示します。`node.jsonl` では、`agency: ` のあとの文が、その行の `message` です。`cannot listen` と、ノードを止める失敗の行は、`serve.log` にだけあります。

| 行 | 意味 |
|---|---|
| `Node running: <url> (listening on <address>)` と `Web client: …` | ノードが起動しました。 |
| `agency: cannot listen on 127.0.0.1:4400: Address already in use` | ほかのプロセスがポートを使っています。launchd と systemd は 10 秒ごとに起動し直します。`lsof -nP -iTCP:4400 -sTCP:LISTEN` でどのプロセスかわかります。 |
| `agency: team acme/app runs on this node (…), but the org places it at …` | ノードの `url` が変わっています。行に書かれた `agency team-move` を実行します。書き方だけの違い（ホスト名の大文字小文字、既定のポート）なら、ほかは何も変わりません。実際に名前を変えた場合は、それより前に行い、まだ届いていない決定は断られるので、もう一度行います。 |
| ノードが起動せず、`access.<フィールド> …` または `oidc.<フィールド> …` と言う | その設定のそのフィールドが正しくありません。`config.json` で直します。 |
| ノードが起動せず、`access and oidc are both set …` と言う | どちらか一方だけを残します。 |
| `agency: the access appId is malformed (…)` | `appId` を直します。`access` のほかの部分は有効ですが、アプリのサインインは使えません。 |
| アプリのサインインのシートに `this node signs the app in only through the universal link of its own host; the custom scheme is off (access.allowSchemeSignIn)` と出て、ノードが `via=scheme` に `400` を返した | ノードのホスト名が、アプリのビルドの関連ドメインに入っていないため、アプリがカスタムスキームを求め、ノードが既定で断っています。自分でアプリをビルドするなら、ビルドの `AGENCY_ASSOCIATED_HOST` にそのホスト名を入れます。そうでなければ、`access` の中の `appId` の隣に `"allowSchemeSignIn": true` を設定します（危険は、設定を説明している箇所で確認してください）。 |
| `agency: refused an Access request (no Access token)` | Access のサインインがないリクエストが Cloudflare から届きました。Bypass が二つのパス以外にも及んでいるか、ホスト名の前に Access がありません。 |
| `agency: refused an Access request (wrong audience)` | `audience` がアプリケーションの AUD タグと違います。 |
| `agency: refused an Access request (wrong issuer)` | `teamDomain` が自分のチームドメインと違います。 |
| `agency: refused an Access request (expired)` または `(not valid yet)` | サインインの期限が切れたか、このマシンの時計がずれています。 |
| `agency: refused an Access request (cannot fetch the Access certs: …)`、`(unknown signing key)`、`(the signature does not match)` | ノードが `teamDomain` から Access の鍵を取得できないか、トークンがこのチームドメインのものではありません。 |
| `agency: team acme/app: the team runtime fails: …` | チームランタイムが動かないか、5xx を返しました。行の残りに理由があります（下の応答の表を参照）。失敗し始めたときに 1 回書かれ、そのあとは理由が変わったときだけ書かれます。 |
| `agency: team acme/app: the team runtime answers again` | 失敗していたランタイムが、また応答するようになりました。 |
| `agency: refused GET /fed/v1/…: …` | ほかのノードからのリクエストを拒否しました。行に理由が書かれます（たとえば「a read signed by bob at …, 400 seconds behind this node's clock; check the clocks」）。相手には「not found」としか返していません。この種の行は 1 分に 20 行までで、それを超えた分は件数だけを 1 行で書きます。メンバーの正しい署名がある要求の拒否は、必ず書かれます。 |
| `agency: push notifications are off: …` | `push` のキーを読めません。通知は送られません。 |
| `agency: a push notification was not sent: …` | APNs、またはブラウザのプッシュサービスが通知を受け付けませんでした（行には、プッシュサービスのホスト名とステータスが出ます。通知の中身は出ません）。調べるたびに、その宛先だけに、1 日のあいだ再送します。 |
| `agency: web push is off: …` | `webPush` の設定か鍵のファイルが使えません（`extraHosts` にホスト名でないものがある、`subject` が `mailto:` か `https://` のアドレスでない、ほかのアカウントが読める鍵のファイル）。ブラウザには何も送られません。 |
| `agency: usage of "<id>" could not be read: …; trying again in <n> minutes` | その資金源の収集に失敗しました。理由が続きます（ログインが見つからない、トークンの期限切れ、トークンの拒否、サービスの不調）。最後の使用量ファイルは残ります。トークンが期限切れのときは、ノードが `claude` を実行して更新します（「使用量を読む」を参照）。理由がログインの拒否なら、その資金源の設定ディレクトリでログインし直すと、次の読み取りは成功します。続いて `agency: usage of "<id>" is read again` が出ます。 |
| `agency: re-reading the replicas failed: …`、`agency: checking for new requests failed: …`、`agency: retrying the outbox failed: …` | ノードがデータディレクトリに書き込めませんでした（ディスクがいっぱいなど）。ほかのノードに届かないことはログに出ません。送信待ちのものは `agency status` に、ほかのノードにあるチームの写しをいつ読んだかは Web クライアントに表示されます。 |
| `agency: team acme/app: a command the team runtime runs was not found: …` | チームランタイムが実行するコマンド（`gh` や `node` など）が、launchd の LaunchAgent や systemd のユニットの `PATH` にないため、ランタイムが失敗しました。ターミナルで `command -v` を使って確かめ、それらが動くターミナルから「launchd で動かす」または「systemd で動かす」のスクリプトを実行し直して、再起動します。この行は `the team runtime fails: … ENOENT` の行に続いて出ます。 |
| `agency: <メッセージ>` のあとノードが止まる | `config.json` を読めないなどの理由で起動できませんでした。launchd と systemd は 10 秒ごとに起動し直します。 |

### ノードの応答

ブラウザや `curl` で見えるノードの応答では、`error` に何が起きたかが書かれます。

| 応答 | 意味 |
|---|---|
| `503` `cannot start the team runtime: No such file or directory` | `config.json` に書かれたパス（`teams[].runtime.command`）にチームランタイムのコマンドがありません。 |
| `503` `the team runtime did not answer within 20 seconds` | チームランタイムが止まっているか、応答が遅すぎます。 |
| `503` `the team runtime did not write an agency-runtime/1 response (…): …` | チームランタイムが失敗しました。応答の末尾は、チームランタイムが標準エラーに書いた内容です。launchd の LaunchAgent や systemd のユニットの `PATH` にツールがないことがよくある原因です。 |
| `421` `wrong host` | `127.0.0.1:<ポート>` か `localhost:<ポート>` 以外のアドレスでページを開いています。 |
| `403` `the Client API is local only` | ほかのマシンからのリクエストが、Cloudflare を通らずにノードへ届きました。 |
| `403` `missing or wrong write token` | ページがノードの最後の起動より前に開かれたものです。読み込み直してください。 |
| `403` `only the node's owner may decide` | `ownerEmail` 以外のメールアドレスで Access にサインインしているか、OpenID Connect のプロバイダで `ownerSubject` 以外の `sub` でサインインしています。 |
| `403` `this sign-in is not the node's owner or a guest of it` | `ownerEmail` でもゲストでもなく、使える申請リンクのアドレスでもないメールアドレス、またはサービストークンで Access にサインインしています。または、OpenID Connect のプロバイダで、`ownerSubject` ではない `sub` と、ゲストのものではない、またはトークンが確認済みと示していないメールでサインインしています。 |

## チームランタイム

ノードはハーネスのファイルを読みません。ただし `agency talk-check`（下記）は、読むだけの目的で読みます。
チームごとにチームランタイムのコマンド（`SCRUM_STATE_DIR` にチームの状態ディレクトリを設定した `<scrum> runtime`）を実行し、agency-runtime/1 でやり取りします。
詳細は [protocol.md](protocol.md#agency-runtime1) にあります。
ハーネス自体の準備は、ハーネスの手順に従ってください。
ノードがハーネスに求めるのは次のことです。

- agency-runtime/1 の `describe`、`view`、`decide` に答えるコマンド。コストの画面を使うなら `tokenUsage` にも答えます。どの呼び出しにも 20 秒以内に答える必要があります。
- `team-add --state-dir` に渡したものと同じ、チームの状態ディレクトリ。
- チームランタイムが呼ぶすべてのツール（scrum のハーネスなら `node` と `gh`）が、launchd の LaunchAgent や systemd のユニットに書かれた `PATH` から見つかること。見つからないコマンドがあるとランタイムが止まり、ノードのログがそう伝えます。
- 自分あてのリクエストは、`to` を省くか `owner` にすること。自分のほかにメンバーがいない組織では、すべてのリクエストが自分あてになります。自分を待っているメンバーは、`waitingOn` が `{ "kind": "person", "person": "owner" }` になります。

ノードは動いているあいだ、30 秒ごとと、ページがチームを読むたびに、チームランタイムにビューを問い合わせます。

### チームの AI エージェントへのメッセージを有効にする前に

チームのノードで、次にホームノードで `agency talk-check --org acme --team app` を実行すると、チームの AI エージェントへ最初のメッセージを送る前の確認をまとめて行います。何も変えません。各行は、`passed`（合格）、何をすべきかを添えた `FAILED`（不合格）、どこで確認できるかを添えた `not here`（ここでは確認できない）、プログラムでは代われない手順の `by hand`（手で行う）のどれかです。不合格が 1 つでもあれば、コマンドは失敗します。

- **チームの `talk`：** 書かない（ハードウェアの鍵のみ）か、`["hardware"]`。チームへのメッセージをすぐ止める方法は `by hand` の行が示します。最初の本当のメッセージの前に一度試してください。
- **実際のマシンで手で行うこと：**
  - `scrum install` のあと、メンバー全員のセッションを再起動する。
  - スマートフォンから 1 往復する（AI エージェントのセッションに枠が現れ、返信が戻る）。
  - トークンに見える作り物の文字列を含む返信が、保留と表示される。
  - ブラウザからのメッセージが、鍵の保管場所の理由とともに未配達と表示される。
  - 離席中の AI エージェントへのメッセージが、1 時間後に期限切れと表示される。
- **組織のルートキー：** キーチェーンにあり、あなたの操作を求めること。このノードのアカウントの鍵ではないこと。これはルートのノードで確認します。そして **あなたのスマートフォン** が `hardware` の端末として追加されていること。その接続コードをスマートフォンの表示と見比べます。
- **ノード自身が見つけたハーネス：**
  - パスは、チームの `SCRUM_STATE_DIR`（なければ `~/.claude/scrum`）と `SCRUM_RUNTIME_SOCKET`（なければハーネスのパッケージ内の `.runtime.sock`）から決めます。
  - `runtime.talk` は、ハーネスの `config.json` から読みます。
  - どちらも、チームランタイムの答え（`talkSettings`）と比べます。別のチームの代わりに答えるランタイムは不合格になります。
  - `talkSettings` に答えない古いハーネスは不合格になります。その `config.json` の行は、答えるまで `not here` になります。ここで読んだとおりにハーネスがファイルを読むと確かめる手段がないからです。
  
  固定する値は、このノードが信頼する組織のルートキーと、チームの所有者・組織・チームです。`custody` は `["hardware"]` のままにします。
- **ガード：** ハーネスがフックを入れる Claude Code の各 `settings.json`（`claudeConfigDirs`、または `SCRUM_SETTINGS`）で、ハーネスの PreToolUse フックが `Edit`、`Write`、`MultiEdit`、`NotebookEdit` を挙げていること。
- **ハーネスのパッケージ：** すべてのメッセージを確かめる場所です。中のファイルとディレクトリがすべてノードを動かす OS アカウントの所有で、グループやほかの人が書き込めないこと。umask が 002 のマシンでは、クローンしたばかりのものはこれに不合格になるので、`chmod -R go-w` してください。パッケージの外へのリンクはたどり、その先のディレクトリも中まで調べます。
- **上のディレクトリ：** ハーネスのパッケージ、状態ディレクトリ、このノードのデータディレクトリの上にあるディレクトリを、設定どおりのパスとリンクをたどった先のパスの両方で `/` まで調べます。どれもノードを動かす OS アカウントか root の所有で、スティッキービットがない限り（`/tmp` にはあります）グループやほかの人が書き込めないこと。書き込める人は、別のディレクトリと入れ替えられるからです。
- **権限：** このノードのデータディレクトリ、ハーネスの状態ディレクトリ、`talk/`、ソケットのディレクトリは 0700、`config.json` とソケットは 0600（それより厳しくてもよく、グループやほかの人のビットがあるときだけ不合格）で、どれもノードを動かす OS アカウントの所有であること。リンクはたどり、リンク先で判断します。まだ作られていない `talk/` や、ランタイムが常駐していないときのソケットは、不合格にせずそう伝えます。
- **バージョン：** このノードのリリースと、このノードが最後に読んだ組織のほかのノードのリリース（`agency sync`）、そしてそれぞれが `agentMessages` を持つかどうか。
そのため、`view` は軽い処理にしておく必要があります。

アプリからチームの AI エージェントにメッセージを送るには、[チームの AI エージェントに話しかける](talk.ja.md)を参照してください。どの端末から送れるか、チームでオンにする方法とオフに戻す方法を説明しています。
