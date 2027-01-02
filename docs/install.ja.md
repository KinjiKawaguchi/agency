# ノードのインストール

この文書では、Agency のノードを Mac か Linux のマシンにソースから、またはリリースビルドからインストールし、launchd の LaunchAgent か systemd のユニットとして動かし、署名に使う最初のブラウザを登録するまでを説明します。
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

ソースからビルドする代わりに、リリースビルドを使えます。リリースごとに、macOS 用（Apple シリコンの `arm64` だけ）と Linux 用（`x86_64` と `arm64`）のビルドがあります（`uname -m` は、`x86_64` か、Linux の arm64 では `aarch64` を表示します）。Intel の Mac 向けのリリースビルドはないので、[ソースからビルド](#ソースからのビルド)してください。Linux のビルドには glibc 2.34 以降が必要です。Debian 12 以降と Ubuntu 22.04 以降なら Debian パッケージを入れられます。リリースの作り方は [releasing.md](releasing.md) にあります。

#### ファイルを誰が作ったかを確かめる

リリースは、含むすべてのファイルの SHA-256 を `SHA256SUMS` に載せ、このリポジトリのリリースワークフローがその一覧に署名します（Sigstore を使い、鍵はどこにも置きません。署名は [cosign](https://docs.sigstore.dev/cosign/) で確かめます）。ダウンロードしたファイルの横にある `.sha256` は、ダウンロードが欠けていないことを示すだけです。リリースのファイルを変えられる人は、そのファイルも変えられるからです。署名された一覧は、誰がそのファイルを作ったか、そしてリリースにあるのがそのファイルであることを示します。ダウンロードしたものに合わせて 3 つの値を設定し（`<owner>/<repo>` はこのリポジトリです）、一覧とその署名をファイルと一緒にダウンロードして、確認を実行します。

```sh
repo=<owner>/<repo>
tag=v1.2.3                                  # リリース
file=agency-1.2.3-linux-x86_64.tar.gz       # ダウンロードしたファイル
gh release download "$tag" --repo "$repo" --pattern SHA256SUMS --pattern SHA256SUMS.sigstore.json --pattern "$file"
cosign verify-blob SHA256SUMS \
  --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp "^https://github\.com/$repo/\.github/workflows/release\.yml@refs/heads/main\$" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-github-workflow-repository "$repo" \
  --certificate-github-workflow-ref refs/heads/main
grep -Fx "# agency release $tag" SHA256SUMS
awk -v file="$file" '$2 == file' SHA256SUMS | sha256sum --check      # Mac では shasum -a 256 -c
```

確認は、署名したワークフローに加えて、署名した実行がこのリポジトリの `main` のものであることも指定します。合格すると、cosign が `Verified OK` を出し、自分のタグを含む行 `# agency release v1.2.3` が表示され、`<ファイル>: OK` が出ます。どれかのコマンドが別の出力をしたり、何も出さなかったり、失敗したりしたら、そのファイルをインストールしないでください。2 つ目の行は、署名された一覧が作られたリリースを示します。ダウンロードしたバージョンと同じでなければなりません。古いリリースの一覧を新しいリリースのファイルの横に置く、という差し替えを見つけるためです。cosign 2 では `verify-blob` に `--new-bundle-format` が必要です（[releasing.md](releasing.md) の「Checking a release」）。

`# agency release <tag>` の行は、v0.9.0 より後に作られたリリースの `SHA256SUMS` にあります。v0.9.0 とそれ以前のリリースでは、`cosign` と `awk` のコマンドだけを実行し、バージョンはファイル名（`agency-<バージョン>-...`）から取ってください。Mac では最後のコマンドを `shasum -a 256 -c` で実行します。システムの `sha256sum` は、標準入力から一覧を読めないからです。

macOS のビルドもリリースワークフローが作り、v0.9.0 より後に作られたリリースの `SHA256SUMS` に載っています。上のとおりに確かめてください（Mac では `shasum -a 256 -c` を使います）。v0.9.0 とそれ以前のリリースの macOS のファイルは一覧に載っておらず、`.sha256` はダウンロードが欠けていないことを示すだけです。それらのリリースで動かすものを誰が作ったかを知るには、[ソースからビルド](#ソースからのビルド)してください。

#### Debian パッケージ（Linux）

Debian とその派生ディストリビューションでは、まず使っているアーキテクチャ向けのパッケージを入れます。`agency` は `/usr/bin/agency` に、この文書とライセンスは `/usr/share/doc/agency/` に入ります。システムサービスは入らず、アカウントも作りません。

1. リリースから `.deb` をダウンロードします（上の確認が、一覧と一緒にダウンロードします。`file=agency_<バージョン>_<arch>.deb` で、`<arch>` は `amd64` か `arm64` です）。
2. 上のとおりに確かめてから、インストールします。

```sh
sudo apt install ./agency_*.deb
agency --version
```

次に、[systemd で動かす](#systemd-で動かすlinux)の手順で systemd の個人用ユニットを作ります。そのときは `/usr/share/doc/agency/systemd-unit.sh` を使い、`--agency /usr/bin/agency` を指定してください。
新しいダウンロード済みパッケージに `sudo apt install ./agency_*.deb` を実行すると、その場でアップグレードできます。`sudo apt remove agency` を実行しても、`~/.agency` と systemd の個人用ユニットは残ります。

#### tarball（macOS または Linux）

1. お使いのマシンに合った tarball を、リリースからダウンロードします（上の確認が、一覧と一緒にダウンロードします。`file=agency-<バージョン>-<os>-<arch>.tar.gz` で、`<os>` は `macos` か `linux` です）。
2. 上のとおりに確かめてから、展開し、前の節と同じ方法でバイナリを置きます。

```sh
tar xzf agency-*.tar.gz
mkdir -p ~/.local/bin
cp agency-*/agency ~/.local/bin/agency.new && mv ~/.local/bin/agency.new ~/.local/bin/agency
```

tarball には、ノードをサービスとして動かすスクリプト（macOS では `launchd-plist.sh`、`deploy-macos.sh`、`sign-macos.sh`、Linux では `systemd-unit.sh`。[launchd で動かす](#launchd-で動かす)と[systemd で動かす](#systemd-で動かすlinux)を参照）、この文書、ライセンスも入っています。バイナリには Web クライアントがすでに入っています。

リリースの macOS ビルドは、チームの Developer ID の証明書で署名し、Apple の公証を受けています。公証を受けたビルドは、ブラウザでダウンロードしても、そのまま動きます。初めて動かすときは Apple のサービスに問い合わせるので、Mac がネットワークにつながっている必要があります。公証を受けているかは `spctl --assess --type install -vv agency` で確かめられます。公証を受けたものは `accepted` と `source=Notarized Developer ID` が表示され、署名のないものは `rejected` と表示されます。`--type execute` ではなく `--type install` を使ってください。`execute` はアプリ向けで、この単体の実行ファイルには、公証を受けていても `rejected (the code is valid but does not seem to be an app)` と表示され、`source` の行は出ません（macOS 26.2 で確認）。`codesign -dv --verbose=2 agency` は誰が署名したか（`Authority=Developer ID Application` と `Timestamp`）を表示しますが、署名だけで公証を受ける前のビルドでも同じように表示されます。この行が表示されないビルド（v0.26.0 とそれより前のリリース。[releasing.md](releasing.md) を参照）は、署名も公証もしていません。ブラウザでダウンロードしたファイルは macOS が隔離し、そのままでは開けません。`xattr -d com.apple.quarantine ~/.local/bin/agency` で印を外してください（`gh release download` と `curl` では印は付きません）。

## ローカル専用のノード

ローカル専用のノードは、1 台のマシンの中だけで動きます。
待ち受けるのは `127.0.0.1` だけなので、Web クライアントはそのマシンでしか開けず、ノードもそのマシンからのリクエストしか受け付けません。
ほかのノードとは行き来がなく、トンネルも Cloudflare もプッシュ通知も使いません。

[ノードが保存するもの](data.md)（英語）に、ノードが書くすべてのファイル、その中身、保存期間、消し方、鍵、マシンの外に出るものをまとめています。
ノードが保存するものはすべてデータディレクトリの中に残ります。
ここまでがノードの境界です。チームを動かすハーネスはその外にあります。ハーネスは、チームのボードを `gh` で読み書きします（宛先は `host` 設定に書いたホスト名で、指定がなければ github.com です）。ハーネスが起動するエージェント（Claude Code のセッション）は、チームの作業の内容を含むプロンプトを、モデルの提供元に送ります。ノードはその通信を運ばず、見ることもできません。会社の規則が、モデルの提供元や GitHub に作業を見せることを許さない場合は、チームを始める前に決めてください。

### ノード、組織、チームを作る

```sh
agency init --account alice --label "Alice" \
  --url http://127.0.0.1:4400 --listen 127.0.0.1:4400 \
  --scrum "$(command -v scrum)"
```

チームはこのノードの上で、ノード自身のループバックアドレスに置かれます。ノードは、設定で許していない限り、ループバックアドレスにチームを置く版を書きません。`team-add` の前に許可してください。データディレクトリの `config.json` に `"federation": { "allowLocalOrigins": true }` を足します（まだノードは動いていないので、再起動は要りません）。許可がないと、`team-add` は `team app is placed at http://127.0.0.1:4400, which is not an address on the public internet` と言い、何も書きません。ローカル専用のノードには、版を受け取る相手も接続する相手もほかのノードにいないので、この設定が何かを開くことはありません。

```sh
agency org-create --org acme --label "Acme"
agency team-add --org acme --team app --label "App" --state-dir ~/teams/app
agency status
```

- `--url` は、ほかのノードがこのノードに届くときのアドレスです。ローカル専用のノードでは自分のループバックアドレスを指定し、ポートは `--listen` とそろえます。
- `--scrum` はハーネスのコマンドです。上の例のようにフルパスで指定するか、ノードが自分の `PATH` から探すコマンド名だけを指定します。
- `--state-dir` は、ハーネスがチームの状態を置くディレクトリです。相対パスを渡しても絶対パスで保存されます。
- `org-create` は、新しい組織のための組織の鍵を作り、このノードをそのルートのノードにします。`--node` を付けない `team-add` は、このノードのアカウントを既定の回答者として、チームをこのノードで動かします。

`agency status` に、アカウント、`Org acme (Acme), version 2, root key`、`Team on this node: acme/app (owner alice) runs <scrum> runtime` が表示されれば成功です。`agency audit --org acme` は、組織のすべての版を古い順に、誰が署名し、何を変えたかとともに一覧します。

チームのランタイムはハーネスです。チームが答える前に、チームのボードに合わせてハーネスを設定してください。`team-add` と同じ `--state-dir` で `scrum init` を実行し（ハーネスの README の「Setting up a machine」を参照）、ボードが GitHub Enterprise にあるときは `--host <ホスト名>` を付けます。さらに、ノードを動かすアカウントで、その GitHub Enterprise に `gh` でサインインします（`gh auth login --hostname <ホスト名>`）。それまでは、チームのビューは `503` と `scrum-harness is not configured` を返します。設定したあとも、`gh` がボードを読むまでは `the board has not been read yet; a refresh was started` を返します。

### チームのランタイムにノードの証明を求める

ハーネスは、チームの仕事を変える呼び出し（`prioritize`、`moveTicket`、`createTicket`）を、ノードが作ったものでなければ断れます。ハーネスのコマンドを動かすだけのプロセスが、ノードの名前でボードを変えられなくなります。これは抑止であり、境界ではありません。ノードの鍵はファイルで、ノードのアカウントのプロセスならどれでも読めます（`docs/data.md` の「Keys」を参照）。

1. ノードで `agency runtime-proof-key` を実行します。ノード自身の公開鍵が出力されます（組織の鍵ではありません）。組織の鍵がこのノードのアカウント鍵と同じときは、出力の代わりにエラーになります。先に `agency root-rotate --org <組織>` で組織の鍵を専用の鍵に移してください。
2. チームの状態ディレクトリの `config.json` で、ハーネスに鍵を渡し、まず `warn` で始めます。`"runtime": { "nodeProof": { "mode": "warn", "key": "<出力された鍵>" } }`（`runtime` の設定がすでにあるときは、その中に `nodeProof` を足します）。ハーネスは `describe` に `nodeProof` を載せ、ノードは5分以内にそれを読み直して、仕事を変える呼び出しごとに証明を付け始めます。
3. `warn` のハーネスは、証明のない呼び出しを受け付けたうえで数えます。直近1日にあれば、`M-NODE-PROOF-UNSIGNED` という指摘になります。この指摘が消えたら `"mode": "require"` にします。以後、証明のない呼び出しは 403 で断られます。読めない設定は、鍵のない `require` として扱われます。設定の間違いで、閉じるはずのものが開くことはありません。

鍵とモードは、組織の定義にも書けます。署名した変更 1 回で、そのノードのすべてのチームに届きます。組織の鍵があるノードで `agency node-proof --org acme --node https://host.example --mode warn --key <出力された鍵>` を実行します（組織の定義にまだそのノードの説明がないときは `--label <名前>` を付けます。ノードの鍵を入れ替える間は `--key` を 2 回指定します。`--off` は証明を求めません）。先に、組織のすべてのノードが `orgNodeProof` に対応している必要があります。また、定義から証明の設定を読むハーネスになるまで、各ハーネスは `config.json` の設定に従います（KinjiKawaguchi/scrum-harness#528）。

データディレクトリには、ノードのアカウント鍵である `account.key` ができています。
この鍵はノードの読み取り、参加のリクエスト、組織での、署名に使う最初のブラウザの登録に署名するので、このファイルを読める人は、あなたが読めるものを読めます。
組織のすべての版（メンバー、署名に使うブラウザやアプリ、チーム）に署名する組織の鍵は、これとは別に `~/.config/agency/root-keys/` に置かれます（組織と鍵ごとに 1 ファイルで、ファイルの所有者だけが読めます）。読み出されるのは版に署名するときだけです。
どちらもこのマシンの外に持ち出さず、同期や共有をするフォルダにも置かないでください。
データディレクトリのバックアップには、組織の鍵は入っていません。組織の鍵がなくなると誰も組織を変更できなくなるので、別にバックアップしてください。`~/.config/agency/root-keys/` を、オフラインで暗号化された保管先（たとえば、この Mac の外に置く暗号化ディスクイメージ）にコピーします。`agency root-rotate` は新しい鍵を作って古い鍵を消すので、そのあとにもう一度コピーしてください。
組織の鍵を分ける前に作った組織は、`agency root-rotate --org acme` で専用の鍵に移すまで、`account.key` を組織の鍵として使います。

組織の鍵と一緒に組織を失わないよう、組織ごとにリカバリーキーを作ってください。`agency root-recovery --org acme` を実行すると、24 個の単語のリカバリーフレーズが、一度だけ表示されます。紙に書き取ってこの Mac から離れた場所に保管し、求められた 3 つの単語を入力し直してください。単語があれば、`agency root-recover --org acme` で、実行したノードで作る新しい組織の鍵に組織を移せます。移るのは 72 時間後です（同じノードで `agency root-recover --org acme --finish` を実行します）。開始には、そのノードが書かれます。終わった後は、組織のほかのノードがそのノードへ送ります。組織のノードに古いものがあって読めないとき（`recoveryNode`）は、コマンドがそう伝えます。`--without-node` を付けると、ノードを書かずに開始でき、ほかのノードは今のノードへ送り続けます。この 72 時間のあいだ、あなたのブラウザやスマートフォンに通知が届き、`agency status` とノードのログにも表示されます。組織の鍵で何かに署名すれば、組織の鍵の復旧は取り消されます（たとえば `agency root-cancel-recovery --org acme`）。単語を持つ人は誰でも組織の鍵の復旧を始められ、それを止められるのは、この 72 時間のあいだのあなたの対応だけです。

組織の鍵があなたの本人確認を求める場合、ノードはほかの人に頼まれたからといって署名しません。組織のメンバーが署名に使うブラウザやアプリの登録（スマートフォンから承認した場合も）と、招待による参加は、この Mac で `agency root-sign` を実行するまで待ちます。このコマンドは待っている変更をすべて表示し、それらを名指しした Touch ID の確認 1 回で、まとめて署名します。待っている変更は `agency status` とアプリのインボックスに表示され、7 日間待った変更は破棄されます。

組織が複数あるときは、既定では組織ごとに別の単語になります。`agency root-recovery --org beta --same-words-as acme` を使うと、acme の単語を入力して、beta にも同じリカバリーキーを設定できます。1 組の単語で両方を復旧できますが、その単語を手に入れた人は両方の組織の鍵の復旧を一度に始められます（どちらも 72 時間待ち、あなたに通知が届きます）。ほかの人の仕事を含む組織には、別の単語を使ってください。

Mac では、組織の鍵をファイルではなくログインキーチェーンに置けます。`config.json` に `"rootKeys": "keychain"` を設定し、ノードを再起動してください。以後、組織の鍵で署名するたびに Touch ID かログインパスワードを求められ、何に署名するかが表示されます。ほかのプログラムは、キーチェーンがあなたに尋ねない限り鍵を読めません。キーチェーンの鍵は外へコピーできないので、ノードはリカバリーキーを持つ組織のルートだけをキーチェーンに移します。先に `agency root-recovery --org acme` を実行し、次に `agency root-rotate --org acme` を実行してください。鍵を読むのはルートとして署名するコマンド（`root-sign`、`root-rotate`、`root-recovery`）だけで、そのたびに `agency` が鍵を使ってよいかをキーチェーンが尋ねます。「許可」と答え、「常に許可」は選ばないでください。実行ファイルの署名のされ方によっては、「常に許可」にすると、`agency` と差し替えられた実行ファイルが Touch ID なしで鍵を読めてしまうおそれがあります。キーチェーンは、実行ファイルをコード署名で見分けます。署名のない実行ファイルは、ビルドのたびに別のプログラムになるので、更新のたびにキーチェーンが改めて尋ねます。`scripts/deploy-macos.sh` は、インストールする実行ファイルに、そのマシンのキーチェーンにあるコード署名の証明書（「Developer ID Application」があればそれを、なければ「Apple Development」を使います。ほかの証明書は `AGENCY_CODESIGN_IDENTITY` で指定し、`none` なら署名しません）で、決まった識別子とハードンドランタイムを付けて署名し、署名を確かめます。これで、キーチェーンは更新をまたいで同じプログラムとして扱います。証明書がなければ署名せず、キーチェーンが改めて尋ねることをスクリプトが知らせます。リリースの tarball の中の `agency` は、チームの署名用の秘密を使って作られたリリースなら、チームの証明書で署名されています（`codesign -dv agency` で確かめます）。そのときは、キーチェーンは更新をまたいで同じプログラムとして扱います。自分の証明書で署名したビルドから移るときは、1 回だけ改めて尋ねます。そうでないリリースの `agency` は署名されていません。自分の証明書で署名するには、`scripts/sign-macos.sh agency` を実行するか、`scripts/deploy-macos.sh --binary` でデプロイしてください。最初の `root-sign` のあとと次の更新のあとに、キーチェーンが尋ねてくることを確かめ、尋ねてこない場合はノードの保守担当に伝えてください。また、自分でターミナルから始めていない組織の鍵の Touch ID の確認は、拒否してください。Touch ID を求められる場面：組織の鍵がまだ `account.key` のあいだは、`root-recovery` と `root-rotate` では求められません（ノードがそのまま署名するため）。新しい組織の鍵を作るときも同じです。それ以後は、キーチェーンにある組織の鍵で署名するたびに求められ、ふつうは最初の `agency root-sign` が 1 回目になります。組織の鍵がすでにファイルにある組織（切り替える前の `org-create` や `root-rotate` で作られたもの）は、まだキーチェーンに移せません。キーチェーンの設定はファイルの保管場所を置き換えるためで、そうした組織は切り替える前にルートを交代させてください。組織の鍵を分ける前に作った組織は `account.key` を組織の鍵としているので、切り替えたあとに `root-rotate` でキーチェーンに移せます。切り替える前に、署名待ちの変更を表示し、署名に使うブラウザやアプリの登録の承認がこの Mac を待っていると伝える版の iPhone アプリにしておいてください。

組織の鍵がファイルのとき（Linux、またはファイルのままにしている Mac）は、パスフレーズで守れます。`agency org-create --org acme --label Acme --passphrase` のように指定します。組織の鍵を作る `agency root-rotate` と `agency root-recover` にも同じ指定ができます。ノードはターミナルでパスフレーズを 2 回、画面に表示せずに尋ね、鍵のファイルを封をした形（scrypt のあと XChaCha20-Poly1305）で書きます。ファイルにはパスフレーズも鍵も入りません。以後は署名のたびにターミナルでパスフレーズを尋ねます。`agency root-sign` は、まとめて署名する 1 回につき 1 度です。サーブしているノードは尋ねません。ほかの人が頼んだ変更は、キーチェーンの鍵のときと同じく、`agency root-sign` まで待ちます。パスフレーズはどこにも保存せず、表示も記録もせず、取り戻す方法もありません。なくすと鍵もなくなるので、組織にリカバリーキー（`agency root-recovery`）を作ってください。すでにある組織の鍵をパスフレーズの下へ移すには、`agency root-rotate --org acme --passphrase` を実行します。`--passphrase` を付けなければ、鍵はパスフレーズなしで作られ、何も尋ねません。鍵の入れ替えでは、選んだ方法を意図せず変えることはありません。いまの鍵がパスフレーズの下にあるとき、`agency root-rotate` は向きを言うまで実行を断ります（`--passphrase` なら新しい鍵もパスフレーズの下、`--no-passphrase` なら封をしないファイル）。パスフレーズの下にある鍵が、黙って封のないファイルになることはありません。`agency root-recover` は、古い鍵がたいていなくなっている場面で新しい鍵を作るので、`--passphrase` を付けなければ封をしないファイルになることを表示します。キーチェーンが鍵を保つ設定では、`--passphrase` は断られます。パスフレーズが防ぐのは、それを入力できないプロセスです。ターミナルの入力を読めるプロセスは防げませんし、強さはパスフレーズ次第です。封をしたファイルは、そのままバックアップしてください。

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

### デーモンとして動かす（macOS）

上の LaunchAgent が動くのは、自分がサインインしているあいだだけです。だれもサインインしていなくても Mac の起動とともにノードを動かし、自分のアカウントとも分けるには、ノード専用のアカウントで、launchd のデーモンとして動かします。
FileVault が有効な Mac では、再起動のあと、だれかが画面でディスクのロックを解除するまで、macOS はデーモンを起動しません。

ログインシェルもパスワードもないアカウントを作ります。macOS では、名前を `_` で始め、id を、このようなアカウントのために決められた範囲から選びます。macOS 26 では 450 から 499 です。自分の Mac での範囲は、`sysadminctl -help` の最後の行に出ます。
ここでは id を 475 にします。`dscl . -search /Users UniqueID 475` と `dscl . -search /Groups PrimaryGroupID 475` がどちらも何も表示しなければ、空いています。どちらかが名前を表示したら、範囲の中の別の id を同じように調べ、初めの 2 つのコマンドで使ってください。

```sh
sudo dseditgroup -o create -i 475 -r "Agency" _agency
sudo sysadminctl -addUser _agency -fullName "Agency" -UID 475 -GID 475 -roleAccount
sudo dscl . -create /Users/_agency NFSHomeDirectory /var/agency
sudo dscl . -delete /Users/_agency AuthenticationAuthority
sudo dscl . -delete /Users/_agency dsAttrTypeNative:ShadowHashData
sudo dscl . -delete /Users/_agency dsAttrTypeNative:KerberosKeys
sudo dscl . -delete /Users/_agency dsAttrTypeNative:HeimdalSRPKey
sudo dscl . -create /Users/_agency Password '*'
sudo mkdir -p /var/agency
sudo chown _agency:_agency /var/agency
sudo chmod 700 /var/agency
```

`sysadminctl` が作るこのようなアカウントは、ログインシェルが `/usr/bin/false`、ホームが `/var/empty` で、パスワードは空です。3 つ目のコマンドでホームを決め、続く 5 つのコマンドでパスワードをなくします。こうすると、どんなパスワードでもこのアカウントにはサインインできません。

バイナリは、root が所有するフォルダに置きます。アカウントは実行でき、変えられるのは root だけになります。ノードはそのアカウントで作ります。[ノード、組織、チームを作る](#ノード組織チームを作る)のコマンドを、`agency` の代わりに `sudo -u _agency -H /usr/local/agency/bin/agency` とし、`--dir /var/agency/node` を指定して実行してください。

```sh
sudo mkdir -p /usr/local/agency/bin
sudo install -o root -g wheel -m 755 ~/.local/bin/agency /usr/local/agency/bin/agency
(cd / && sudo -u _agency -H /usr/local/agency/bin/agency --dir /var/agency/node init --account <あなたの id> --label "<あなたの名前>" \
  --url http://127.0.0.1:4400 --no-local-clients)
```

`--no-local-clients` は、自分のものも含めて、Mac のほかのアカウントをノードに入れないための指定です（[他のアカウントもログインするマシン](#他のアカウントもログインするマシン)）。付けないと、Mac のどのアカウントも `127.0.0.1` に届き、ノードの管理者として扱われます。あなたがそこで読めるものをすべて読め、あなたとして書き込めます。できないのは、あなたが署名に使うブラウザとアプリの署名が要ることだけです。サインインの設定があるノードでは、そのようなリクエストはあなたとして書き込めなくなりますが、あなたとして読むことはでき、チームのエージェントとして振る舞うこともできます。
この指定を付けると、`http://127.0.0.1:4400/` は自分にも 403 を返します。アプリは、[Cloudflare Access](#cloudflare-access-の背後に置いて外から使う) か [OpenID Connect のプロバイダ](#openid-connect-のプロバイダで外から届くようにする)を通して、ノードの公開アドレスで開きます。ブラウザを追加する前に、どちらかを設定してください。チームのエージェントが `agency mcp` を使うには、[エージェント自身の鍵](#自分用の鍵を持つエージェント)が要ります。指定を省くのは、どのアカウントも、そこで動くどのプログラムも、自分と同じように信頼できる Mac だけにしてください。

次に、デーモンのログを作り、デーモンに持たせる `PATH` を渡して定義ファイルを書き、読み込みます。

```sh
sudo install -o _agency -g _agency -m 600 /dev/null /var/log/local.agency.node.log
sudo scripts/launchd-plist.sh --system _agency --agency /usr/local/agency/bin/agency --dir /var/agency/node \
  --path /usr/local/agency/bin:/usr/bin:/bin:/usr/sbin:/sbin --out /Library/LaunchDaemons/local.agency.node.plist
sudo launchctl bootstrap system /Library/LaunchDaemons/local.agency.node.plist
```

定義ファイルは root のもので、ほかのだれも書き込めません。そうでないファイルを launchd は読み込みません。`/var/log/<ラベル>.log` には、起動時の行とクラッシュが残ります。macOS 26 の launchd はこのファイルをノードのアカウントとして開きますが、このアカウントは `/var/log` にファイルを作れません。そのため、最初のコマンドで作るファイルがないと、デーモンは起動しません。ノードのログは `/var/agency/node/logs/node.jsonl` です。

| したいこと | コマンド |
|---|---|
| 動いているか確かめる | `sudo launchctl print system/local.agency.node \| grep state` |
| 再起動する | `sudo launchctl kickstart -k system/local.agency.node` |
| 次に読み込むか Mac を再起動するまで止める | `sudo launchctl bootout system/local.agency.node` |
| 更新する | 新しいバイナリを上と同じ `sudo install` で置き、再起動する（`scripts/deploy-macos.sh` が再起動できるのは LaunchAgent だけです） |

- **鍵。** このアカウントには、だれかがロックを解除するログインキーチェーンがありません。そのためノードは組織の鍵をファイルで `/var/agency/.config/agency` の下に置きます。`config.json` に `"rootKeys": "keychain"` があると、スクリプトは断ります。パスフレーズを付ければ、組織の鍵のファイルに封ができます（[ノード、組織、チームを作る](#ノード組織チームを作る)）。このノードがルートで、組織が unit の形のときは、シーケンサ鍵も要ります。macOS はこれをログインキーチェーンに置きますが、`AGENCY_SEQUENCER_KEYS_IN_FILES=1` を設定するとファイルに置きます。その代わり、このアカウントで動くどのプログラムも、その鍵を読んで署名できるようになります。それでよければ、この設定を `sequencer-key-set` に渡し（`sudo -u _agency -H env AGENCY_SEQUENCER_KEYS_IN_FILES=1 /usr/local/agency/bin/agency ...`）、デーモンにも次のように渡して、読み込み直します。

  ```sh
  sudo plutil -insert EnvironmentVariables.AGENCY_SEQUENCER_KEYS_IN_FILES -string 1 /Library/LaunchDaemons/local.agency.node.plist
  ```

- **`PATH`。** `PATH` にあるフォルダに書き込める人は、このアカウントで、その鍵を使って何が動くかを決められます。Homebrew のフォルダには、たいてい自分のアカウントが書き込めます。それが `PATH` にあると、自分として動くものは何でもノードとしても動けるので、アカウントを分けた意味がなくなります。`--path` には root が所有するフォルダだけを渡し、チームランタイムが実行するツール（scrum のハーネスなら `scrum`、`node`、`gh`）をそこに置いてください。上のバイナリと同じく `sudo` でコピーし、自分のフォルダへのリンクにはしません。スクリプトは、root 以外も書き込めるフォルダとバイナリをひとつずつ警告し、定義ファイルはそのまま書きます。
- **ログイン。** ツールには、このアカウントでログインします。ログインのコマンドを `sudo -u _agency -H` を付けて実行し（たとえば `sudo -u _agency -H gh auth login`）、Mac を再起動したあともログインしたままか確かめてください。自分のアカウントのログインは、デーモンには渡りません。
- **プラグイン。** Linux のシステムのユニットと違い、デーモンはプラグインのプロセスを抑えません。プラグインがノードのプロセスグループの外に出したプロセスは、ノードが終わっても残ります。
- **すでにあるノード。** この手順は新しいノードを作るものです。キーチェーンの鍵は取り出してコピーできないので、自分のアカウントのノードを移すには、フォルダを動かすだけでは足りません。その手順はここにはありません。

デーモンをやめるには、読み込みを解き、定義ファイルとログを消します。`/var/agency` の下のデータディレクトリと鍵は、自分で消すまで残ります。鍵を消すと、その鍵をルートとする組織のために署名できる人がいなくなります。

```sh
sudo launchctl bootout system/local.agency.node
sudo rm /Library/LaunchDaemons/local.agency.node.plist /var/log/local.agency.node.log
```

残りのもの（データディレクトリ、鍵、バイナリ、アカウント）もすべて消すには、上の 2 つのコマンドのあとで次を実行します。最初のコマンドは、プラグインが残したプロセスなど、このアカウントでまだ動いているものを終わらせ、最後のコマンドは、アカウントをグループごと消します。

```sh
sudo pkill -KILL -u _agency
sudo rm -r /var/agency /usr/local/agency
sudo sysadminctl -deleteUser _agency -keepHome
```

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
ノードとノードが起動するもの（チームランタイムとプラグインを含みます）のタスクは、合わせて 4,096 までです（`TasksMax=4096`）。終わりなくプロセスを起動するプラグインがあっても、使い切るのはノードのタスクで、マシンのタスクではありません。
ノードが終わると、どう終わっても（停止、クラッシュ、強制終了）、systemd はユニットに残っているプロセス（チームランタイム、プラグイン、それらが起動したもの）をすべて、TERM で、その 10 秒後には KILL で終わらせます（`KillMode=control-group`、`TimeoutStopSec=10`）。ノード自身もプラグインが起動したものを終わらせ、そのあとユニットに残ったものを systemd が終わらせます。そのため Linux では、ノードをこのユニットか、次のシステムのユニットとして動かしてください。
これが成り立つのは、ノードが置いた場所にとどまるプラグインです。ノードに逆らうプラグインは、個人用ユニットからプロセスを出せます。個人用のサービスマネージャーの制御グループは自分のアカウントのものだからです。そのようなプラグインも終わらせるには、ノードをシステムのユニットとして動かします（[システムのユニットとして動かす](#システムのユニットとして動かすlinux)を参照）。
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

### システムのユニットとして動かす（Linux）

プラグインはノードと同じアカウントで動きます。個人用ユニットでは、個人用のサービスマネージャーの制御グループはそのアカウントのものなので、ノードに逆らうプラグインは、プロセスを自分で作った制御グループに移したり、個人用のサービスマネージャーに起動させたり（`systemd-run --user`）でき、そのプロセスはノードが終わっても残ります。
プラグインが起動したプロセスを、プラグインが何をしても、すべてノードとともに終わらせるには（`docs/protocol.md` の「How a command is run」を参照）、ノード専用のアカウントで、システムのユニットとしてノードを動かします。このユニットはノードをそのアカウントで `NoNewPrivileges=yes` を付けて動かすので、プラグインが実行するプログラム（`sudo`、`crontab`、`at`）は権限を得られません。また、システムのバスに届かないようにするので、プラグインはサービスにプロセスを起動させられません（logind は、アカウントが自分の linger を有効にすることを許し、それで個人用のサービスマネージャーが起動してしまいます）。ノードのプロセスはすべてユニットの制御グループに入り、そこからプロセスを出せるのは root だけです。ノードが終わると、どう終わっても、systemd はユニットに残っているプロセスすべてに TERM を送り、10 秒後に KILL を送ります。

パスワードもログインシェルもないアカウントを作り、そのアカウントでノードを作ります。[ノード、組織、チームを作る](#ノード組織チームを作る)のコマンドを、`agency` の前に `sudo -u agency -H` を付け、`--dir /var/lib/agency` を指定して実行してください。バイナリはそのアカウントが実行できる場所に置きます。Debian パッケージの `/usr/bin/agency` を使うか、自分のものを `/usr/local/bin` にコピーします。

```sh
sudo useradd --system --create-home --home-dir /var/lib/agency --shell /usr/sbin/nologin agency
sudo -u agency -H agency --dir /var/lib/agency init --account <あなたの id> --label "<あなたの名前>" --url http://127.0.0.1:4400
```

次に、自分のシェルの `PATH` を渡して（`sudo` はスクリプトに `sudo` 自身の `PATH` を渡すため）ユニットを書き、起動します。

```sh
sudo env "PATH=$PATH" scripts/systemd-unit.sh --system agency --agency /usr/bin/agency --dir /var/lib/agency \
  --out /etc/systemd/system/agency-node.service
sudo systemctl daemon-reload
sudo systemctl enable --now agency-node
```

ユニットはマシンの起動時に、セッションも linger もなしでノードを起動し、止まったら 10 秒後に起動し直します。`sudo systemctl status agency-node` と `sudo systemctl restart agency-node` で管理でき、systemd が起動と停止をいつ行ったかと、ノードが起動時とクラッシュ時に出力したものは、`sudo journalctl -u agency-node` でわかります。ノードのログは `/var/lib/agency/logs/node.jsonl` です。このユニットでは、systemd はアカウントが書き込めるディレクトリのファイルを開きません。systemd はそのファイルを root として開くので、アカウントがそこに、自分では書き込めないファイルへのリンクを置けてしまうからです。
チームランタイムが実行するツールには、このアカウントでログインします。ログインのコマンドを `sudo -u agency -H` を付けて実行してください（たとえば `sudo -u agency -H gh auth login`）。

これが成り立つのは、そのアカウントをノードだけが使うあいだです。

- ほかに何もそのアカウントで動かさず、だれもそのアカウントでログインしないこと（SSH も含みます）。アカウントは自分の `authorized_keys` を書けるので、`sshd_config` に `DenyUsers agency` を書きます。そのアカウントの linger は有効にしないでください。セッションや linger があるとそのアカウントの個人用のサービスマネージャーが起動し、プラグインはそれにユニットの外でプロセスを起動させられます。
- ほかの場所でプロセスを起動させられるグループや、root として振る舞えるグループ（`docker`、`sudo`、`wheel` など）に入れないこと。

システムのユニットが抑えるのはプラグインのプロセスです。そのアカウントが読み書きできるものや、ネットワークで届く先は狭めません。

### 他のアカウントもログインするマシン

ノードは、直接のローカルのリクエスト（`127.0.0.1` や `localhost` から）をノードの管理者として受け入れます。自分だけがログインするマシンなら、それで問題ありません。他の人もログインするマシンでは、どのローカルアカウントも同じように `127.0.0.1` に届くので、ローカルのクライアントを受け入れないようにします。`~/.agency/config.json` の最上位に次を書いてノードを再起動するか、ノードを作るときに `agency init` に `--no-local-clients` を渡します。

```json
"localClients": false
```

こうすると、Client API と Web クライアントはすべてのローカルのリクエストを 403 で断ります（`/metrics` も含みます）。連合は同じポートで動き続けます。チームを置くだけのノードには、ローカルのクライアントは要りません。ホームノードから連合を通して届き、そのマシンの `agency` コマンド（`status`、`funding`、`metrics`）はデータディレクトリを直接読みます。チームのランタイムは Client API ではなく、標準入出力でノードとやりとりします。設定が有効なあいだ、`agency status` は `Local clients: refused` と表示します。

### 署名に使う最初のブラウザを登録する

決定に署名するのは自分のブラウザやアプリで、ノードは署名しません。
最初の 1 つだけは、ノードのターミナルでノードのアカウント鍵を使って登録します。

1. ブラウザで `http://127.0.0.1:4400/` を開きます。アドレスは常にこれを使ってください。ブラウザにとって `http://localhost:4400/` は別のサイトなので、そちらには別の鍵ができてしまいます。
2. 「設定」の「署名に使うブラウザとアプリ」を開き、「このブラウザを登録」を選びます。`8945-bea8-e6d8` のような照合コードが表示されます。
3. ターミナルで `agency device-add` を実行します。`Add "<名前>" with pairing code 8945-bea8-e6d8?` と聞かれるので、ブラウザのコードと 1 文字残らず一致するときだけ `y` と答えます。
4. ブラウザの画面に、ブラウザを登録したと表示されます。

ターミナルからも決定したい（`agency decide` を使う）ときは、`agency device-add --cli` で、CLI を署名に使えるように登録します。
ブラウザを登録したあとでこれを実行すると、CLI の登録はリクエストになります。
ブラウザの「設定」の「署名に使うブラウザとアプリ」でコードを見比べてから承認してください。

### 動作を確かめる

```sh
agency status
curl -s http://127.0.0.1:4400/api/me
curl -s -w ' %{http_code}\n' http://127.0.0.1:4400/api/orgs/acme/teams/app/view | tail -c 200
agency logs --since 10m
```

- `/api/me` には、アカウントと、チーム `app` を含む組織が `"location":"local"` 付きで出ます。
- チームのビューの末尾が `200` なら正常です。`503` のときは、応答の `error` にノードがチームランタイムを動かせなかった理由が書かれています（[トラブルシューティング](#トラブルシューティング)を参照）。
- ブラウザのインボックスに、チームが自分の判断を待っているリクエストが並びます。1 件答えてから、「対応済み」で「反映済み」になっていること、チームの側にも届いていることを確かめます。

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
この操作は組織の鍵を持つノードで行い、自分で作った組織ならこのノードがそれにあたります。

```sh
agency team-move --org acme --team app --node https://agency.example.com
```

移すまでのあいだ、組織が古いアドレスに置いているチームは、このノードでは提供されません。ノードが提供するチームは、組織定義がそのアドレスで決めます。
ほかのノードがチームを別の場所に探していることは、`agency status` とログに出ます。
自分のブラウザやアプリからしか使わず、ほかのノードが届く必要のないノードなら、`url` はループバックのままでかまいません。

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

次のパスは、Access のサインインなしでノードに届く必要があります。
それぞれのパスについて、そのパスだけを指定して、アクションが Bypass の Access アプリケーション（またはポリシー）を追加します。

- `agency.example.com/fed/*`：連合のルートです。ほかのノードは Access にサインインできないので、ノードは代わりに署名を検証します（[protocol.md](protocol.md) の「Federation routes」を参照）。
- `agency.example.com/.well-known/apple-app-site-association`：iPhone アプリのサインインのために、Apple のサーバーがサインインなしで取得します。下の `appId` を設定するときだけ必要です。
- `agency.example.com/.well-known/assetlinks.json`：Android アプリのサインインのために、Google の検証の仕組みがサインインなしで取得します。下の `androidApp` を設定するときだけ必要です。
- `agency.example.com/app/redeem`：アプリが、サインインで受け取ったコードを Access のトークンに引き換えます。この時点のアプリは Access にサインインしていません（求めているのがそのトークンだからです）。ノードが受け付けるのは、サインインが作ったコードと、アプリだけが持つ検証値の組だけです。コードは 1 回しか使えず、1 分で切れ、クライアントのアドレスごとに 1 分あたり数回しか試せません。下の `appId`、`androidApp`、`allowLoopbackSignIn` のどれかを設定するときだけ必要です。
- `agency.example.com/claim`：招待リンクが開くページです。ノードの情報もトークンも持たず、誰に対しても同じです。リンクのコードをブラウザのタブに保存し、`/claim/continue` に進ませます。`/claim/continue` は Access の内側のままです。ノード自身の Access アプリケーションの公開パス（「Make specific paths public」）として、パターン `/claim` で公開します。このパターンには暗黙のワイルドカードがないので、そのパスだけに一致します。`/claim` に Bypass の Access アプリケーションを追加しないでください。アプリケーションのルールはそのパスの下のパスにも及ぶので、`/claim/continue` もサインインなしでノードに届き、ノードがそれを拒否して、招待を受けられなくなります。`/claim/*` や `/claim*` も使わないでください。この設定がないと、ページが開く前にサインインすることになり、サインインでアドレスの `#` より後ろが落ちると、コードが失われます。そのときは新しいリンクを作ります。

Bypass にするのは、それぞれのパスそのものだけです。`/.well-known/*` のような広い指定にはせず、これ以外のパスも Bypass にしないでください。
外から届いたリクエストのうち、ほかのパスへのものは、`/.well-known/` の下のほかのパスも含めて、正しい Access トークンがなければノードが拒否します。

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

- `ownerEmail` は、自分が Access にサインインするときのメールアドレスです。ノードが受け入れるのは、このアドレスと、ゲスト（このノードにつながる、ノードを持たないメンバー）のアドレスだけです。ほかのサインインは、Access のポリシーが通していても 403 になります。ノードの管理者として書き込める（決定する、署名に使うブラウザやアプリを登録する）のは `ownerEmail` だけです。
- このノードがつなぐ、ノードを持たないメンバーが見て答えられるのは、このノードで動くチームのリクエストだけです。別のノードで動くチームのリクエストは、そのメンバーには表示されません。
- `access` を設定すると、ノードの Mac 上の `http://127.0.0.1:4400/` は読むためだけのものになります。決定や、署名に使うブラウザやアプリの登録は、その Mac の上でも Access にサインインして `https://agency.example.com/` から行います。同じ Mac のほかのプログラムが、あなたとして書き込めないようにするためです。
- iPhone アプリが Web ビューの外で Access にサインインできるようにするには、`"appId": "ABCDE12345.com.example.agency"`（`<チーム ID>.<バンドル ID>`）を追加し、上の二つ目の Bypass も設定します。`appId` だけでサインインできるのは、アプリのビルドの関連ドメインに入っているホスト名だけです。そのときアプリは、ノード自身のホスト名のユニバーサルリンクでサインインし、それを受け取れるのは、関連付けファイルが名指しするアプリだけです。自分でアプリをビルドするなら、ホスト名を `AGENCY_ASSOCIATED_HOST` に入れ、`allowSchemeSignIn` は無効のままにします。これが安全な方法です。関連ドメインを自分では決められないビルドのアプリを使うなら、ホスト名はその中にありません。その場合は、`access` の中の `appId` の隣に `"allowSchemeSignIn": true` を設定するか（既定は無効で、`appId` がなければ効きません）、アプリからはそのノードにサインインしないでください（ノードのアドレスのページはブラウザで使え、通知も届きます）。スキームのコールバックは、サインインを始めたアプリに届きます。それがどのアプリでも同じです。サインインするすべての iPhone や Mac の、すべてのアプリが信頼できる場合にだけ、有効にしてください。詳しくは [apple.md](apple.md) を参照してください。
- Android アプリがサインインできるようにするには、`access` に `"androidApp": { "package": "com.example.agency", "certFingerprints": ["AB:CD:…"] }` を追加し、上の `assetlinks.json` と `/app/redeem` の Bypass も設定します。`package` はアプリのアプリケーション ID です。`certFingerprints` には、アプリの署名に使う証明書の SHA-256 フィンガープリントを、Play Console の「アプリの完全性」に表示される形で並べます。アプリ署名鍵のものと、Play 以外から入れたビルドも使うならアップロード鍵のものです。数は 1 から 8 で、それぞれ大文字の 16 進数 2 桁を `:` でつないだ 32 組です。ノードはこれを `/.well-known/assetlinks.json` で返し、Android はあなたのホスト名のサインインのリンクを、そのアプリでだけ開きます。設定がないと、リンクはアプリでなくブラウザで開き、アプリはサインインできません。これより前のリリースは、`access` に `androidApp` がある `config.json` を断ります。そのリリースに戻す前に、この設定を消します。
- デスクトップアプリ（Windows と Linux）がサインインできるようにするには、`access` に `"allowLoopbackSignIn": true` を追加します。既定は無効です。デスクトップアプリはブラウザでサインインを開き、Access のサインインのあと、ノードはデスクトップアプリが待っているポートを示すページを出します。デスクトップアプリに同じポートが表示されているときだけ続けてください。続けたときにだけ、ノードはセッションを `127.0.0.1` のそのポートに渡します。`/app/redeem` のほかに Bypass は要りません。これより前のリリースは、`access` に `allowLoopbackSignIn` がある `config.json` を断ります。そのリリースに戻す前に、この設定を消します。
- 新しいリクエスト、登録を待つブラウザやアプリ、拒否された決定を iPhone に通知するには、アプリの APNs キーを指定した `push` の設定を追加します。書き方は README にあります。タイトルやラベルを Apple に送りたくないときは、`push` に `"hideTitles": true` を加えます。
- ブラウザにも通知するには（Android、Windows、Linux、macOS の Chrome、Edge、Firefox、Mac の Safari、インストールしたアプリ。iPhone のブラウザは対象外で、iPhone には専用のアプリがあります）、`config.json` に `"webPush": {}` を加えて再起動します。ノードがデータディレクトリに自分の鍵（`web-push-vapid.key`。アカウント鍵と同じように人に見せないでください）を作り、「設定」の「通知」で通知をオンにしたブラウザには、Agency を閉じていても通知が届くようになります。通知は、そのブラウザのプッシュサービス（Google、Mozilla、Apple、Microsoft）を通り、ブラウザ宛てに暗号化されます。`"subject"` は、そのプッシュサービスの運営者にノードの運営者への連絡先を伝えます。既定では、`access` に公開ホスト名があるときは `https://<publicHost>`、`access` がないときはノード自身のアドレスです。Google、Mozilla、Apple、Microsoft はこれを読めるので、どのノードかが伝わります。ノードをこれより特定させたくないときは、`"subject": "mailto:push@example.com"` や `"subject": "https://example.com/contact"` のような連絡先を指定します。空の値、空白、`mailto:` でも `https://` でも始まらない値は設定の検査が拒否します。`access` がないとき、Apple のプッシュサービスはノード自身の `http` のアドレスを受け付けないので、`mailto:` の連絡先を指定してください。`"extraHosts"`（許すプッシュサービスを増やす）は任意です。タイトルやラベルをどのサービスにも送りたくないときは（Apple にも）、`config.json` の一番上に `"hideTitles": true` を加えます。iPhone への通知でも隠れます。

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
- `signOutUrl`（省略できます）は、サインアウトする人を Web クライアントが送る先です。ここにはゲートウェイのサインアウトを書きます。ゲートウェイが持つセッションを終わらせ、そのあとプロバイダのサインアウトに進むこともできます。形は `https://<ホスト名>[:<ポート>][/<パス>]` か、公開ホスト名の上の `/` 1 つで始まるパスで、どちらもクエリを付けられます。それ以外の形では、ノードは起動しません（`oidc.signOutUrl …`）。たとえば、`/oauth2/sign_out` でサインアウトさせ、そのあとプロバイダの `end_session_endpoint` に送るゲートウェイなら、次のとおりです。

  ```json
  "signOutUrl": "/oauth2/sign_out?rd=https%3A%2F%2Flogin.example.com%2Frealms%2Facme%2Flogout"
  ```

  省略すると、ノードはサインアウトがないと言い、Web クライアントはサインアウトを出しません。ここではプロバイダの `end_session_endpoint` だけではサインアウトになりません。プロバイダのセッションは終わっても、ゲートウェイのセッションが残り、その人はノードにサインインしたままになるからです。
- `ownerSubject` は、プロバイダのトークンにあるノードの管理者の `sub` です。ノードがトークンをノードの管理者のものとするのは、`iss` が `issuer` で、`sub` が `ownerSubject` のときだけです。どちらも末尾のスラッシュまで含めて、完全に一致する必要があります。ここではメールはノードの管理者を決めません。プロバイダによっては、人が自分でメールを入力できるからです。`sub` は、このノード自身のアプリケーション登録（ゲートウェイ経由）で一度サインインして、そのトークン、またはプロバイダの userinfo エンドポイントから読みます。トークンを `$TOKEN` に入れて次のとおりにします。

  ```sh
  printf '%s' "$TOKEN" | cut -d. -f2 | tr '_-' '/+' | awk '{ while (length($0) % 4) $0 = $0 "="; print }' | base64 -d | jq '{iss, sub, email, email_verified}'
  ```

  ほかのアプリケーションのトークンから取った `sub` は一致しません。プロバイダによっては、アプリケーションの登録ごとに、同じ人に別の `sub` を付けます。
- ゲスト（このノードが受け持つメンバー）はメールで決まりますが、トークンが確認済みとしたメールだけです。`email_verified` が `true`（または文字列の `true`）のときです。メールがあっても確認済みと示されていないトークンは、ゲストを決めず、ログにそう出ます。`email_verified` を送らないプロバイダ（有効にしないと送らないものがあります）は、`sub` でノードの管理者をサインインさせられますが、ゲストをメールで通すことはできません。プロバイダでそのクレームを有効にしてください。しないと、そのノードのゲストは使えません。ほかのトークンも、トークンのないリクエストも 403 です。ノードの管理者として書き込める（決定する、署名に使うブラウザやアプリを足す）のはノードの管理者だけです。
- Access と同じく、`oidc` を書くと、ノードのマシンの `http://127.0.0.1:4400/` は読み取り専用になります。書き込みは、公開ホスト名からサインインして行います。
- ノードのマシンに置くゲートウェイは、`Host` に公開ホスト名をそのまま渡します。`Host` を `127.0.0.1:4400` や `localhost:4400` に書き換えるゲートウェイは、ほかのマシンのリクエストをローカルのものとしてノードに渡してしまいます。ノードは、`Forwarded`、`X-Forwarded-*`、`Via`、`X-Real-IP` のどれかを持つリクエストをローカルとして扱いませんが、どれも送らないゲートウェイは見分けられません。
- iPhone アプリ自身のサインイン（`appId`）は Cloudflare Access のもので、`oidc` では使えません。ブラウザの Web クライアントを使います。

### 経路が守ること

ブラウザとノードの間に何を置くかは、それぞれの運用の選択ですが、次のことは守ってください。

- ブラウザからゲートウェイまで、同じマシンでなければゲートウェイからノードまでも TLS にします。ノード自身は平文の `http` で待ちます。
- トークンのヘッダは、そのまま渡します。書き換えず、消さず、ゲートウェイが作ったトークンに替えません。
- ブラウザが使ったホスト名（`Host`）と、送られたパスをそのままにします。エンコードされた区切りやドットのセグメントを含むパスは、ノードが拒みます。
- `/fed/*` は、サインインなしでノードに届くようにします。ほかのノードは、プロバイダではなく署名で認証されます。

### 動くことを確かめる

ノードの管理者についてプロバイダが出したトークンで `curl -s -o /dev/null -w '%{http_code}\n' -H "Authorization: Bearer $TOKEN" https://agency.example.com/api/me` を実行すると `200` が出ます。ヘッダがないとき、またはノードが確かめられないトークン（期限切れ、別の audience 向け）のときは `401`、ほかの人のトークンのときは `403` です。設定が正しくないときの起動時のメッセージは「ログの行」にあります。

## 署名に使うスマートフォンやブラウザを登録する

### 招待リンクを送る

ルートのノードで、まだ参加していない人 1 人に宛てた、1 つのメールアドレスの招待リンクを作ります。

```sh
agency seat-invite --org acme --seat finance --email carol@example.com
```

出力には、Access のポリシーへ手で加えるメールアドレスと、7 日間使えるリンクが出ます。ノードは Cloudflare を呼ばず、メールアドレスはこのノードだけに置きます。Access があるときは公開ホスト名のリンクになり、ないときはこのマシンでだけローカルのリンクを使います。同じ人に新しいリンクを作ると、前のリンクは置き換わります。まだ参加していない人を組織から削除したとき、メンバーとして迎えたとき、既存のメンバーに統合したとき、またはその人を指す招待で誰かが参加したときに、その人に宛てたリンクはすべて終わります。

相手がリンクを開き、そのメールアドレスでサインインして、ブラウザが鍵を作ると、申請はルートのノードで承認待ちになります。相手の画面の照合コードとノードが持つコードを見比べて、ターミナルで承認するか、断ります。

```sh
agency claims
agency claim-confirm --org acme --seat finance --pairing 3f2a-9c01-77be
agency claim-reject --org acme --seat finance
```

`agency claims` は待っている申請を、ブラウザの名前と照合コードつきで一覧します（メールアドレスは出しません）。`agency status` に件数も出ます。承認には相手が読み上げたコードが必要なので、差し替えられた申請や、見比べていない申請は承認できません。承認すると、その人はこのノードがつなぐ組織のメンバーになり、そのブラウザが署名に使えるようになり、相手はそのメンバーとして入れます。断ると申請は消えますが、リンクは使用済みのままなので、やり直すときは新しいリンクを作ります。

自分の代わりに決定するブラウザやスマートフォンは、それぞれ自分の鍵を作って持ちます。
鍵がブラウザやアプリの外に出ることはありません。

1. 登録するスマートフォンやブラウザで Web クライアントを開きます。ノードのマシンなら `http://127.0.0.1:4400/`、それ以外なら Access にサインインしてから `https://agency.example.com/` です。iPhone アプリも同じページを開きます（[apple.md](apple.md)）。
2. 「設定」の「署名に使うブラウザとアプリ」を開き、「このブラウザを登録」を選びます。照合コードが表示されます。
3. 次のどちらかでコードを確かめて承認します。
   - 登録済みのブラウザやアプリで「設定」の「署名に使うブラウザとアプリ」を開き、リクエストを見つけ、コードが一致すれば承認します。
   - まだブラウザもアプリも登録されていない組織では、iPhone アプリでも承認できます。このノードに組織の鍵がある別の組織に、Face ID などで守られた鍵で登録されているときです。「設定」の「署名に使うブラウザとアプリ」でリクエストを承認すると、このノードがアカウント鍵で登録します。画面はそのアプリの名前を示します。
   - ノードのターミナルで `agency device-add` を実行します。署名に使うブラウザやアプリがまだ一つもなければノードのアカウント鍵で、登録済みの CLI があればそれで署名します。

リクエストは 1 時間有効で、ノードが保持するのは 10 件までです。
ブラウザが鍵を作れるのは、`https` のページか、ノードのマシン上の `127.0.0.1` のページだけです。
それ以外では、鍵を作れないと画面に表示されます。

### 招待を取り消す

誤った相手に送った招待や、不要になった招待は、誰かが使う前に、ルートのノードで取り消します。まだ使える招待を一覧し（コードは表示されません。それぞれに ID があります）、ID またはコードを指定して取り消します。

```sh
agency invites --org acme
agency invite-revoke --org acme 3f9a0c2e51b7
```

取り消した招待での参加は、存在しないコードの場合と同じように断られます。組織の鍵があなたの立ち会いを求める場合、その招待を使った参加がすでにあなたの署名を待っていることがあります。そのときも招待は取り消せます。取り消しはその参加を示すだけで、何も署名しません。その参加は署名されません。次の `agency root-sign` が署名せずに外し、その理由を伝えます。いますぐ外すなら `agency root-sign --refuse <ハンドル>` です。取り消した招待は戻りません。使われた招待、期限が切れた招待、すでに取り消した招待は、一覧に出ず、もう一度取り消すこともできません。指定した先頭の文字が複数の招待に当たる場合は、そう伝えて何も取り消さないので、ID をもっと長く指定してください。

### 人のアクセスを終わらせる

辞めた人や、スマートフォンをなくした人のアクセスは、ルートのノードで終わらせます。このノードが引き受けているメンバーと、署名に使うブラウザやアプリの数（メールアドレスは出ません）を一覧してから、1 人を終わらせます。

```sh
agency guests --org acme
agency guest-remove --org acme --member carol
```

署名済みの版が 1 つ作られ、メンバーが組織から外れ、署名に使うブラウザやアプリの鍵が失効します。以後、その人が署名したものは組織のどのノードでも受け付けられません。ノードは、その人のサインイン、プッシュ通知の登録、通知済みのリクエストの一覧を消します。決定のログには、決めた内容が残ります。

組織のメンバーがまだ名指しされている間は、コマンドは拒否されます。このノードのチームが宛先にしている、まだ参加していない人の代わりに答えている、部署の責任者になっている、などです。その人宛てのリクエストを失わずにアクセスを終わらせるには、`--to-seat` を付けます。同じ版の中で、メンバーの id を持つ「まだ参加していない人」がその人の代わりに置かれ（ラベル、部署、何を聞くかはメンバーのとおり）、その人が参加する前の「まだ参加していない人」も 1 人分ずつ戻ります。戻る分は、それがまだ残っていたノードの最後の保管済みの版にあったとおりです（どの版にも残っていなければメンバーのラベルなどになり、コマンドがそう表示します）。それらの「まだ参加していない人」に前もって作った招待リンクは使えなくなります。

```sh
agency guest-remove --org acme --member carol --to-seat --answered-by bob
```

`--answered-by` はまだ参加していない人の代わりに答える組織のメンバーを、優先する順に指定します（複数なら繰り返します）。省略すると、既定の回答者が答えます。Access のポリシーにあるメールアドレスは、自分でそこから消すまで残ります。ノードは Access を変更しません。

### 使わなくなった組織を忘れる

チームをすべて外し、人がほかの組織へ移った組織も、ルートのノードに残り、どのアプリにも表示され続けます。ルートのノードで忘れるまでそのままです。

```sh
agency org-forget --org old
```

組織がまだ使われているあいだは、このコマンドは実行を断り、何が使っているかを 1 つずつ示します。どのノードで動いているかを問わずチーム、ルートの人であるあなた以外の組織のメンバー、このノードの `config.json` に残っているチーム、あなたの署名を待っている変更です。先にそれらを外してください（`agency team-remove`、`agency member-remove`、`agency root-sign`）。そうでなければ、何をするかを表示してターミナルで確認し、組織の鍵そのものの確認を求めます（キーチェーンの鍵なら Touch ID、封をしたファイルならパスフレーズ。封をしないファイルの鍵では、それ以上は尋ねません）。

忘れたあとに残るのはアーカイブだけです。

- 組織定義、組織の変更履歴のすべての版、unit の鍵が署名した版の印は、データディレクトリの `archive/<日時>-<組織>/orgs/` に移ります。
- 組織の鍵は `root-keys/` の隣の `root-keys-archive/<日時>-<組織>/` に移ります（キーチェーンではアカウント `archive/<日時>-<組織>/<フィンガープリント>` に移ります）。シーケンサ鍵も同じです。移せなかった鍵は元の場所に残り、コマンドがその鍵を示します。
- このノードはその組織の鍵を信頼しなくなり、同じ ID で新しい組織を作れます。

取り消せないこと：アーカイブを戻すコマンドはないので、忘れた組織にはもう何も署名されません。まだ表示しているアプリは、次に読み込むときに表示しなくなります。アーカイブと、アーカイブに移した鍵は、不要になったら削除してください。それまでは、組織のファイルと同じく、組織のメンバーの名前と組織の鍵が入っています。

## Web クライアントをアプリとして入れる

Web クライアントはアプリとして入れられます。
ネイティブのビルドがなくても、Android、Windows、Linux で使えます。
専用の窓で開き、専用のアイコンが付き、入れたブラウザのサインインをそのまま使います。
入れる操作は、ブラウザが用意しています。Chrome と Edge では、アドレスバーかメニューにあります（Android、Windows、Linux、Mac）。
Mac の Safari では、ファイルメニューから「Dock に追加」を選びます。
iPhone には専用のアプリがあります（[apple.md](apple.md)）。

「設定」の「通知」で、「このブラウザで通知を受け取る」をオンにします。Agency を開いたまま隠しているあいだは、ページが、新しいことをオペレーティングシステムの通知で知らせます。その下の「Agencyを閉じている間も受け取る」は一緒にオンになり、これだけをオフにもできます。オンのときは、ノードがブラウザのプッシュサービスを通して知らせます。これには、ノードの `webPush`（下を見てください）と、ブラウザの Web Push への対応が必要です（iPhone のブラウザは対象外で、iPhone には専用のアプリがあります）。どちらかがないときは、2 つ目のスイッチはなく、1 つ目の下に「Agencyを開いている間だけ届きます。」と出ます。許可は、1 つ目のスイッチを押したときにブラウザが 1 回だけ尋ねます。ブラウザごとに別々に登録され、ホームノードごとに登録は別です。ノードの鍵が作り直されたときは、通知を再開するボタンが出ます。スイッチの下の「通知が有効なデバイス」には、ノードが知らせるブラウザとアプリがすべて並びます。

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

1. Chrome（Android とデスクトップ）で `https://agency.example.com/` を開き、サインインします。アドレスバーかブラウザのメニューに、Agency を入れる操作が出ます。
2. 入れます。アプリが専用の窓でインボックスを開きます。印鑑のアイコンが見えて（空白でなく）、サインイン済みです。
3. アプリを閉じ、Access からサインアウトします（またはセッションが切れるのを待ちます）。もう一度アプリを開くと、古いページではなく Access のサインインが出ます。
4. ネットワークを切ってアプリを開くと、ノードに届かないと表示されます。

手順 2 でアイコンが空白なら、ブラウザがアイコンの要求にサインインを付けませんでした。
チームに知らせてください。アイコンをマニフェストに埋め込みます。

### アプリを閉じているときの通知: 確認と止め方

ノードの `config.json` に `webPush` を入れると（初めて起動したときに、ノードがデータディレクトリに自分の鍵 `web-push-vapid.key` を作ります。読めるのはそのアカウントだけです）、あなたのブラウザに通知できます。通知したいブラウザごとに、次の手順で確認します（デスクトップや Android の Chrome、Edge、Firefox。iPhone のブラウザは対象外で、iPhone には専用のアプリがあります）。

1. **ノードで。** `https://<ノードのアドレス>/api/push/vapid` が鍵を返します（404 は、ノードに `webPush` がないということです）。起動時のログに `agency: web push is off: …` の行がありません（「ログの行」を見てください）。`access` がないときは、`"subject"` に自分の `mailto:` のアドレスを入れてください。Apple のプッシュサービスは、ノード自身の `http` のアドレスを受け付けず、ログがそう伝えます。
2. **ブラウザで。** 「設定」の「通知」を開きます。「このブラウザで通知を受け取る」をオンにして、許可します（ブラウザが 1 回尋ねます）。「通知が有効なデバイス」に、このブラウザが加わります。
3. **通知を見る。** アプリのページをすべて閉じます（ブラウザ自体は動いたままにします。終了したブラウザは、プッシュサービスが 1 時間は預かるので、起動し直したときに知らされます）。リクエストがあなたを待ち始めたとき、署名に使うブラウザやアプリが登録を求めたとき、あなたの決定が断られたときに、1 分ほどで通知が届きます（ノードは 30 秒ごとに調べます）。「Agency」の下に、チームとリクエストのタイトルが出ます。タイトルを隠すノードでは「あなたを待っているリクエストがあります」だけです。押すと、そのリクエストがインボックスで開きます（登録の求めなら「設定」の「署名に使うブラウザとアプリ」）。テスト用のボタンはありません。すぐに見たいときは、チームのエージェントに、あなたを待つ質問を出してもらってください。
4. **届かないとき。** 関係するスイッチの下に、何が起きているかが出ます。横の ⓘ で、くわしく読めます。「最後の通知が届きませんでした。」は、ブラウザのプッシュサービスが通知を受け付けなかったということで、日時と、どの会社が受け付けなかったかが分かります。ページを開いたときに読むので、新しい答えを見るには開き直します。「通知が届かなくなっています。」は、ノードの鍵が作り直されたということです。「通知を再開する」を押します。「ブラウザが通知をブロックしています。」のときは、ブラウザのサイトの設定でこのアドレスの通知を許可し、スイッチをオンにします。プッシュサービスが通知を受け付けなかったときは、ノードのログに `agency: a push notification was not sent: …` が、ホスト名と返したステータス（つながらなかったときは、そのこと）と一緒に出ます（そのブラウザだけに、1 日のあいだ再送します）。

止めるには、ブラウザごとに「このブラウザで通知を受け取る」をオフにします（そのブラウザはノードから外れ、通知は止まります）。ノードごと止めるには、`config.json` から `webPush` を外して再起動します。何も送られなくなり、ブラウザの通知の登録は、また有効にしたときのために残ります。ブラウザやアプリを開かずに 1 つだけ止めるには、「通知が有効なデバイス」で、その横の「通知を止める」を押します。そこで通知がオンのまま Agency をまた開くと、通知はもう一度登録されます。API でも同じことができます。`GET /api/push/subscriptions` が `id` つきで一覧を返し、`DELETE /api/push/subscriptions/<id>`（ページの書き込みトークンつき）が 1 つ消します。iPhone のプッシュトークンも同じ形で、`GET /api/push/tokens` が `id` とトークンの末尾 8 文字を返し、`DELETE /api/push/tokens/<id>` が 1 つ消します。署名に使うブラウザやアプリの id（`device`）をつけて登録したブラウザや iPhone は、その署名のための登録を解除すると、ノードが通知の登録を消し、ノードのログに残ります（トークンやエンドポイントは書きません）。署名に使うブラウザやアプリの id をつけていない通知の登録は、自分で消すまで残ります。

### ブラウザで話してメッセージを書く

ブラウザに音声認識があり、ページがセキュアコンテキスト（ノードの `https` のアドレス、または `http://127.0.0.1`）であれば、エージェントへのメッセージの入力欄に**話す**ボタンが出ます。押すと始まり、**止める**を押すと止まります。話した言葉は、**設定 → 表示と入力**で選んだ言語（選ぶまではページの言語。選んだ言語はブラウザに残ります）で、入力欄のカーソルの位置に入ります。読んで、直して、入力したメッセージと同じように**送信**で送ります。音声認識が自分で送ることはなく、聞き取っている最中に送信すると、先に聞き取りを止めます。ページが隠れたとき、離れたときも止まります。音声認識のないブラウザ（たとえば Firefox）と、セキュアコンテキストでないページには、ボタンは出ません。

インボックスでも、リクエストの言葉の欄のそばに、同じ言葉と同じ選択の同じボタンが出ます。決める欄の返信やコメントと、ページの場所へのコメントです。話した言葉はその欄に入り、読んでから、送るボタンか ⌘ + Enter を押したときにだけ出ていきます。送るとき（送る前の確認を開くときも）は、先に聞き取りを止めます。

音声認識はブラウザのものであり、Agency のものではありません。音声がどこへ行くかは、ブラウザと言語で決まります。ブラウザが自分の中で（外へ送らずに）認識できるときは、ページがそれを頼みます。そうでないときは、ブラウザが音声をその提供元の認識サービスへ送ります（Chrome と Edge は送ります。Safari は Apple の認識を使います）。ページは、どこへ送るかを伝えて、聞き取る前に確かめます。確かめるのは一度だけで、どの言語にも効きます。音声が Agency に届くことはありません。ノードは音声を見ず、録音はどこにも残らず、ページから出るのは、あなたが送る文字だけで、メッセージとして出ます。オフにするには、**設定**の**表示と入力**で**声で入力**をオフにします。聞き取っている最中なら止まり、同意も取り消されるので、次にオンにするときにもう一度確かめます。オフの間に入力欄のマイクを押すと、この設定が開きます。ノードは、すべてのページに `Permissions-Policy: microphone=(self)` を付けるので、ページに埋め込まれたページがマイクを求めることはできません。許可そのものはブラウザの、サイトごとの設定で、断られたときは入力欄のそばにそう出て、入力は続けられます。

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
- あわせて、そのログインの `.claude.json`（`configDir` の中、`~/.claude` のログインなら `~/.claude.json`）から `oauthAccount.accountUuid` だけを読み、そのハッシュを窓の隣に書きます（`subscription`）。ファイルのほかの部分は読みません。使用量を読ませている別のノード（下記）は、これで 2 つの資金源が同じアカウントだと伝えられたことがわかります。アカウント ID とメールアドレスは、書くことも送ることもありません。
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
- 答えはプランのアカウントを ID で示します。ノードは、Claude のログインと同じく、そのハッシュだけを持ちます。ほかのノードは、2 つの資金源が同じアカウントを伝えていることがわかります。
- API キーのログインにはプランの窓がなく、ログがそう伝えます。Codex は `app-server` を実験的な機能としています。確かめたのは Codex CLI 0.151 です。

### 新しいセッションで使うサブスクリプションを選ぶ

エージェントのセッションを起動するプログラムは、新しいセッションをどのサブスクリプションで動かすかを、ノードに尋ねられます。`funding` の並び順がそのまま優先順で、`collector` を持つ資金源ごとに、7 日窓のしきい値を決められます。

```json
{ "id": "personal-1", "label": "Claude (personal 1)", "kind": "subscription",
  "sevenDayThreshold": 90, "collector": { "type": "claude" } }
```

`sevenDayThreshold` は 1 から 100 までの百分率です（既定は 80）。

`config.json` の `homeOrg` が組織を指し、その組織定義がこのノードにしきい値を書いているとき（`nodes[].funding.sevenDayThreshold`。署名するのは組織のルートだけです）は、その 1 つのしきい値がすべての資金源に当たり、資金源ごとの値は読みません。ほかの組織定義にあるこのノードの記述は読みません。

```json
{ "homeOrg": "acme" }
```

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

`env` には、ログインのディレクトリが入ります。使用量を読むログインとは別のディレクトリでセッションを動かすときは、そのディレクトリも `collector` に絶対パスで書きます。`claude` では `sessionConfigDir`、`codex` では `sessionCodexHome` です。

```json
{ "id": "personal-2", "label": "Claude (personal 2)", "kind": "subscription",
  "collector": { "type": "claude", "configDir": "/Users/alice/.claude-accounts/personal-2",
    "sessionConfigDir": "/Users/alice/.claude-accounts/sessions-2" } }
```

使用量は、これまでどおり `configDir`（`codexHome`）のログインで読みます。ノードが `claude` に更新させるのも、`configDir` のログインです。`pick` と `list` は、セッションのディレクトリを `env` に入れます。ノードがセッションのディレクトリを開くことはありません。そこには、同じサブスクリプションで自分でログインしてください。別のサブスクリプションでログインすると、使用量は別のもののままになります。この設定を知らない版のノードは設定ファイルを受け付けないので、先にノードを更新してから書いてください。

`agency funding list` は、同じ資金源を優先順に、`env` としきい値、いまの状態とともに出力します。すべての設定ディレクトリと、どのログインがしきい値を超えているかを知る必要があるプログラム向けです。資金源ごとに 3 つの旗があり、いつも出力されます。

| 旗 | 真になるとき |
|---|---|
| `overThreshold` | 7 日窓がしきい値に達しているか超えている（100 のときも） |
| `blocked` | プラン自身の上限に達している。7 日窓が 100、または 5 時間窓が 100 でまだ更新されていない |
| `unknown` | いま使用量を読めない（ファイルがない、30 分より古い、窓がすでに更新されている）。このとき、ほかの 2 つは偽です。読めないことは、超えていることとは違うからです |

動いているセッションをログインから移すプログラムは、そのログインが `overThreshold` のときだけ移し、`blocked` や `overThreshold` のログインへは移さないでください。`pick` も、選んだ資金源について同じ旗を出力します。どちらのコマンドも、動いているノードもアカウントの鍵も要らず、秘密は出力しません。`env` にあるのはパスです。

動いているセッションは、始めた資金源のままです。移るのは新しいセッションだけです。使用量は最長 5 分遅れるので、資金源はしきい値を、5 分間の作業で使う分だけ超えることがあります。しきい値は 100 より低めにしてください。

資金源はそれぞれ一人の人が自分で契約しているサブスクリプションで、ノードが受け持つアカウントは 1 つです。したがって、切り替えは一人の人のサブスクリプションの中で行われます。ログインを別の人と共有したり、複数の人のログインをまとめて使ったりしてはいけません。Claude の個人向け規約は、アカウントの共有を禁じています。また、切り替えは上限を回避する手段ではありません。上限に達した資金源は、窓が更新されるまで選ばれません。

### 資金源の更新時刻までの見通し

`agency funding pick` と `list` は、各資金源がいまどこにいるかを伝えます。何セッション動かすかを決めるには、どこへ向かっているかを聞きます。

```sh
agency funding forecast --running personal-1=5 --running personal-2=2
```

コレクターを持つ資金源ごとに、次を JSON で出力します。`used`（7 日窓のいまの使用率）、`resetsAt` と `hoursToReset`、`percentPerHour`（直近 `--hours` 時間、既定は 6 時間の増え方。ノードのコレクターが `usage/<id>.readings` に残す読み取りから求めます）、`reachesThresholdAt` と `reachesThresholdBeforeReset`（その増え方で窓がその資金源のしきい値に達する時刻と、それが更新時刻より前かどうか）、`usedAtReset`（その増え方での更新時刻の使用率。100 を超えることがあります）、そして同じことを 1 文で言う `summary` です。`--tool` で 1 つのツールに絞れます。

`--running <資金源>=<n>` は、その資金源で `--hours` の間に動いていたセッション数で、資金源ごとに 1 回だけ指定します（同じ資金源を 2 回指定すると断られます）。1 セッションは、その増え方を `n` で割った分だけ使うものとして扱うので、これから動かす数ではなく、増え方を測った間に仕事をした数を指定します。`sessions` に、しきい値を超えずに更新時刻まで動かせる同様のセッション数 `canCarry`（動いているものを含む）と、あと何セッション始められるか `more`（負のときは何セッション多すぎるか）が入ります。`--running-from <ファイル>`（標準入力なら `-`）は、件数を手で打つ代わりに、ハーネスのメンバー一覧から取ります。`scrum member list --json | agency funding forecast --running-from -` のように使います。`running` が true で、`standby` が null で、`source` を持つメンバーが、その資金源に数えられます（一覧の `state` は読みません）。このノードにない資金源は別のノードのものなので除き、同じ資金源を `--running` と一覧の両方で指定すると断られます。一覧は「いま動いているメンバー」で、`--running` は「`--hours` の間に動いていた数」なので、同じメンバーがその間ずっと動いていたときだけ一致します。メンバーを増やしたり止めたりした後は、`--hours` を短くするか（読み取りが 1 時間にわたる必要があります）、`--running` で数を指定します。数を多く取りすぎると、1 セッションの使用量が実際より小さく見えるからです。`--running` も `--running-from` もなければ `sessions` はありません。

動いているノード自身のルート（`GET /api/funding/forecast`。Web クライアントと、`agency mcp` の `funding_forecast` ツールが読みます）には、件数の指定は要りません。件数を指定されなかった資金源は、ノードが自分でセッション数を数えます。ノードが載せているチームそれぞれのランタイムにメンバーを尋ね（ハーネスが `describe` に載せる任意の op `members`）、いま動いていて、待機中ではなく、その資金源で動いているメンバーを、チームをまたいで足し上げます。自分用のログインで動いているメンバーと、別のノードの資金源で動いているメンバーは数えません。答えないチーム、または古くて `members` を載せていないランタイムのチームがあると、件数は分からず、件数を指定されなかった資金源には `sessions` を出しません（0 とは言いません）。メンバーは「いま動いている」ものですが、増え方は直近の数時間で測っているので、メンバーを増やしたり止めたりした直後は件数と増え方が合いません。`hours` を短くするか、`running` を指定してください（指定した件数が常に優先されます）。コマンド `agency funding forecast` はチームに尋ねません（ノードが動いていなくても使えるため）。`--running` か `--running-from` を指定してください。

`state` は、増え方が分かれば `ok`、読み取りがまだ 1 時間に満たなければ `notEnoughReadings`（このバージョンで初めて動く前の読み取りはなく、別のツールが使用量ファイルを保つ資金源にも読み取りはありません）、いま使用量を読めなければ `unknown`（`list` と同じ）です。増え方は、最後の読み取りの使用率から最初の読み取りの使用率を引き、その間の時間で割ったもので、使用率は整数のパーセントなので、数時間の増え方は粗くなります。ならすには `--hours` を広げます。使用率が増えていない資金源は `percentPerHour` が 0 で、`reachesThresholdAt` はありません。`pick` と同じく、動いているノードは要らず、秘密は出力しません。

### 組織の進捗を確認する

```sh
agency progress --org acme --days 7
```

動いているノードに（ループバックで、ノードの管理者として）、直近の日数（既定は 7 日、最大 90 日）の組織の進捗を問い合わせ、短い表で出力します。種類別・日別にマージされたプルリクエスト、メンバーの稼働・待機・アイドルの時間と費用、全体の費用、稼働率（メンバーの稼働時間を、稼働とアイドルの時間の合計で割ったもの）、マージされた新機能とプルリクエストあたりの費用、そしてすべてのノードの各資金源の状況（このノードの資金源にはしきい値も）です。`--json` は、表の代わりに `GET /api/orgs/<org>/progress` の答え（[protocol.md](protocol.md) の「Progress」を参照）をそのまま出力します。数字は評価と資金源の画面と同じもので、組織のチームが動くすべてのノードから集めます。ノードに届かないチームは最後に名前が出て、ほかのチームは数え続けます。ノードが動いていて、ノードの管理者が使うものである必要があります。

表には、方針や労力や週の支出を伝えられるチームごとに、費用を作業の種類で分けた測定の割合を方針の割合と並べたもの、作業の種類ごとの費用（作業の種類が見つからなかった分は `unclassified`）、今週の支出と週次予算の対比とその状態（`ok`、80% からは `warning`、超えれば `over`）が加わり、続けて、組織の週次予算に対する今週の支出が出ます。労力や使用量を読めなかったチームにはこれらの数字がなく、名前が出ます。0 とは表示しません。

GitHub が加える数字は、このノードが動かすチームのリポジトリ（`delivery.repos`、それぞれ 1 回だけ）から読むか、ノードの `progress` 設定が挙げるリポジトリから読みます。

```json
"progress": { "repos": ["acme/app", "acme/web"], "ownerRequestLabel": "owner-request", "releaseRepo": "acme/app" }
```

`repos`（最大 50、それぞれ `owner/name`。GitHub Enterprise Server は `host` も指定）は、チームのリポジトリの代わりになります。`ownerRequestLabel` は、管理者が頼んだ issue のラベルです（既定は `owner-request`、カンマは使えません）。`releaseRepo` は、ノードのリリースを切るリポジトリです（タグは `v<リリース>`）。指定がなければ、レビューの対象がちょうど 1 つのときはそのリポジトリを使い、そうでなければ遅れは出しません。表には、クローズした issue（そのうち管理者が頼んだものでクローズしたものの数と未解決の数、未解決で最も古いもの）、切ったリリース、リポジトリごとのマージされたプルリクエスト、そして組織の各ノードについて、そのリリースがデフォルトブランチよりいくつのコミット分遅れているか（`feat` で始まるものの数も。GitHub がすべてを列挙しなかったときは、機能コミットの数は出しません）が加わります。読めなかったリポジトリは名前を挙げ、ほかは数えます。GitHub は、このマシンの `gh` のログインで読み取り専用で読み、読んだ内容はプルリクエストと同じように保持します（「Delivery metrics」を参照）。レビューは、保持してあるものからすぐに答え、まだ保持していないものは最大 8 秒だけ待って、読み込み中のリポジトリとリリースを名前で挙げます（「the numbers are still being read from GitHub; ask again in a moment」）。読み込みは続くので、1 分後にもう一度求めれば揃っています。そのため、再起動した直後のノードでは、最初のレビューでいちばん大きなリポジトリが読み込み中として挙がり、次のレビューでは挙がりません。クローズした issue の数は GitHub の検索 API で数えます。検索には専用のレート制限（1 分に 30 回で、リポジトリ 1 つにつき 2 回使います）があるため、多数のリポジトリ（`progress.repos` は最大 50）を冷えた状態から読むと超えることがあります。断られたリポジトリは使えないものとして名前が出て（0 とは数えません）、1 分後のレビューで読めます。`ownerRequestLabel` に引用符とバックスラッシュは使えません。`agency progress` はノードを最大 90 秒待ちます。ノードがその時間内に答えなかったと出たら、ノードは動いていて読み込み中です。1 分後にもう一度実行してください。

### 測った数字から方針を始める

```sh
agency plan-suggest --org acme --days 28 --margin-percent 25
```

動いているノードに（ループバックで、ノードの管理者として）、直近の日数（既定は 28 日、最大 90 日）の組織の労力を問い合わせ、チームごとに表の 1 行と、測った数字から始めたときの方針を出力します。方針は、チームの費用を作業の種類で分けた割合（合計 100 になる整数のパーセント）と、週次予算（期間の費用を 1 週あたりにしたものに余裕の分（既定は 25 パーセント）を足し、ドル単位に切り上げたもの）です。作業の種類が見つからなかった費用（まだマージされていない作業や、取り消しなど）は、別の割合として表に出し、割合の計算からは外します。分類された費用がないチームには割合がなく、署名する行も出ません。数字が得られなかったチームは、理由と一緒に名前が出て、0 とは表示しません。表の下に、全チームの方針をまとめて設定する `agency team-plan` のコマンドが **1 本** 出ます。1 つの version に 1 回の署名で設定するので、ルートのノードが管理者の本人確認（Touch ID）を求めるのは、チームごとではなく 1 回です。`agency team-plan --org acme --plan app=56/0/28/11/5/88 --plan web=50/50/0/0/0/7` のように使います（`--plan` は `<チーム>=<新機能>/<改善>/<保守>/<負債>/<障害>/<週次予算>` で、割合は合計 100、予算は整数のドルです）。方針はまとめて設定されるか、まったく設定されないかのどちらかです。合計が 100 にならないもの、組織にないチーム、2 回挙げたチームが 1 つでもあれば、すべて断られ、すでにその方針を持つチームはそのままにして名前を挙げます。`--json` は表の代わりに方針を JSON で出力し、`agency team-plan --org acme --from -` がその JSON を標準入力から読みます（`--from <ファイル>` ならファイルから）。`agency plan-suggest --org acme --json | agency team-plan --org acme --from -` は、表が言うはずだった内容に署名しますが、その間にノードが測り直すと、読んだ表と違うことがあるので、先に表を読んでください。JSON に方針がないチーム（分類された費用がないもの）はそのままです。`plan-suggest` は出力するだけで、署名も書き込みもしません。ノードが動いていて、ノードの管理者が使うもので、`effort` の機能を持つ必要があります。

### 別のノードに使用量を読ませる

チームの一部が別のノードで動いているとき、ホームノードは、そのノードのサブスクリプションを自分のものと並べて読めます。それぞれが上限にどれだけ近いかと、2 つのノードの資金源が同じアカウントだと伝えているかがわかります。別のノードが答えるのは、そのノードの管理者が資金源を読むことを許したメンバーだけで、初めは誰にも答えません。ホームノードは、読んだものを Client API の `GET /api/funding` で返します（[protocol.md](protocol.md) の「The owner's view: `GET /api/funding`」を参照）。Web クライアントは、組織の画面のチームの **予算** タブの **契約** に表示します。そのチームに含まれるエージェントのチームを動かすノードごとに、その契約か、読めなかった理由を出し、各カードには、ノードが同じ契約だと伝えている資金源を出します。これはノードの言い分で、資金源が伝えるアカウントから出したものです。画面が確かめたものではありません。このリリースでは、アプリはこれを表示しません。別のノードで次を実行します。

```sh
agency funding allow --org acme --member alice
```

- そのノードにある acme の定義が、いま alice に与えているアカウントの鍵を固定します。答えるのは、alice が acme でその鍵で署名した読み取りだけです。ほかの人には、知らない相手と同じ答えを返します。alice の鍵が変わったあとの alice も同じです。そのときは `allow` をもう一度実行します。
- alice が読めるのは、資金源ごとの ID、ラベル、種類、使用量の窓と読んだ時刻、それに 2 つの資金源が同じアカウントだと伝える値です。アカウントそのもの、メールアドレス、ノードが資金源にどう届くか（ファイル、設定ディレクトリ、プログラム）は読めません。
- `agency funding readers` は、読める人の一覧を出し、固定した鍵がもうメンバーの鍵でなくなったときはそう伝えます。`agency funding disallow --org acme --member alice` で項目を外します。
- これらのコマンドは `config.json` の `federation.fundingReaders` を書き換えます。動いているノードもアカウントの鍵も要りません。動いているノードは、次に `config.json` を書くときに変更を取り込みます。すぐに反映するには再起動します。
- 古いリリースのノードはこの読み取りを持たず（`about` に `fundingReads` がない）、問い合わせを受けません。
- ホームノードは、ほかのノードを `homeNodes` に付けたラベルで呼び、なければそのホスト名で呼びます。ノード自身が名乗る名前は使いません。それぞれのノードを、読めた、見せていない（そのノードがあなたに読ませていない）、提供していない（古いリリース）、届かない（理由つき）のどれかで返します。ノードを読み直すのは 1 分に 1 回までで、一度に読むのは 16 回までです。「同じアカウントだと伝えている」はノードの言い分で、誰にも確かめられません。

## 配送メトリクス

評価の画面には、各チームがどれだけ速く出荷しているかが出ます。種類別にマージした PR の数、開いてからマージするまでの時間、デフォルトブランチの CI が失敗していた時間、リバート、マージした PR 1 件あたりのトークンの費用です（すべての数の定義は [protocol.md](protocol.md#evaluation) にあります）。チームが動いているノードが、そのチームの GitHub のリポジトリから数を計算し、ほかのノードはそこから読みます。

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
- 読み取りしかできないログインを使うほうが安全です。`gh auth login --with-token` に、リポジトリの Pull request、Issue、Actions、メタデータへの読み取り権限と、GitHub のプロジェクト（Issue が In Progress に動いた時刻のため）への読み取り権限をもつ、きめ細かいトークンを渡します。
- 1 つのリポジトリに複数のチーム（たとえば 1 つの組織のノードのチーム、Web のチーム、Apple のチーム）がマージするときは、どのチームもリポジトリ全体の数を表示してしまいます。Issue がどのチームのものかを表す単一選択のフィールド（たとえば `Team`。選択肢はチームごと）をボードに作り、Issue に設定して、各チームの `delivery` に、そのフィールドの名前とチーム自身の選択肢を書きます。

  ```json
  "delivery": { "repos": ["acme/app"], "teamField": "Team", "teamValue": "Keel" }
  ```

  チームは、その選択肢をもつ Issue を閉じる PR だけを数えます。Issue を閉じない PR や、`Team` に値のない Issue を閉じる PR は、どのチームにも数えられないので、Issue を作るときにフィールドを設定します。そうした PR は、リポジトリと種類ごとの件数として数字にも出ます（チームの答えと、org の答えの `withoutTeam`。org の答えでは、各 PR を 1 回だけ数えます）。チームの PR とこれらを合わせると、マージされたすべての PR になります。2 つのキーは組で書きます。片方だけ書くと、ノードは設定の名前を挙げて起動を拒みます。main の CI はリポジトリのものなので、共有するチームには同じ CI の失敗の時間が出ます。キーがなければ何も変わらず、リポジトリの PR をすべて数えます。
- チームのランタイムがメンバーを報告する（`participantMetrics`）と、チームの数には、メンバーごとに、セッションが働いた時間、人の判断を待った時間、空いていた時間、トークンの費用、マージされた PR のうちメンバーのものの数（`merged`。ランタイムが作者を知らないものは `unattributedMerged`）も入ります。ノードは、同じ日数を自分の時間帯で尋ねます。この op がないとき、またはランタイムの答えが尋ねたものと違うときは、メンバーは出さず、ほかは同じです。人の判断を待った時間は、ランタイムが一部の待ちしか見えない場合は下限です。
- GitHub の答えは、リポジトリごとにメモリに保持する（この一覧の最初の項目を参照）ので、画面を読んでもログインのレート制限を使いません。ディスクには何も書きません。
- 労力の画面で改善と新機能を区別するには、ボードに `Work type` という名前の単一選択のフィールドを作り、選択肢を `New feature`、`Improvement`、`Maintenance`、`Tech debt`、`Incident` として、Issue に値を設定します。値のない Issue を閉じる PR は、タイトルの種別で分けます。ラベル `incident` の付いた Issue の fix は障害対応になります。
- 労力の画面（チームのトークンがどの作業種別に使われたか。`/api/orgs/<org>/effort`）は、同じリポジトリと、チームのランタイムが報告するトークン使用量（`tokenUsage`）から求めます。これは推定です。ランタイムは費用を日ごとに報告するので、1 日の費用は、その日にマージした PR の種別に分けます。マージのない日は、次にマージのある日の種別に分けます（規則は [protocol.md](protocol.md#evaluation) にあります）。ランタイムがトークン使用量を報告しないチームは、0 ではなく理由とともに並びます。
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
- **数字をチームに見せる。** チームの harness には、既定では数字を渡しません。管理者が KPI に印を付けます（`agency kpi-add ... --shown-to-teams`、または `agency kpi-set --org acme --kpi activation --shown-to-teams true`。`false` で外します）。これは、ほかの KPI の変更と同じく、定義の新しい版になります。印のあとは、ノードが、その KPI を狙うプランのチームの harness に、その KPI の最新の数字を、その日付と入力元（`manual`、または連携による `connector`。連携に付けた名前は送りません）付きで渡し、ほかは何も渡しません（ランタイムの `view` の `figures`。protocol.md の「Figures for a team's harness」）。チームのプランが狙っていて、印のない KPI は「共有していない」と渡され、「数字がない」とは区別されます。最初の印をルートが署名する前に、組織のすべてのノードが `orgKpiShown` を名乗っている必要があります。
- **読み取り。** `GET /api/orgs/<組織>/outcomes/readings`（数字と同じくノードの管理者だけ）は、チームのプランが epic を狙わせた KPI が、その epic の出荷日の前後でどうだったかを返します。チームの view は完了した epic を限られた間（scrum harness では 30 日）しか載せないため、ノードは、狙われた epic が完了したと最初に見た日を `outcomes/<組織>.ships.jsonl`（同じディレクトリ、ファイルは `0600`。チーム、epic、時刻を持ち、数字は含みません）に書き、変更しません。数字と一緒に保管し、同じようにバックアップしてください。これがないと、チームの view から消えた epic の読み取りはできません。

## リポジトリの保守状態

保守だけを続ける unit（完成したオープンソースのプロジェクトなど）は、成長の数字ではなくリポジトリの状態で見ます。そのためのプラグインが `agency-maintenance` で、挙げたリポジトリごとに、開いている Dependabot のアラートを重大度別に、Dependabot か Renovate が開いたプルリクエストを一番古いものの経過時間とともに読みます。ルールは、開いている critical か high のアラートがないこと、7 日より古い更新のプルリクエストがないことです。アラートが無効なリポジトリは 0 ではなく「読めません」と出て、そのルールは不明になります。

対象のリポジトリの Dependabot アラートとプルリクエストを読める GitHub トークンを作り、ノードのプロセスの環境変数に入れ（unit ファイルや launchd の plist に書きます。`config.json` には書きません）、`config.json` にプラグインを挙げます。

```json
"plugins": [
  { "id": "agency-maintenance",
    "keys": [{ "name": "GitHub token", "env": "AGENCY_GITHUB_TOKEN" }],
    "settings": { "repos": ["acme/app", "acme/web"] } }
]
```

`repos` は `owner/name` を 1 行ずつ、30 件まで、1 行は 80 文字までで、同じリポジトリを（大文字と小文字の違いを除いて）2 回挙げることはできません。そうでない行があるとノードは起動を断り、その行を挙げます。ノードを再起動し、プラグインをオンにして（`POST /api/plugins/agency-maintenance/on`）、unit に付けます。`api-origin` は省けます。`https://ドメイン名` の形（ポートがあればそれも。認証情報、パス、クエリは付けません）で、自分の組織が持つ GitHub の API（たとえば `https://api.acme.ghe.com`）を指します。GitHub Enterprise Server は API を `/api/v3` の下に置くので、`https://ドメイン名/api/v3` と書きます（パスはこれだけで、最後に `/` は付けません）。省くと `api.github.com` を読みます。そうでない値や、公開のインターネットにない場所（`localhost`、プライベートやリンクローカルのアドレス）を指す値だとノードは起動を断ります。名前への接続は、名前を引いて全てのアドレスが公開のものだと確かめたときだけ行います。トークンは、この項目が指す 1 つの接続先（`api-origin` がなければ `api.github.com`）の、指したパスの下だけに送られ、ログにも、エラーにも、答えにも出ません。送るものは `docs/data.md` に、プラグインの答えは `docs/protocol.md`（「Plugins」）にあります。


## 組織を unit の形に移す

組織は、ルートが unit の形に移すまで、部署とチームで書かれています。unit は入れ子にできる区画で、ハーネスが動かす区画がチーム、ほかに組織のエージェントと、各 unit と組織の責任者があります。移行は署名つきの 1 つの版で、あとには戻せません（以後の版も unit の形で書かれます）。ルートのノードで実行します。

```sh
agency org-shape --org acme
```

このノードで動くチームのランタイムを読み、署名する内容を表示します。内容は、移行、各チームが挙げるエージェントごとのエージェント（名前を id にしたもので、組織にその id がすでにあるときはチームの id を前に付けます）、そして、チームのリーダーがそのエージェントのとき、または人のときはチームの `people` が指す組織のメンバーのときに、そのリーダーを unit の責任者とすることです。この表示には、各エージェントのランタイム上の名前、チーム、label を並べて示します。各値は引用符で囲み、引用符とバックスラッシュをエスケープするので、名前が自分の列を終わらせることはできません。label がメンバー、まだ参加していない人、外部の関係者の label に似ている（キリル文字の А をラテン文字の代わりに使うなど）、その label を含んでいる（`Owner (Alice)`）、またはラテン文字と別の文字体系の似た文字が混ざっているエージェントには、その下に警告を出します。最後の行には件数を示します（`org-apply` の表示も同じです）。エージェントの label は、組織のメンバー、まだ参加していない人、外部の関係者の label と同じ（大文字小文字と空白は無視）のとき、またはチームの `people` がそのランタイム上の名前を組織のメンバーに割り当てているときは、除外して理由を示します（label はランタイムが報告するもので、人に見せかけてはならないためです）。`agent-add` と `org-apply` も、そのような label を断ります。署名したあとで、作った各エージェントについて、このノードの `config.json` のチームの `people` に項目を書きます（ランタイム上の名前をその id に対応させます。そのチームの `people` にその名前がまだないときだけです）。リーダーが unit の責任者になった場合に、チームのハーネスの食い違いとして印が付かないようにするためで、反映するにはノードを再起動します。署名の前に確認するので、組織の鍵の確認は 1 回で済み、その確認の文言は、一覧がどれだけ長くても、削除とチームへの変更をすべて挙げます。別のノードで動くチームは読みません。そのノードのエージェントは `agent-add` か `org-apply` で足します。`--yes` は確認せずに署名し、`--plain` は移行だけを行います（エージェントも責任者も付けません）。

次の場合は、理由を添えて断られます。部署とチームが同じ id のとき（名前の変更はないので、別の id の部署を作り、古い部署の中身を移して、消します）、組織がすでに unit の形のとき、組織のノードに `unitShape` を持たないものがあるときです。最後の場合は、遅れているノードをすべて挙げます。そのノードを更新してから `agency sync` を実行し、もう一度試します。チームの id は移行しても変わりません。

unit の形になったあとは次のコマンドを使います。

- `unit-add --org acme --unit studio --label Studio [--parent product] [--head alice]` で、ハーネスが動かさない unit を足します。`unit-set` は `--label`、`--parent`（`--no-parent`）、`--head`（`--no-head`）を変え、`unit-remove` は何も持たない unit を消します。`unit-set --node https://agency.example.com` は、unit をチームにします。動かすのは、そのオリジンのノードのハーネスです。`--no-node` でチームでなくします。ルートのノードは、`team-add` と同じく、先にそのノードを読みます。版がチームを置いたノードは、そのチームを動かせるなら、その版からコマンドも再起動もなしにチームを提供します（「チームランタイム」を参照）。すでにノードにあるチームは `team-move` で動かし、プランのあるチームは、`team-plan --none` でプランを消すまで場所を変えません。`team-remove` と同じく、このノードの `config.json` がまだそのチームを動かしているあいだは、`--no-node`（と `node: null`）を断ります。先に `teams` から外します。unit の入れ子は 16 段まで、組織の unit は 200 までで、超えると上限を挙げて断ります。
- `unit-budget --org acme --unit product=1000 --unit web=300 [--clear studio]` は、各 unit の週次予算を、API 価格での米ドル整数（上限 1000000）で、1 つの版・1 回の署名でまとめて設定します。本人確認は 1 回で済み、すべて設定するか何も設定しないかのどちらかです。存在しない unit、同じ unit を 2 回指定したもの、方針を持つ unit（その予算は方針のもの。`team-plan` で変えます）が 1 つでもあると、すべて拒否されます。`--clear <unit>` は unit の予算を外し、すでに指定どおりの unit はそのまま残して名前を挙げます。unit が配下の unit に配分した額がその unit 自身の予算を超えてもかまいません。`GET /api/orgs/<org>/budget` が `exceeded` で知らせるだけで、拒否も停止もしません。組織の枠は、最上位の unit が1つだけのときのその予算です。組織の全ノードが `unitBudgets` を載せてから、root は最初の予算に署名します。
- `agent-add --org acme --agent app-lead --label "App lead" [--unit app]`、`agent-set`、`agent-remove` で、組織のエージェントを変えます。エージェントは鍵もアカウントも署名に使うブラウザやアプリも持たず、署名も回答もしません。unit や組織の責任者になっているエージェントは、別の責任者を決めるまで消せません。
- `org-head --org acme --head alice` で組織の長を決めます。`--none` なら、ルートの人に任せます。
- 責任者は、組織の人かエージェントです。何も決める権限はなく、組織図で誰が誰に報告するかを示すだけです。
- 委任を使うと、組織のメンバーは、unit の下の変更を、毎回組織の鍵を使わずに自分の鍵で署名できます（agency#684）。
  - `sequencer-key-set --org acme` は、ルートのノードに組織のシーケンサ鍵を作り、版に書きます。ノードは、unit の鍵が署名した版ごとに、この鍵で印を付けます。人の操作も組織の鍵も要りません。鍵はデータディレクトリの外に置き、書き出しやバックアップには入れません。macOS では、ログインキーチェーンに専用の名前（「agency sequencer key」）の項目として置きます。この項目は、作った `agency` のバイナリだけが、キーチェーン自身の確認なしに読めます。同じ所有者の別のプログラムが、黙って読むことはできません。版に印を付けるときは、だれにも尋ねません（Touch ID も使いません）。Linux では専用のファイル（`~/.config/agency/sequencer-keys/`、ファイルの所有者だけが読めます）に置きます。macOS でもファイルに置きたいときは、鍵を作るときと、ノードを動かすたびに `AGENCY_SEQUENCER_KEYS_IN_FILES=1` を設定します。キーチェーンの項目とファイルは、互いを読みません。それ以外の環境では、`AGENCY_SEQUENCER_KEYS_IN_FILES=1` を設定しない限り断ります。`agency` を更新または作り直すと（署名の身元がないビルドは、キーチェーンから見て別のプログラムです）、キーチェーンは新しいプログラムに鍵を黙っては渡さなくなります。ノードは答えを待たないので、unit の鍵が署名した版には印が付かなくなり、`agency status` とエラーがその理由を示します。`sequencer-key-set --org acme` をもう一度実行してください。更新後のプログラムが自分で作った鍵を新しい版に書き、古い鍵は版が書けたあとで消します（キーチェーンが消させない古い項目はログインキーチェーンに残るので、キーチェーンアクセスで「agency sequencer key」を削除してください）。鍵を設定し直すと、置き換えた鍵と、書けなかった版のために作った鍵は、いつも消えます。
  - `unit-key-set --org acme --unit dev --account bob --public-key <鍵> --units 20 --agents 20` で、`dev` を bob の鍵に委任します。2 つの数は、その鍵が署名する版で `dev` の下に置ける unit の数と、`dev` の中に置けるエージェントの数の上限です。`unit-key-remove` は、版を作って委任を外します。
  - `unit-key-suspend --org acme --unit dev` は、なくしたかもしれない鍵のために、その鍵が署名したものにルートのノードが印を付けないようにします。その鍵から先へ渡された委任の鍵も同じです。すぐに効き、版は作りません。`unit-key-resume` で元に戻します。停止するのは、`dev` の鍵としてのその鍵です。`dev` に新しい鍵を設定すればすぐに使え、同じ鍵をもう一度 `dev` に設定しても停止したままです。
  - 委任が名指しするメンバーや unit を消すと、委任を外すまで断られます。
  - メンバー自身のノードで `unit-key-create --org acme --unit dev` を実行すると、鍵を作り、その公開鍵を表示します。これをルートのノードの `unit-key-set` に渡します。鍵は組織の鍵と同じように保管され、確認の表示には毎回その変更を、削除は必ず挙げて示します。キーチェーン（`rootKeys: keychain`）なら、署名のたびにあなたの操作を求めます。ファイルに置く場合は、所有者と同じ権限で動くプログラムが求めればそのまま署名するため、コマンドはそう伝え、Linux 以外では `AGENCY_UNIT_KEYS_IN_FILES=1` を設定しない限り断ります。
  - その後 `unit-apply --org acme --unit dev --file changes.json` で、`dev` の下の変更の一覧をその鍵で署名し、ルートのノードに送ります。ファイルの形式は `org-apply` と同じです。ルートのノードは印を付けて送り出し、その側では組織の鍵も確認も使いません。ルートのノードに新しい版があれば、あなたのノードはそれを取り込み、変更を 1 回だけ署名し直します。古いリリースのルートのノードは、受け付けないと答えます。
  - **unit をエージェントへ委任する**（エージェントへの委任。その unit のエージェントが、毎回あなたの確認なしで署名します）。ルートのノードで `unit-key-set --org acme --unit dev --agent scout --public-key <鍵>` を実行すると、`--reach-units`、`--reach-agents`、`--reach-externals` で範囲を絞らない限り、unit 全体（その下の unit とエージェント。あとから追加したり移したりしたものも含み、削除するときに委任を設定し直す必要はありません）を渡します。範囲を指定した場合は、指定した一覧のままです。一覧にあるものを削除すると、同じ版で一覧からも外れます。先に組織のすべてのノードを、`agentUnitWholeSubtree` を持つリリースにしてください。`--until` で期限を、`--per-hour` と `--per-day` で鍵が署名できる版の上限を、`--removals-per-version` と `--removals-per-hour` で、超えるとあなたの署名を待つ削除の数の上限を（どれも省略でき、省略した上限はありません）、`--budget-ceiling-usd` で週次予算をどこまで引き上げられるかを定め、`--under` で上の委任から引き継がせます。人や署名に使うブラウザとアプリに鍵を与える変更、委任を設定する変更は、エージェントの鍵では印を付けず、あなたが署名するまで署名待ちの変更としてノードに残します。
  - エージェントが動く場所では、`unit-key-create --org acme --unit dev --agent scout` がそのアカウントだけが読めるファイル（`$XDG_CONFIG_HOME/agency/agent-keys/`、git の作業ツリーの中には作りません）に鍵を作り、上のコマンドに渡す公開鍵を表示します。その OS アカウントのどのプロセスもファイルを使えるので、鍵を持つエージェントごとに別のアカウントで動かしてください。`unit-apply --org acme --unit dev --agent scout --key-file <ファイル> --file changes.json [--note "<リクエストした人の言葉>"]` は、`dev` の下の変更の一覧をそのエージェントとして署名してルートのノードに送ります。ルートのノードは印を付けるか、所有者の署名待ちにしたと答えます。
  - **引き戻し。** ルートのノードで `unit-take-back --org acme --unit dev [--version <n>]` を実行すると、鍵が変更できるものすべてを版 `n`（既定は、その unit の鍵が最後に署名した版の 1 つ前）に戻すと何が起きるかを示し、組織の鍵で署名して、同じ手順で `dev` とその下のすべての委任の鍵を停止します。再開は `unit-key-resume` です。`unit-key-suspend` だけなら、版を作らずに印を付けるのをやめます。ルートのノードで実行した `agent-key revoke` は、鍵がその許可と同じ委任も停止します。別のノードで実行した場合は、ルートのノードが停止または削除するまで委任が続くと表示します。
- `dept-add`、`dept-set`、`dept-remove`、`team-add`、`team-dept`、`team-set`、`team-move`、`team-plan`、`team-remove` は、どちらの形でもそのまま使えます。unit の形では、チームを別のチームの下に置けます（`team-dept --dept <チームの id>`）。
- `org-apply --org acme --file changes.json` は、あとの組織替えのために、変更の一覧を 1 つの版として適用します。全部か、何もしないかのどちらかで、組織が断る変更が 1 つでもあれば何も書きません。ファイルは JSON で、書かなかった項目はそのままになり、`null` で空にできます（新しい unit、エージェント、まだ参加していない人には `label` が要ります。まだ参加していない人は `seats` に書き、`seat-add --unit` と `seat-set --unit` でも unit に置けます。unit の `node` は、`unit-set --node` と同じく、その unit をそのノードが動かすチームにし、`null` でチームでなくします。すでにノードにあるチームは `team-move` で動かします）。

  ```json
  {
    "units": [ { "id": "studio", "label": "Studio", "parent": "product", "head": "alice", "node": "https://agency.example.com" } ],
    "agents": [ { "id": "planner", "label": "Planner", "unit": "studio" } ],
    "seats": [ { "id": "carol", "label": "Carol", "unit": "studio" } ],
    "head": "alice",
    "remove": { "units": [], "agents": [] }
  }
  ```

  消す指定は最後に処理するので、1 つのファイルで、エージェントから責任者を外して、そのエージェントを消せます。
- `config.json` のチームの `people` にはエージェントを書けます。チームのハーネスがリーダーと呼ぶ相手を、組織図が示せるようにするためです。
- 組織を unit で書いたあとは、root がチームの既定の回答者とメンバーの名前を、`config.json` ではなく組織の定義に書けます。`agency team-parties --org acme --team app --owner alice --participant lead=planner` のように、チームのハーネスがメンバーを呼ぶ名前、続けてそのメンバーである組織のエージェントや関係者の id を渡します（メンバーごとに `--participant` を繰り返し、`--clear` で定義から外します）。チームのノードは再起動なしで定義から読み、`config.json` のそのチームの `owner` と `people` はもう読みません。食い違う項目は `agency status` が挙げます。先に、組織のすべてのノードが capability `teamParticipants` を挙げている必要があります。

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
- 新しいバイナリは、コピーの上で、キーチェーンのコード署名の証明書で署名し（`scripts/sign-macos.sh`。署名の目的は、上のログインキーチェーンの説明にあります）、署名したコピーをインストールします。証明書がなければ、そのまま入れて、更新のたびにキーチェーンが改めて尋ねることを知らせます。証明書が見つかったのに署名に失敗したときは、ノードに触れずに止まります。CI（`CI` 変数が設定されているとき）では、`AGENCY_CODESIGN_IDENTITY` で指定した証明書でだけ署名し、キーチェーンが尋ねて待つ場合は `AGENCY_CODESIGN_TIMEOUT` 秒（120）で止まります。答える人がいないためです。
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
- チームのノードは、公開インターネット上のアドレスに置く必要があります。ノードは、チームを `localhost`、ループバック、プライベート、リンクローカル、未指定のアドレスに置く版を書かず、ほかのノードからも受け取らず、ほかのノードへの接続も公開アドレスにだけ行います。同じ LAN のノードやテストでは、組織のすべてのノードに `"federation": { "allowLocalOrigins": true }` を設定して再起動します。そうすると、そのような origin を書き、受け取り、接続します。ただしエージェントの鍵が署名した版では、常に断られます。

### ノードが受け付ける最も古いアプリのリリース

アプリは呼び出しのたびに自分のリリースを伝え、`agency status` は、このノードが見たリリースを、最後に見た時刻とともに挙げます。Client API の変更で古いアプリを切り捨てるときは、このノードが受け付ける最も古いリリースを、プラットフォームごとに `config.json` に書きます。

```json
"oldestApp": { "ios": "0.4.0", "macos": "0.4.0" }
```

- ディスカバリー（`/api/about`）は、これをあなたのアプリとゲストのアプリに伝えます。アプリは起動時に自分と比べ、自分が古ければ、壊れた画面を見せる代わりに更新するよう伝えます。ほかのノードはこれを読みません。
- `agency status` は、見たアプリの上にこれを書き、これより古いリリースに印を付けます。
- プラットフォームは `ios`、`macos`、`android`、`windows`、`linux` のどれかで（最後の二つはデスクトップアプリです）、リリースはちょうど `MAJOR.MINOR.PATCH` の形です。それ以外は、`config.json` のほかの設定と同じく、起動時にノードを止めます。
- 必要な変更がないあいだは書きません。書かないノードは、受け付けるリリースに下限を設けません。
- 動いているノードは、次に `config.json` を書くとき、または再起動したときに変更を取り込みます。すぐに反映するには再起動します。
- これより前のリリースは、`oldestApp` を含む `config.json` を断ります。前のリリースに戻す前に、この行を消します。
- `windows` と `linux` を知らないリリースは、`oldestApp` がそのどちらかを挙げていると起動時に止まります。そのリリースに戻す前に、その二つを消します。

### 計測

ノードは、受けたすべてのリクエストの時間を計り、数字を `~/.agency/metrics/` に、UTC の日ごとに 1 ファイル、30 日分書きます。ノード自身のデータで、このマシンの中にだけあります。取りに来る（下のスクレイプ）ときのほかは、外には出ません。リクエストは、一致した route の名前（`GET /api/orgs/{org}/teams/{team}/usage`。id の入った path ではありません）で数えられ、どの route にも一致しないものは `unmatched` の 1 つの系列になり、本文、トークン、クエリ、アドレスは残りません。ノードの管理者は次のように読みます。

```sh
curl -s 'http://127.0.0.1:4400/api/metrics?days=1' | python3 -m json.tool | head
curl -s http://127.0.0.1:4400/metrics            # Prometheus が読むテキスト（ノードの起動から）
```

- `GET /api/metrics?days=<1 から 30>&kind=&name=` は、系列（route、ノードが行う呼び出し、クライアントが報告したもの）ごとに、呼び出しの数、そのうちエラーの数、中央値と 95 パーセンタイルと 99 パーセンタイルをミリ秒で返します。7 日までの範囲では時間ごとにも返します（`hourBuckets=1` を付けると、各時間のバケットも返します。画面が複数の系列の時間を足して全体のパーセンタイルを読むためで、答えは約 1.7 倍の大きさになります）。パーセンタイルは、そのバケットの**上限**です（1、2、5、10、25、50、100、250、500、1000、2500、5000、10 000、30 000 ms）。「p95 100」は、100 ms 以下という意味です。答えには、性能の予算が当てはまる系列（ノード自身の状態から答える読み取り。参照環境で 95 パーセンタイルが 100 ms 以下）と、予算そのものも入ります。
- ノードを自分の数字で縛るには、`config.json` に objectives を書いて、ノードを再起動します: `"metrics": { "objectives": [ { "group": "teams", "p95Ms": 200 } ] }`。`group` は `desk`、`teams`、`usage`、`evaluation`、`outcomes`、`devices`、`push`、`federation`、`metrics`、`other` のどれか（答えの各系列に、その group が書かれます）で、`p95Ms` は 1 から 30 000 です。範囲外の値があると、ノードは起動時に止まり、どれかを伝えます。`GET /api/metrics` は、それぞれについて、聞かれた日数で `met`（95 パーセンタイルが応答時間の目標以内）、`notMet`（95 パーセンタイルのバケットの時間がすべて応答時間の目標を超えている）、`undetermined`（応答時間の目標がそのバケットの内側にあり、測定からは言えない）、`unknown`（その範囲に呼び出しがない）を、そのバケットの上限とともに返します。group 全体についての答えで、kind や name で絞った答えには付きません。
- `agency metrics [--days n] [--kind serve|call|client] [--name <名前>] [--json]` は、同じものを表にして、ファイルから出力します。ノードが止まっていても、鍵なしで動きます。`<=100` は 100 ms 以下（バケットの上限）、`>30000` は最後の境界より遅いこと、BUDGET の列は、性能の予算が当てはまる読み取りについて `ok` か `OVER` です。動いているノードは数字を 1 分に 1 回書くので、直近の 1 分は `GET /api/metrics` にだけあります。
- Web クライアントとアプリは、自分の呼び出しにかかった時間を `POST /api/telemetry` でノードに報告します（1 分ごとにまとめて）。設定は要りません。聞くのはノードの管理者のクライアントだけで、ノードのものでない route は捨てます。数字は `GET /api/metrics` の `client` 系列に出るので、ノードがかかった時間と並べて、人が待った時間を見られます。Web クライアントは、自分を配ったノードに報告します。アプリが報告するのは自分のホームノードだけなので、ノードが持つのは、そのノードをホームノードにしているアプリの数字です。報告するのは iPhone のアプリで、Mac のアプリは報告しません（ノードは系列を `web` か `ios` の名前で分けます）。報告する機能が入る前の版のアプリは、何も送りません。この route を持たないノード（404）に当たったアプリや、ノードの管理者ではないとノードに言われた（403）アプリは、開き直すまで報告をやめます。ノード自身の `serve` と `call` の系列は、報告がなくても揃っています。
- iPhone と Mac のアプリは、自分のクラッシュとハングを `POST /api/diagnostics` で自分のホームノードにだけ報告します。設定は要りません。聞くのはノードの管理者のアプリだけです。報告に入るのは、種類、起きた時間、いくつかの数字、アプリのバージョンとビルド、OS のバージョンと iPhone・iPad・Mac のどれか、そして呼び出しの履歴をビルドの並び（バイナリ、UUID、オフセット、アドレス）として書いたものだけで、パス、アカウント、ノードのアドレス、あなたの書いた文は入りません。ノードは `diagnostics/<yyyy-mm>.jsonl` に 起きてから 90 日たつまで、1 日 200 件、全体で 8 MiB まで保存し、どこにも送りません。`agency diagnostics` で直近のものを一覧できます（`--last 50`、`jq` 用の `--json`）。ノードが止まっていても読めます。
- ノードの管理者だけが読めます。直接のローカルのリクエスト、またはノードの管理者として Access にサインインしたものです。Access が入れた他の人は 403 になります。`/metrics` は、ノードのあるマシンの上でだけ読めるので、Prometheus はそこで取りに来ます（トンネル経由ではありません）。
- `serve` 以外のコマンドは、データディレクトリに何も記録しません。ディレクトリに書けないノードは、持っているものをメモリに保ち、あとでもう一度試します。

### 決定の記録

チームのノードは、そのチームに適用した決定の記録を、長く残します。決定の写しがまだ拒否される 1 週間が過ぎたあとでも、「このリクエストを誰が、どのブラウザやアプリから、いつ決めたか」に答えられるようにするためです。設定は要りません。ノードは決定を適用するたびに、データディレクトリの `audit/<org>/<team>/` に書きます（UTC の日ごとに 1 ファイルで、追記だけです）。読めるのはノードのアカウントだけです。ノードで読むには:

```sh
agency decisions --org acme --team app --since 2026-11-01T00:00:00Z
agency decisions --org acme --team app --json | jq 'select(.member == "bob")'
```

1 行には、決定を適用した時刻、種類、リクエストまたはタスク、メンバー、署名したブラウザやアプリ、代理で回答した場合はまだ参加していないその人または外部の相手が入ります。何を決めたかは入りません。決定の本文と選択は、オンにしたときだけ残します。`config.json` に書いて、ノードを再起動します。どちらのフィールドも省けます。範囲外の値があると、ノードは起動時に止まり、どれかを伝えます。

```json
"audit": { "keepDays": 365, "keepText": false }
```

| フィールド | 意味 | 値 | 既定値 |
|---|---|---|---|
| `keepDays` | 1 日分の行を残す日数。それより古い日は読まれなくなり、そのファイルは、ノードの起動時、その後 1 日に 1 回、次の行を書くときに、まるごと削除されます。チームに新しい決定がなくても、ノードがそのチームを動かさなくなっても同じです | 1 から 3650 | 365 |
| `keepText` | 行に決定の本文と選択も入れるか。オフにすると、それ以降は本文を残しませんが、すでに書いた本文は消えません | `true`、`false` | `false` |

`keepText` が以前に書いた本文を消すには、本文を残していた日のファイルを、ノードのデータディレクトリの `audit/<org>/<team>/` から削除します（たとえば `rm audit/acme/app/2026-11-*.jsonl`）。ファイルはまるごと削除されるので、その日の行は、誰がいつ決めたかも含めて消えます。残す日はそのままです。ノードは読むたびにファイルを読むので、再起動は要りません。日のファイルへの追記は、その日が今日のあいだだけなので、ノードが動いているときは今日のファイルを除いてください。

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
| `agency: team acme/app moved to …: this node takes no decision, message or agent-message notice for it any more` | 組織の最新バージョンが、このノードに置かれたあとのチームを別のノードに置いています。このノードはそのチームについて 409 `teamMovedAway` を返し、このノード宛てに作られた決定とメッセージは、チームの新しいノードで作り直す必要があります。移動が誤りなら、組織の鍵を持つノードで行が示す `agency team-move` を元に戻す向きで実行し、そうでなければチームを `config.json` から外してください。組織がそのチームをこのノードに置いたことがない場合は拒否されず、上の行だけが出ます。 |
| ノードが起動せず、`access.<フィールド> …` または `oidc.<フィールド> …` と言う | その設定のそのフィールドが正しくありません。`config.json` で直します。 |
| ノードが起動せず、`access and oidc are both set …` と言う | どちらか一方だけを残します。 |
| `agency: the access appId is malformed (…)` | `appId` を直します。`access` のほかの部分は有効ですが、アプリのサインインは使えません。 |
| `agency: the access androidApp is malformed (…)` | `androidApp` を直します。アプリケーション ID と、Play Console の書き方のフィンガープリントを 1 から 8 個です。`access` のほかの部分は有効ですが、Android アプリのサインインは使えず、`/.well-known/assetlinks.json` は 404 を返します。 |
| アプリのサインインのシートに `this node signs the app in only through the universal link of its own host; the custom scheme is off (access.allowSchemeSignIn)` と出て、ノードが `via=scheme` に `400` を返した | ノードのホスト名が、アプリのビルドの関連ドメインに入っていないため、アプリがカスタムスキームを求め、ノードが既定で断っています。自分でアプリをビルドするなら、ビルドの `AGENCY_ASSOCIATED_HOST` にそのホスト名を入れます。そうでなければ、`access` の中の `appId` の隣に `"allowSchemeSignIn": true` を設定します（危険は、設定を説明している箇所で確認してください）。 |
| デスクトップアプリのサインインに `this node does not sign the desktop app in; the loopback callback is off (access.allowLoopbackSignIn)` と出て、ノードが `via=loopback` に `400` を返した | `access` に `"allowLoopbackSignIn": true` を設定します（何が起きるかは、設定を説明している箇所で確認してください）。それより前のリリースのノードは、`via (link or scheme)` を含む文で `400` を返します。その場合はノードを更新します。 |
| `agency: refused an Access request (no Access token)` | Access のサインインがないリクエストが Cloudflare から届きました。Bypass が上のパス以外にも及んでいるか、ホスト名の前に Access がありません。 |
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
| `503` `the team runtime's answer is not taken: it …` | チームランタイムは答えましたが、求めた内容ではありませんでした。結果の形が違う、別のチームのビューである、上限を超えている、agency-runtime/1 以外の版である、のいずれかです。チームランタイムの修正か更新が必要です。 |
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

- agency-runtime/1 の `describe`、`view`、`decide` に答えるコマンド。費用の画面を使うなら `tokenUsage` にも答えます。どの呼び出しにも 20 秒以内に答える必要があります。
- `team-add --state-dir` に渡したものと同じ、チームの状態ディレクトリ。
- チームランタイムが呼ぶすべてのツール（scrum のハーネスなら `node` と `gh`）が、launchd の LaunchAgent や systemd のユニットに書かれた `PATH` から見つかること。見つからないコマンドがあるとランタイムが止まり、ノードのログがそう伝えます。
- 自分あてのリクエストは、`to` を省くか `owner` にすること。自分のほかにメンバーがいない組織では、すべてのリクエストが自分あてになります。自分を待っているメンバーは、`waitingOn` が `{ "kind": "person", "person": "owner" }` になります。

ノードは動いているあいだ、30 秒ごとと、ページがチームを読むたびに、チームランタイムにビューを問い合わせます。

### 組織がノードに置くチーム

ノードは、組織定義が自分の `url` に置いたチームを提供し、定義がチームをよそへ移すか消すと、次に受け取った版から、再起動なしに提供をやめます。チームが保存したものは消さないので、チームを置き直せば元に戻ります。`team-add` は `config.json` の `teams` にチーム自身の項目を書きます。そうした項目がなくても定義がノードに置いたチームは、すべてのチームに共通のコマンド `runtime` で動きます。

```json
"runtime": {
  "command": ["/usr/local/bin/scrum", "runtime"],
  "env": { "SCRUM_STATE_DIR": "/srv/teams/{org}/{team}" }
}
```

`{org}` と `{team}` は、引数の全体か、`/` で区切られた部分の全体であれば、チームの id に置き換わります。こうしてチームごとに別の状態ディレクトリになります。チームがノードに置かれる前に、そのディレクトリを `scrum init` で準備してください。

組織がこのノードで動かすランタイムの種類を決めているとき（`homeOrg` が指す組織の定義の `nodes[].runtime`）は、種類ごとのコマンドを `runtimes` に `runtime` と同じ書き方で書きます。名前が指すコマンドが、`runtime` の代わりにチームを動かします。

```json
"runtimes": {
  "scrum-harness": {
    "command": ["/usr/local/bin/scrum", "runtime"],
    "env": { "SCRUM_STATE_DIR": "/srv/teams/{org}/{team}" }
  }
}
```

組織が決めた名前のコマンドが `runtimes` にないときは、ほかのコマンドで代わりに動かすことはしません。書き足すまでチームは提供されず、`agency status` にそう出ます。

`teams` にあるチームの項目は、`runtime` の代わりにそのチームを動かし、`delivery` を与えます。チームの既定の回答者、メンバー、エージェントに書けるブラウザやアプリは定義が決めます。定義が既定の回答者を決めたチームでは、項目のそれらは読みません。定義がここに置いたチームでも、定義が既定の回答者を決めておらず `config.json` に項目もないあいだ、`config.json` に動かすコマンドがないあいだ（`runtime` がない、またはホームの組織が決めたランタイムのコマンドが `runtimes` にない）、エージェントの鍵が足したチームならルートが署名した版にそのチームが入るまでのあいだは、提供しません。人が署名した版までさかのぼる組織の版をノードが保管していないとき（`agency audit` に保管していない版が出ます）は、`config.json` に項目があるチームも含めてどのチームも動かさず、欠けた版が戻るか、ルートが署名した版にそのチームが入るまで待ちます。どのチームがなぜそうなのかは、`agency status` とノードのログに出ます。

### エージェントのツール：`agency mcp`

このノードのチームのエージェントは、`agency mcp` を使って Agency 自体を通して、あなたに尋ね、あなたの答えを読み、あなたのメッセージに答えられます。`agency mcp` は、標準入出力で MCP を話すプログラムです。ハーネスは、エージェントごとの MCP の設定に、そのエージェント自身の名前で次のように書きます。

```json
{ "mcpServers": { "agency": { "command": "agency", "args": ["mcp", "--org", "acme", "--team", "app", "--as", "backend"] } } }
```

- **ツール。**
  - `ask_owner`：あなた、または `to` が名前を挙げた人への質問か提案。決めるのに必要な説明を付けられます（書き方はツールの説明に書いてあります）。
  - `page_guide`：リクエストの本文を自分のページにする前に読む、短い書き方の手引き（[request-page-guide.md](request-page-guide.md)）。
  - `page_template`：リクエストの選択肢を入れた、そのまま動くページのひな形。エージェントは一から書かずに、これを直して使います。

  MCP のスキルを受け取れるランタイム（Claude Code 2.1.331 以降）には、`request-page` スキルも渡します。中身は同じ手引きと、`page_template` からリクエストを出すまでの手順、ページの例 2 つです。`ask_owner` は、決まりを破るページ（リンク、独自の色、箇所のない選択肢、決めたように見えるボタン）を見つけると、何も送らずに、問題ごとに場所と直し方をエージェントに伝えます。
  - `my_requests`：自分のリクエストと、そのスレッドにあるあなたの答え、自分へのあなたのメッセージ。
  - `reply`：自分のリクエストのスレッドへの返信。
  - `close_request`：あなたの答えをもとに動いたあと、何をしたかの一言を添えて、自分のリクエストを閉じる。
  - `directory`：何を誰に尋ねるか。
  - `talk_reply`：あなたのメッセージへの答え。
  - `funding_forecast`: `args` が `"--reads-numbers"` で終わるエージェントだけが使えます。組織の進み具合を確かめるエージェントのためのもので、このノードの各資金源がどこへ向かっているか、更新時刻までに何セッション入るかを返します（`agency funding forecast` と同じです）。あなたが何にいくら払っているかが分かるので、そのエージェントだけに付けてください。これは見せるかどうかの選択で、守るためのものではありません。このマシンのどのプロセスも loopback でノードに、あなたとして届くので、ローカルのエージェントなら、フラグがなくても `GET /api/funding/forecast` を自分で呼べます。フラグが決めるのは、どのエージェントにこのツールを見せるかだけです。
  - `org_progress`: `funding_forecast` と同じエージェントだけが使えます。直近の日数の組織の進み具合（マージされたプルリクエスト、クローズした issue とあなたが頼んだこと、リリース、メンバーごとの時間と費用、稼働率、機能あたりの費用、資金源、チームごとの方針と測定した割合の並び、今週の支出）を、`agency progress` が出す表と同じ形で返し、表のあとにデータが付きます。見せるかどうかの選択で、守るためのものではない点も同じです。ノードが古くてこれを持たないときは、`agency mcp` は起動を断ります。

  エージェントが出したリクエストは、ほかのリクエストと同じく、Web と電話の受信箱に届きます。
- **ハーネス。** 書き込みは、ノードがチームランタイムを通して行います。チームランタイムは `describe` に `ask`、`reply`、`talkReply` を挙げている必要があります。挙げるまでは、ツールは「ハーネスがまだ受け付けない」と答えます。
- **このマシンだけ。** ノードはループバックで呼ばれ、そこではこのマシンのどのプロセスもあなた、つまりノードの管理者として扱われます。Access やほかのサインインの後ろにあるノードでは、このマシンのプロセスがあなたとして書き込むことは、これまでどおりありません。これらのツールを通してエージェントとして動けるだけで、ノードの管理者として動くことはありません。そのため `--as` はエージェントの名前であって、パスワードではありません。ノードはエージェント同士のリクエストとメッセージを分けますが、このマシンのプロセスをあなた自身のルートから遠ざけはしません。ここでは、あなたとして動いてよいエージェントだけを動かしてください。
- **ローカルのクライアントを断るノードでは、ループバックでは使えません。** `"localClients": false`（上記）のノードは、ループバックでの `agency mcp` を断ります。代わりに、エージェントごとに自分用の鍵を渡します（次の節）。
- ノードが動いていて、`agentTools` を挙げるリリースである必要があります。

### 自分用の鍵を持つエージェント

エージェントの鍵があると、1 つのエージェントが、あなたとしてではなく、自分のツールを使えます。ほかのアカウントもログインするマシン（`"localClients": false` のノード）や、ノードとは別のマシンで使います。鍵が働くのは、その 1 つのチームの 1 つのエージェントとしてだけで、あなたとしては決して働きません。あなたが取り消すか、期限が切れるまでです。

1. **エージェントが動くところで**、エージェントが動くアカウントで実行します。

   ```sh
   agency agent-key new --org acme --team app --as backend
   ```

   秘密鍵を `~/.config/agency/agent-keys/acme-app-backend.key` に書き（そのアカウントだけが読めます）、公開鍵と、許可するためのコマンドを表示します。git の作業ツリーの中には書きません。エージェントは作業ツリーで作業するので、そこにある鍵は `git add` 1 回でリポジトリに入ってしまいます。
2. **チームを動かすノードで**、あなたが許可します。

   ```sh
   agency agent-key add --org acme --team app --as backend --key <公開鍵>
   ```

   `--days` を渡さなければ 90 日有効です（最大 365 日）。チームの `people` が組織の定義のエージェントに与えている名前には、ほかの名前と同じように鍵を出します（チームの既定の回答者は、その `people` を通してそのエージェントに書けます）。`people` が組織のメンバーに与えている名前、定義にもうない id に与えている名前、このノードがその組織の定義を持たないときに与えている名前は、どれも断られます。鍵は人にはなりません。

   `--from` に、エージェントのマシンが呼び出すときのアドレス（`203.0.113.7`）かネットワーク（`203.0.113.0/24`）を渡すと（複数あればその数だけ渡します）、鍵はそこからしか使えません。ファイルを写してほかの場所で使っても断られます。`--from` がなければ、どこからでも使えます。渡すアドレスは、`agency agent-key list` が示す、その鍵を最後に使ったアドレスです。
3. **エージェントの MCP の設定**に鍵を書き、エージェントが別のマシンにいるときはノードの URL も書きます。

   ```json
   { "mcpServers": { "agency": { "command": "agency", "args": ["mcp", "--org", "acme", "--team", "app", "--as", "backend", "--key", "/home/backend/.config/agency/agent-keys/acme-app-backend.key", "--node", "https://work.example.com"] } } }
   ```

   `--node` がなければ、このマシンのデータディレクトリのノードを呼びます。`--node` は、ノードに設定された URL（その `url`）です。呼び出しはどれも、そのノードのためだけに署名されます。鍵のファイルは、ssh が秘密鍵を読むように読みます。リンクではない通常のファイルで、あなたのものであり、あなただけが読み書きでき、拡張 ACL がないこと。そのファイルが入っているディレクトリも、あなたのもので、グループやほかの人が書き込めないこと。git の作業ツリーの中にある鍵のファイルも断ります。起動するときに 1 回呼び出し、ノードが断ったら理由を示して止まります。鍵と一緒に `--reads-numbers` は渡せません。

- **できること。** 上のツールのうち `funding_forecast` と `org_progress` を除いたものを、そのエージェントとしてだけ使えます。鍵で出したリクエストは、鍵で来たことを示す印つきで受信箱に出ます。あなたが鍵を取り消すと、取り消されたことを示す印に変わります。
- **確かめる、止める。** `agency agent-key list` は、鍵ごとのエージェント、状態、期限、最後に使われた時刻とアドレスを示します。`agency agent-key revoke <フィンガープリント>` は、再起動なしで、次の呼び出しから鍵を止めます。その鍵で書かれ、まだ届いていないエージェントメッセージは、そのあと届けられません。エージェントを組織から外しても鍵は止まりません（鍵はランタイム上の名前のためのもので、組織の id は名前に届きません）。エージェントの仕事が終わったら鍵を失効させてください。一方、チームの `people` がその名前を、組織がもう持たない id に対応づけている場合は、そのエージェント宛てのメッセージと、そのエージェントが書いて待っているメッセージは止まります。
- **エージェントの仕事が終わったら取り消してください。** 鍵は、どのセッションのために作ったかにかかわらず、ファイルを持つ誰にでも効きます。
- **分けられないもの。** 同じ OS のアカウントのプロセスは、互いの鍵のファイルを読めます。互いに分ける必要のあるエージェントは、それぞれ別のアカウントで動かします。

### チームのエージェントへのメッセージを有効にする前に

チームのノードで、次にホームノードで `agency talk-check --org acme --team app` を実行すると、チームのエージェントへ最初のメッセージを送る前の確認をまとめて行います。何も変えません。各行は、`passed`（合格）、何をすべきかを添えた `FAILED`（不合格）、どこで確認できるかを添えた `not here`（ここでは確認できない）、プログラムでは代われない手順の `by hand`（手で行う）のどれかです。不合格が 1 つでもあれば、コマンドは失敗します。

- **チームの `talk`：** 組織の設定、または組織が何も決めていなければハードウェアの鍵のみ。`config.json` の `talk` は読まず、その行がそう示します。チームへのメッセージをすぐ止める方法は `by hand` の行が示します。最初の本当のメッセージの前に一度試してください。
- **実際のマシンで手で行うこと：**
  - `scrum install` のあと、メンバー全員のセッションを再起動する。
  - スマートフォンから 1 往復する（エージェントのセッションに枠が現れ、返信が戻る）。
  - トークンに見える作り物の文字列を含む返信が、止めた返信として表示される。
  - ブラウザからのメッセージが、鍵の保管場所の理由とともに「ノードが預かっていて、まだチームに渡っていない」と表示される。
  - 離席中のエージェントへのメッセージが、1 時間後に期限切れと表示される。
- **組織の鍵：** キーチェーンにあり、あなたの操作を求めること。このノードのアカウントの鍵ではないこと。これはルートのノードで確認します。そして **あなたのスマートフォン** が、署名に使うアプリとして `hardware` で登録されていること。その接続コードをスマートフォンの表示と見比べます。このチェックは、あなたの署名に使うブラウザやアプリを、鍵の保管場所とともに一覧にします。保管場所を伝える前に登録したものは何も伝えておらず、ファイルの鍵として数えられるため、その名前を示し、アプリからもう一度登録するよう伝えます（登録し直すと保管場所が伝わります）。ループバックアドレスで待ち受け、`url` もループバックのノードは、そのマシンからしか届かず、スマートフォンは届きません。その場合、このチェックはスマートフォンの代わりに、そのマシン上のアプリを、ハードウェアが鍵を保管する形で登録するよう伝えます。
- **ノード自身が見つけたハーネス：**
  - パスは、チームの `SCRUM_STATE_DIR`（なければ `~/.claude/scrum`）と `SCRUM_RUNTIME_SOCKET` から決めます。ソケットを指定していないチームでは、ハーネスが自分で作る専用のディレクトリ（ハーネスが場所を移すことがあります）にソケットがあるので、ランタイム自身の答え（`socket` と `socketDir`。絶対パスで、ソケットがそのディレクトリの中にあること）が場所になります。どちらも、ほかのパスと同じく所有者と権限（ディレクトリは 0700、ソケットは 0600、このノードを動かすアカウントのもの）を検査します。ソケットを指定しているチームでは、ノードの期待をそのまま使い、ランタイムが別の場所を答えれば失敗します。
  - `runtime.talk` は、ハーネスの `config.json` から読みます。
  - どちらも、チームランタイムの答え（`talkSettings`）と比べます。別のチームの代わりに答えるランタイムは不合格になります。
  - `talkSettings` に答えない古いハーネスは不合格になります。その `config.json` の行は、答えるまで `not here` になります。ここで読んだとおりにハーネスがファイルを読むと確かめる手段がないからです。
  
  固定する値は、このノードが信頼する組織の鍵と、チームの所有者・組織・チームです。`custody` は `["hardware"]` のままにします。
- **ガード：** ハーネスがフックを入れる Claude Code の各 `settings.json`（チームの runtime の環境にある `CLAUDE_CONFIG_DIR`、つまりメンバーが動かす Claude Code のディレクトリの `settings.json`。なければ `SCRUM_SETTINGS`、それもなければ `claudeConfigDirs`）。場所は runtime の答えからは決めず、失敗したときは見たファイルを示すで、ハーネスの PreToolUse フックが `Edit`、`Write`、`MultiEdit`、`NotebookEdit` を挙げていること。
- **ハーネスのパッケージ：** すべてのメッセージを確かめる場所です。中のファイルとディレクトリがすべてノードを動かす OS アカウントの所有で、グループやほかの人が書き込めないこと。umask が 002 のマシンでは、クローンしたばかりのものはこれに不合格になるので、`chmod -R go-w` してください。パッケージの外へのリンクはたどり、その先のディレクトリも中まで調べます。
- **上のディレクトリ：** ハーネスのパッケージ、状態ディレクトリ、このノードのデータディレクトリの上にあるディレクトリを、設定どおりのパスとリンクをたどった先のパスの両方で `/` まで調べます。どれもノードを動かす OS アカウントか root の所有で、スティッキービットがない限り（`/tmp` にはあります）グループやほかの人が書き込めないこと。書き込める人は、別のディレクトリと入れ替えられるからです。
- **権限：** このノードのデータディレクトリ、ハーネスの状態ディレクトリ、`talk/`、ソケットのディレクトリは 0700、`config.json` とソケットは 0600（それより厳しくてもよく、グループやほかの人のビットがあるときだけ不合格）で、どれもノードを動かす OS アカウントの所有であること。リンクはたどり、リンク先で判断します。まだ作られていない `talk/` や、ランタイムが常駐していないときのソケットは、不合格にせずそう伝えます。
- **バージョン：** このノードのリリースと、このノードが最後に読んだ組織のほかのノードのリリース（`agency sync`）、そしてそれぞれが `agentMessages` を持つかどうか。
そのため、`view` は軽い処理にしておく必要があります。

アプリからチームのエージェントにメッセージを送るには、[チームのエージェントに話しかける](talk.ja.md)を参照してください。どのブラウザやアプリから送れるか、チームでオンにする方法とオフに戻す方法を説明しています。
