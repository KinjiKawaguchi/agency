# Installing a node

This guide installs an Agency node on a Mac or a Linux machine from source or from a release build, runs it as a launchd agent or a systemd unit, and adds your first device.
It then shows how to make the node reachable from other machines behind Cloudflare Access.
It covers macOS (launchd) and Linux (systemd); a step that differs says which.

The Japanese version is [install.ja.md](install.ja.md). It has the same sections; this English version is the source.

The examples use the account `alice`, the org `acme`, the team `app`, and the host name `agency.example.com`; use your own.
Ids are lowercase letters, digits, and hyphens (`[a-z0-9][a-z0-9-]{0,39}`).

## Requirements

- macOS on Apple silicon or Intel, or Linux on x86_64 or arm64 with glibc 2.34 or later, and systemd to run the node as a service.
- macOS: Xcode Command Line Tools: `xcode-select --install`. Linux: a C compiler, `curl` and the `ca-certificates` package (the node checks the certificates of the services it calls against the system's trusted roots), for example `sudo apt install build-essential curl ca-certificates`.
- Rust, stable, 1.89 or later, from [rustup](https://rustup.rs). Check with `rustc --version`.
- Node.js 24 with npm, to build the web client. Check with `node --version`.
- The team's harness and the tools it uses (see [The team runtime](#the-team-runtime)).

Keep the repository, the data directory, and the team's state directory outside `~/Documents`, `~/Desktop`, and `~/Downloads`.
macOS keeps launchd agents out of those folders unless they get Full Disk Access.

## Build from source

Build the web client first: the node embeds it when it is built.

```sh
git clone <this repository's URL> ~/src/agency
cd ~/src/agency/web
npm ci
npm run build
cd ..
cargo build --release -p agency-node
```

Install the binary at a path that a rebuild or `cargo clean` does not touch. Cargo builds it in `target/release/` of the repository, or in `$CARGO_TARGET_DIR/release/` when that is set.
Copy it under a new name and then rename it, so that a running node never has its binary rewritten in place:

```sh
mkdir -p ~/.local/bin
cp target/release/agency ~/.local/bin/agency.new && mv ~/.local/bin/agency.new ~/.local/bin/agency
~/.local/bin/agency --help
```

The rest of this guide calls it `agency`: put `~/.local/bin` on your `PATH`, or write the full path.
Without `--dir`, `agency` keeps its data in `$AGENCY_DIR`, or in `~/.agency` when that is not set.

### A release build

Instead of building from source, use a release build. Each release has a build for macOS on Apple silicon (`arm64`) only, and builds for Linux on `x86_64` and `arm64` (`uname -m` says `x86_64` or, on Linux, `aarch64` for arm64). A Mac with an Intel processor has no release build: [build from source](#build-from-source). Linux builds need glibc 2.34 or later; Debian 12 or later and Ubuntu 22.04 or later can install the Debian package. [releasing.md](releasing.md) says how releases are made.

#### Check who built the file

Each release lists the SHA-256 of every file it holds in `SHA256SUMS`, and the release workflow of this repository signs that list (Sigstore: no key is kept anywhere, and you check the signature with [cosign](https://docs.sigstore.dev/cosign/)). The `.sha256` file beside a download only tells you that the download is whole: whoever can change a file of a release can change that file too. The signed list tells you who built the file and that it is the one the release holds. Set the three values for what you downloaded (`<owner>/<repo>` is this repository), download the list and its signature with the file, and run the checks:

```sh
repo=<owner>/<repo>
tag=v1.2.3                                  # the release
file=agency-1.2.3-linux-x86_64.tar.gz       # the file you downloaded
gh release download "$tag" --repo "$repo" --pattern SHA256SUMS --pattern SHA256SUMS.sigstore.json --pattern "$file"
cosign verify-blob SHA256SUMS \
  --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp "^https://github\.com/$repo/\.github/workflows/release\.yml@refs/heads/main\$" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-github-workflow-repository "$repo" \
  --certificate-github-workflow-ref refs/heads/main
grep -Fx "# agency release $tag" SHA256SUMS
awk -v file="$file" '$2 == file' SHA256SUMS | sha256sum --check      # on a Mac: shasum -a 256 -c
```

The check names this repository and its `main` as the run that signed, besides the workflow. A pass prints `Verified OK` (cosign), the line `# agency release v1.2.3` with your tag, and `<file>: OK`. If a command prints something else, prints nothing, or fails, do not install the file. The second line names the release the signed list was made for: it must be the version you downloaded, so that the list of an older release put beside the files of a newer one is found. cosign 2 needs `--new-bundle-format` on `verify-blob` ([releasing.md](releasing.md), "Checking a release").

The `# agency release <tag>` line is in the `SHA256SUMS` of the releases made after v0.9.0. For v0.9.0 and the releases before it, run the `cosign` and `awk` commands only, and take the version from the names of the files (`agency-<version>-...`). On a Mac, run the last command with `shasum -a 256 -c`: the system's `sha256sum` does not read a list from standard input.

The macOS build is made by the release workflow too, and is in `SHA256SUMS` of the releases made after v0.9.0: check it as above, with `shasum -a 256 -c` on a Mac. The macOS file of v0.9.0 and of the releases before it is not in the list, and its `.sha256` only tells you that the download is whole; to know who built what you run from those releases, [build from source](#build-from-source).

#### Debian package (Linux)

On Debian and its derivatives, install the package for your architecture first. It installs `agency` at `/usr/bin/agency` and these guides and licenses at `/usr/share/doc/agency/`; it does not install a system service or create a user.

1. Download the `.deb` from the release (the check above downloads it with the list: `file=agency_<version>_<arch>.deb`, where `<arch>` is `amd64` or `arm64`).
2. Check it as above, then install it:

```sh
sudo apt install ./agency_*.deb
agency --version
```

Then create the systemd user unit in [Run it with systemd](#run-it-with-systemd-linux), using `/usr/share/doc/agency/systemd-unit.sh` and `--agency /usr/bin/agency`.
Installing a newer downloaded package with `sudo apt install ./agency_*.deb` upgrades it in place. `sudo apt remove agency` leaves `~/.agency` and your systemd user unit alone.

#### Tarball (macOS or Linux)

1. Download the tarball for your machine from the release (the check above downloads it with the list: `file=agency-<version>-<os>-<arch>.tar.gz`, where `<os>` is `macos` or `linux`).
2. Check it as above, then unpack it and install the binary the way the previous section does:

```sh
tar xzf agency-*.tar.gz
mkdir -p ~/.local/bin
cp agency-*/agency ~/.local/bin/agency.new && mv ~/.local/bin/agency.new ~/.local/bin/agency
```

The tarball also holds the script that runs the node as a service (`launchd-plist.sh`, `deploy-macos.sh` and `sign-macos.sh` on macOS, `systemd-unit.sh` on Linux; see [Run it with launchd](#run-it-with-launchd) and [Run it with systemd](#run-it-with-systemd-linux)), these guides, and the licenses. The binary already holds the web client.

A macOS build of a release is signed with the team's Developer ID certificate and notarized by Apple, and a notarized build runs as it is, even when it was downloaded with a browser. Apple's service is asked the first time it runs, so the Mac needs the network then. Check that a build is notarized with `spctl --assess --type install -vv agency`: a notarized one prints `accepted` and `source=Notarized Developer ID`, and one that is not signed prints `rejected`. Use `--type install`, not `--type execute`: that one is for apps, and for this bare command-line binary it prints `rejected (the code is valid but does not seem to be an app)` with no `source` line, although the build is notarized (seen on macOS 26.2). `codesign -dv --verbose=2 agency` shows who signed it (`Authority=Developer ID Application` and a `Timestamp`), which a signed build shows before it is notarized too. A build that shows no such line (v0.26.0 and the releases before it, docs/releasing.md) is not signed and not notarized: a file downloaded with a browser is quarantined by macOS and will not open; remove the mark with `xattr -d com.apple.quarantine ~/.local/bin/agency` (`gh release download` and `curl` do not add it).

## A local-only node

A local-only node runs on one machine by itself.
It listens on `127.0.0.1` only, so the web client works only on that machine, and the node lets in only requests from that machine.
No other node reaches it and it reaches no other node: there is no tunnel, no Cloudflare, and no push notifications.

[What a node keeps](data.md) lists every file a node writes, what it holds, for how long, and how to delete it, then its keys and what leaves the machine.
Everything it stores stays in its data directory.
That is the node's boundary. The harness that runs the team is outside it: it reads and writes the team's board with `gh`, to the GitHub host its `host` setting names (github.com when it names none), and the agents it starts (Claude Code sessions) send their prompts, which hold what the team works on, to their model provider. The node neither carries nor sees that traffic. If a company's rules do not allow the model provider or the GitHub host to see its work, settle that before the team starts.

### Create the node, the org, and the team

```sh
agency init --account alice --label "Alice" \
  --url http://127.0.0.1:4400 --listen 127.0.0.1:4400 \
  --scrum "$(command -v scrum)"
```

The team runs on this node, at the node's own loopback address, and a node refuses to place a team at a loopback address unless its configuration allows it. Allow it before `team-add`: add `"federation": { "allowLocalOrigins": true }` to `config.json` in the data directory (no node runs yet, so nothing needs a restart). Without it, `team-add` says `team app is placed at http://127.0.0.1:4400, which is not an address on the public internet` and writes nothing. A local-only node has no other node to take a version from or to connect to, so the setting opens nothing.

```sh
agency org-create --org acme --label "Acme"
agency team-add --org acme --team app --label "App" --state-dir ~/teams/app
agency status
```

- `--url` is where other nodes would reach this node. On a local-only node it is its own loopback address, with the same port as `--listen`.
- `--scrum` is the harness's command. Give its full path (as above), or a bare name that the node looks up on its `PATH`.
- `--state-dir` is the team's state directory for the harness. A relative path is stored as an absolute one.
- `org-create` makes a root key for the new org and makes this node its root's node. `team-add` without `--node` runs the team on this node, owned by this node's account.

`agency status` should show the account, `Org acme (Acme), version 2, root key`, and `Team on this node: acme/app (owner alice) runs <scrum> runtime`.

The team's runtime is the harness, and it has to be set up for the team's board before the team answers: run `scrum init` with the same `--state-dir` as `team-add` (see "Setting up a machine" in the harness's README), with `--host <host>` when the board is on a GitHub Enterprise host, and sign `gh` in to that host as the account that runs the node (`gh auth login --hostname <host>`). Until then the team's view answers `503` with `scrum-harness is not configured`, and after that with `the board has not been read yet; a refresh was started` until `gh` has read the board. `agency audit --org acme` lists every version of the org, who signed it, and what it changed, oldest first.

### Ask the team's runtime for the node's proof

The harness can refuse a call that changes the team's work (`prioritize`, `moveTicket`, `createTicket`) unless the node made it, so that a process that only runs the harness's command cannot change the board in the node's name. This is a deterrent, not a boundary: the node's key is a file that every process of the node's account can read (see "Keys" in `docs/data.md`).

1. On the node, run `agency runtime-proof-key`. It prints the node's public key (the node's own key, never an org's root key). Where an org's root key is this node's account key it prints an error instead: move the root first with `agency root-rotate --org <org>`.
2. In the `config.json` of the team's state directory, give the harness the key and start with `warn`: `"runtime": { "nodeProof": { "mode": "warn", "key": "<the printed key>" } }` (add `nodeProof` to the `runtime` section if it has one). The harness then lists `nodeProof` in its `describe`, and the node, which asks again within five minutes, starts to prove each call that changes work.
3. In `warn` the harness takes a call with no proof and counts it, as the finding `M-NODE-PROOF-UNSIGNED` while one came in the last day. When that finding is gone, set `"mode": "require"`: the harness then refuses a call with no proof with 403. A setting the harness cannot read counts as `require` with no key, so that a mistake never opens what it was written to close.

The org's definition can name the key and the mode as well, so that one signed change reaches every team of a node. On the root's node, run `agency node-proof --org acme --node https://host.example --mode warn --key <the printed key>` (add `--label <name>` when the org does not describe the node yet; give `--key` twice while the node's key is replaced; `--off` asks for no proof). Every node of the org has to list `orgNodeProof` first, and each harness keeps to its `config.json` until it is one that reads the proof from the definition (KinjiKawaguchi/scrum-harness#528).

The data directory now holds `account.key`, the node's account key. It signs the node's reads, join requests, and your first device in an org, so anyone who can read it can read what you can read.
The org's root key, which signs every version of the org (its members, devices, and teams), is kept apart from it, in `~/.config/agency/root-keys/` (one file per org and key, readable by its owner only), and is read only when a version is signed.
Keep both on this machine, and out of anything that syncs or shares files.
A backup of the data directory does not hold the root key. Back the root key up on its own, because without it nobody can change the org again: copy `~/.config/agency/root-keys/` to storage that is offline and encrypted (for example an encrypted disk image kept off this Mac), and copy it again after `agency root-rotate`, which makes a new key and removes the old one.
An org made before root keys were kept apart uses `account.key` as its root until you move it to its own key with `agency root-rotate --org acme`.

Give each org a recovery key, so that the org is not lost with the root key: `agency root-recovery --org acme` shows 24 words once. Write them on paper, keep them away from this Mac, and type back the three words it asks for. With the words, `agency root-recover --org acme` moves the org to a new root key made on the node you run it on, 72 hours later (`agency root-recover --org acme --finish`, on that same node). The start names that node, so that your org's other nodes send to it once the recovery is finished; if a node of the org is too old to read that (`recoveryNode`), the command says so and `--without-node` starts the recovery without naming it, and the other nodes go on sending to the node they send to now. In those 72 hours your devices are told, `agency status` shows it, and the node's log says it, and anything the root key signs cancels it, for example `agency root-cancel-recovery --org acme`. Whoever has the words can start a recovery, and only your answer in those 72 hours stops it.

When the root key asks for your presence, the node never signs because someone else asked: a member's new device, a join with your invite, or a device you approve from your phone waits until you run `agency root-sign` on this Mac. It lists every waiting change, then signs them all after one Touch ID press that names them. `agency status` and the desk in the app show what waits; a change that waits 7 days is dropped.

If you have several orgs, each gets its own words by default. `agency root-recovery --org beta --same-words-as acme` instead asks for acme's words and gives beta the same recovery key, so one set of words recovers both. The trade-off: whoever gets those words can start a recovery of both orgs at once (each still waits 72 hours and tells you). Keep separate words for an org that holds other people's work.

On a Mac, keep root keys in the login keychain instead of files: set `"rootKeys": "keychain"` in `config.json` and restart the node. Each signature with a root key then asks for Touch ID or your login password and says what it signs, and other programs cannot read the key without the keychain asking you. A key in the keychain cannot be copied out, so the node moves an org's root there only once the org has a recovery key: run `agency root-recovery --org acme` first, then `agency root-rotate --org acme`. Only the commands that sign as the root read the key (`root-sign`, `root-rotate`, `root-recovery`), so the keychain asks whether `agency` may use it each time: answer **Allow**, never **Always Allow**: depending on how the binary is signed, "Always Allow" could let a binary that replaced `agency` read the key without Touch ID. The keychain knows a program by its code signature, so a binary that is not signed is a different program after every build, and the keychain asks again after each update. `scripts/deploy-macos.sh` signs the binary it installs with a code-signing certificate of the machine's keychain (a "Developer ID Application" one, else an "Apple Development" one; `AGENCY_CODESIGN_IDENTITY` names another, or `none` leaves the binary unsigned) under one identifier and with the hardened runtime, and checks the signature; the keychain then sees the same program across updates. Without such a certificate the binary stays unsigned and the script says that the keychain will ask again. The `agency` of a release tarball is signed with the team's certificate when the release was made with the team's signing secrets (check it with `codesign -dv agency`), and then the keychain knows it across updates, and asks once more when you move to it from a build you signed with your own certificate; otherwise it is not signed: run `scripts/sign-macos.sh agency` on it, or deploy it with `scripts/deploy-macos.sh --binary`, to sign it with yours. After the first `root-sign` and again after the next update, check that the keychain asks you; if it does not, tell the node's maintainers. Refuse any Touch ID prompt for the root key that you did not start yourself at the terminal. Where Touch ID is asked: not by `root-recovery` or `root-rotate` while the org's root is still `account.key`, which the node signs with directly, and so not when the new root key is made; from then on, by every signature with the root key in the keychain, the first usually being your first `agency root-sign`. An org whose root key is already a file (made by `org-create` or `root-rotate` before the switch) cannot move into the keychain yet, since the keychain setting replaces the file store; rotate such an org before you switch. An org still rooted in `account.key`, which every org made before root keys were kept apart is, moves into the keychain with `root-rotate` after the switch. The iPhone app must be a build that shows held changes and says when a device approval waits for this Mac before you switch.

Where the root key is a file (Linux, or a Mac that keeps files), you can keep it under a passphrase: `agency org-create --org acme --label Acme --passphrase`, and the same flag on `agency root-rotate` and `agency root-recover`, which make a root key. The node asks for the passphrase twice at the terminal, with no echo, and writes the key file sealed (scrypt, then XChaCha20-Poly1305), so that the file holds neither the passphrase nor the key. Each signing then asks for the passphrase at the terminal, once for a whole run of `agency root-sign`. A node that serves never asks: a change someone else asked for waits for `agency root-sign`, as it does for a key in the keychain. Nothing keeps, prints or logs the passphrase, and nothing can recover it: if it is lost the key is lost, so give the org a recovery key (`agency root-recovery`). To move an org's existing key under a passphrase, run `agency root-rotate --org acme --passphrase`. Without `--passphrase` a key is made with none, and nothing asks. A rotation keeps the choice unless you change it on purpose: when the current key is under a passphrase, `agency root-rotate` refuses until you say which way (`--passphrase` keeps the new key under one, `--no-passphrase` keeps it in the clear), so that a rotation never writes a key in the clear without a word. `agency root-recover` makes its new key where the old one is usually gone, and says that it is kept in the clear unless you give `--passphrase`. Where the keychain keeps the keys, `--passphrase` is refused. A passphrase keeps out a process that cannot type it; it does not keep out one that can read your terminal, and it is as strong as the passphrase is. Back the sealed file up as it is.

### Run it with launchd

`scripts/launchd-plist.sh` writes the agent's file.
The agent gets the `PATH` of the shell you run the script from, so the team runtime finds the same tools as your terminal does. Run it from a terminal where `scrum` and the harness's tools work.

The `PATH` is a copy, taken when you run the script, of that shell's. Every command the team runtime runs must be in a directory on it: for the scrum harness, `node` and `gh` as well as `scrum` (check with `command -v scrum node gh` in that terminal). A tool installed or moved afterwards, or a `PATH` that your terminal sets in a file the script's shell did not read, is missing from the agent, and the runtime then fails with `spawnSync gh ENOENT` (`ENOENT` is "not found"); the node logs `a command the team runtime runs was not found` when it does. Run the script again from a terminal where they all work.

```sh
scripts/launchd-plist.sh --agency ~/.local/bin/agency --dir ~/.agency \
  --out ~/Library/LaunchAgents/local.agency.node.plist
plutil -lint ~/Library/LaunchAgents/local.agency.node.plist
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.agency.node.plist
```

The agent starts `agency serve` at login and starts it again if it stops.
The node's log is `~/.agency/logs/node.jsonl` (see [The log](#the-log)); `~/.agency/logs/serve.log` keeps what the agent catches: the start lines and a crash.

| To | Run |
|---|---|
| See whether it runs | `launchctl print gui/$(id -u)/local.agency.node \| grep state` |
| Restart it | `launchctl kickstart -k gui/$(id -u)/local.agency.node` |
| Stop it until you load it again | `launchctl bootout gui/$(id -u)/local.agency.node` |

If your `PATH` changes (for example, the harness moves), run the script again, then `bootout` and `bootstrap`.

### Run it as a daemon (macOS)

The agent above runs while you are signed in. To have the node start with the Mac, with nobody signed in, and run apart from your own account, run it as a launchd daemon under an account of its own.
On a Mac with FileVault, macOS starts no daemon after a restart until somebody unlocks the disk at the screen.

Make the account, with no login shell and no password. macOS wants a name that begins with `_` and an id in a range it keeps for such accounts: 450 to 499 on macOS 26. The last line of `sysadminctl -help` names the range on your Mac.
The id here is 475. It is free if `dscl . -search /Users UniqueID 475` and `dscl . -search /Groups PrimaryGroupID 475` both print nothing. If one of them prints a name, look for another id of the range in the same way, and use it in the first two commands.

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

`sysadminctl` makes such an account with the login shell `/usr/bin/false`, the home `/var/empty` and an empty password. The third command gives it its own home, and the five after it take the password away, so that no password can sign in to it.

Put the binary in a folder that root owns, so that the account can run it and nobody but root can change it. Then create the node as that account: run the commands of [Create the node, the org, and the team](#create-the-node-the-org-and-the-team) with `sudo -u _agency -H /usr/local/agency/bin/agency` in place of `agency` and with `--dir /var/agency/node`.

```sh
sudo mkdir -p /usr/local/agency/bin
sudo install -o root -g wheel -m 755 ~/.local/bin/agency /usr/local/agency/bin/agency
(cd / && sudo -u _agency -H /usr/local/agency/bin/agency --dir /var/agency/node init --account <your id> --label "<your name>" \
  --url http://127.0.0.1:4400 --no-local-clients)
```

`--no-local-clients` is what keeps the other accounts of the Mac, your own included, out of the node ([A machine that other accounts log in to](#a-machine-that-other-accounts-log-in-to)). Without it, every account of the Mac reaches `127.0.0.1` and speaks to the node as its owner: it reads everything you can read there, and writes as you, except for what one of your devices must sign. Once the node has a sign-in setting, such a request no longer writes as you, but it still reads as you, and it can act as an agent of your teams.
With the option, `http://127.0.0.1:4400/` answers 403 to you too. You open the app at the node's public address, through [Cloudflare Access](#reaching-a-node-from-outside-with-cloudflare-access) or [an OpenID Connect provider](#reaching-a-node-from-outside-with-an-openid-connect-provider), so set up one of them before you add your browser. The agents of its teams need [a key of their own](#an-agent-with-a-key-of-its-own) for `agency mcp`. Leave the option out only on a Mac where you trust every account, and every program that runs as one, as you trust yourself.

Then make the daemon's log, write its file with the `PATH` it is to have, and load it:

```sh
sudo install -o _agency -g _agency -m 600 /dev/null /var/log/local.agency.node.log
sudo scripts/launchd-plist.sh --system _agency --agency /usr/local/agency/bin/agency --dir /var/agency/node \
  --path /usr/local/agency/bin:/usr/bin:/bin:/usr/sbin:/sbin --out /Library/LaunchDaemons/local.agency.node.plist
sudo launchctl bootstrap system /Library/LaunchDaemons/local.agency.node.plist
```

The daemon's file belongs to root and nobody else may write it: launchd refuses another. `/var/log/<label>.log` keeps the start lines and a crash. On macOS 26, launchd opens it as the account, which may make no file in `/var/log`: without the file that the first command makes, the daemon does not start. The node's log is `/var/agency/node/logs/node.jsonl`.

| To | Run |
|---|---|
| See whether it runs | `sudo launchctl print system/local.agency.node \| grep state` |
| Restart it | `sudo launchctl kickstart -k system/local.agency.node` |
| Stop it until you load it again, or the Mac restarts | `sudo launchctl bootout system/local.agency.node` |
| Update it | `sudo install` the new binary as above, then restart it (`scripts/deploy-macos.sh` restarts an agent only) |

- **Keys.** The account has no login keychain that anybody unlocks, so its node keeps root keys in files, under `/var/agency/.config/agency`: the script refuses a `config.json` with `"rootKeys": "keychain"`. A passphrase keeps a root key's file sealed ([Create the node, the org, and the team](#create-the-node-the-org-and-the-team)). An org in units whose root is this node also needs a sequencer key, which macOS keeps in a login keychain unless `AGENCY_SEQUENCER_KEYS_IN_FILES=1` is set. Its cost: every program that runs as the account can then read that key and sign with it. To accept that, give the setting to `sequencer-key-set` (`sudo -u _agency -H env AGENCY_SEQUENCER_KEYS_IN_FILES=1 /usr/local/agency/bin/agency ...`) and to the daemon, and load it again:

  ```sh
  sudo plutil -insert EnvironmentVariables.AGENCY_SEQUENCER_KEYS_IN_FILES -string 1 /Library/LaunchDaemons/local.agency.node.plist
  ```

- **The `PATH`.** Whoever may write a folder on it decides what runs as the account, with its keys. Your own account usually may write Homebrew's folders, so with one of them on the `PATH`, whatever runs as you can run as the node too, and the account of its own separates nothing. Give `--path` only folders that root owns, and put the tools the team runtime runs there (for the scrum harness, `scrum`, `node` and `gh`): copies with `sudo`, as for the binary above, not links into a folder of yours. The script warns of each folder, and of the binary, that somebody other than root may write, and writes the file all the same.
- **Logins.** The tools log in as the account: run their login with `sudo -u _agency -H` (for example `sudo -u _agency -H gh auth login`), and check that they still are after the Mac restarted. Your own account's logins are not the daemon's.
- **Plugins.** The daemon does not hold a plugin's processes as the system unit on Linux does: a process that a plugin moves out of the node's process group outlives the node.
- **A node you have.** This makes a new node. Keys in a keychain cannot be copied out of it, so moving the node of your own account takes more than moving its folder, and is not described here.

To remove the daemon, unload it, and remove its file and its log. The data directory and the keys under `/var/agency` stay until you remove them: without them nobody can sign for an org whose root key was there.

```sh
sudo launchctl bootout system/local.agency.node
sudo rm /Library/LaunchDaemons/local.agency.node.plist /var/log/local.agency.node.log
```

To remove everything else too, the data directory, its keys, the binary and the account, run these after the two commands above. The first ends what still runs as the account, such as a process that a plugin left behind, and the last removes the account with its group:

```sh
sudo pkill -KILL -u _agency
sudo rm -r /var/agency /usr/local/agency
sudo sysadminctl -deleteUser _agency -keepHome
```

### Run it with systemd (Linux)

`scripts/systemd-unit.sh` writes the unit's file (the Debian package installs it at `/usr/share/doc/agency/systemd-unit.sh`, and the release tarball holds it as `systemd-unit.sh`).
The unit gets the `PATH` of the shell you run the script from, so the team runtime finds the same tools as your terminal does: a systemd user service otherwise gets only a short default `PATH`.
Run it from a terminal where `scrum` and the harness's tools work. As for the launchd agent above, every command the team runtime runs (for the scrum harness, `node` and `gh`) must be in a directory on that `PATH`.

```sh
# Use /usr/share/doc/agency/systemd-unit.sh and /usr/bin/agency after a Debian package install.
scripts/systemd-unit.sh --agency ~/.local/bin/agency --dir ~/.agency \
  --out ~/.config/systemd/user/agency-node.service
systemctl --user daemon-reload
systemctl --user enable --now agency-node
```

The unit starts `agency serve` when you log in (at boot, with lingering, below) and starts it again 10 seconds after it stops.
It holds the node and everything the node starts, team runtimes and plugins included, to 4,096 tasks (`TasksMax=4096`), so that a plugin that starts processes without end uses up the node's tasks and not the machine's.
When the node ends, however it ends (stopped, crashed or killed), systemd ends every process still in the unit: team runtimes, plugins and what they started (`KillMode=control-group`), with TERM and, 10 seconds later, KILL (`TimeoutStopSec=10`). The node ends what its plugins started itself too, and systemd ends what is left in the unit after that. So on Linux, run the node as this unit, or as the system unit below.
This holds a plugin that stays where the node put it. A plugin that works against the node can get a process out of a user unit, since your account owns the control groups of its user manager; to hold that one too, run the node as a system unit ([Run it as a system unit](#run-it-as-a-system-unit-linux)).
The node's log is `~/.agency/logs/node.jsonl` (see [The log](#the-log)); `~/.agency/logs/serve.log` keeps what the unit catches: the start lines and a crash. `journalctl --user -u agency-node` shows when systemd started and stopped it.

| To | Run |
|---|---|
| See whether it runs | `systemctl --user status agency-node` |
| Restart it | `systemctl --user restart agency-node` |
| Stop it until you start it again | `systemctl --user disable --now agency-node` |

If your `PATH` changes (for example, the harness moves), run the script again, then `systemctl --user daemon-reload` and `systemctl --user restart agency-node`.

systemd runs your services only while you have a session. To have the node start when the machine boots, and keep running after you log out, turn on lingering once:

```sh
loginctl enable-linger "$USER"
loginctl show-user "$USER" --property=Linger
```

The second command must print `Linger=yes`. Without it, logging out of your last session stops the node.
Run `systemctl --user` in a login session (a terminal or an SSH login). From `su` or `sudo -u`, it cannot reach your services and says `Failed to connect to bus`.

### Run it as a system unit (Linux)

A plugin runs with the node's account. In a user unit, that account owns the control groups of its user manager, so a plugin that works against the node can move a process into a group of its own, or have the user manager start one (`systemd-run --user`), and that process outlives the node.
To have every process a plugin starts end with the node, whatever the plugin does (`docs/protocol.md`, "How a command is run"), run the node as a system unit under an account of its own. That unit runs the node as the account with `NoNewPrivileges=yes`, so no program a plugin runs (`sudo`, `crontab`, `at`) gains privileges for it, keeps it off the system bus, so that a plugin cannot ask a service to start a process for it (logind would let the account turn on lingering for itself, which starts its user manager), and keeps every process of the node in the unit's control group, which only root can move a process out of. When the node ends, however it ends, systemd sends TERM to every process left in the unit and KILL 10 seconds later.

Make the account, with no password and no login shell, and create the node as that account: run the commands of [Create the node, the org, and the team](#create-the-node-the-org-and-the-team) with `sudo -u agency -H` in front of `agency` and with `--dir /var/lib/agency`. The account must be able to run the binary: use `/usr/bin/agency` of the Debian package, or copy yours to `/usr/local/bin`.

```sh
sudo useradd --system --create-home --home-dir /var/lib/agency --shell /usr/sbin/nologin agency
sudo -u agency -H agency --dir /var/lib/agency init --account <your id> --label "<your name>" --url http://127.0.0.1:4400
```

Then write the unit, with the `PATH` of your shell (`sudo` would give the script its own), and start it:

```sh
sudo env "PATH=$PATH" scripts/systemd-unit.sh --system agency --agency /usr/bin/agency --dir /var/lib/agency \
  --out /etc/systemd/system/agency-node.service
sudo systemctl daemon-reload
sudo systemctl enable --now agency-node
```

The unit starts the node when the machine boots, with no session and no lingering, and starts it again 10 seconds after it stops. `sudo systemctl status agency-node` and `sudo systemctl restart agency-node` manage it, and `sudo journalctl -u agency-node` shows when systemd started and stopped it, and what the node printed at its start and a crash; the node's log is `/var/lib/agency/logs/node.jsonl`. The unit has systemd open no file in a directory the account can write: systemd opens such a file as root, and the account could put a link there to a file it may not write.
The tools the team runtime runs log in as the account: run their login with `sudo -u agency -H` (for example `sudo -u agency -H gh auth login`).

This holds as long as the account is the node's alone:

- Nothing else runs as it and nobody logs in as it, SSH included: the account can write its own `authorized_keys`, so put `DenyUsers agency` in `sshd_config`. Do not turn on lingering for it. A session or lingering starts a user manager for the account, and a plugin can ask that manager to start a process outside the unit.
- It is in no group that has processes started for it elsewhere or lets it act as root, such as `docker`, `sudo` or `wheel`.

The system unit holds the plugin's processes; it does not narrow what the account may read, write or reach on the network.

### A machine that other accounts log in to

The node admits a direct local request (from `127.0.0.1` or `localhost`) as its owner, which fits a machine only you log in to. On a machine that other people also log in to, every local account reaches `127.0.0.1` the same way, so turn local clients off there. Put this at the top level of `~/.agency/config.json` and restart the node, or pass `--no-local-clients` to `agency init` when you create it:

```json
"localClients": false
```

The Client API and the web client then refuse every local request with 403, `/metrics` included, and federation keeps working on the same port. A node that only hosts teams needs no local client: you reach it from your home node through federation, the `agency` commands on it (`status`, `funding`, `metrics`) read the data directory directly, and the team runtime talks to the node over stdin and stdout, not the Client API. `agency status` prints `Local clients: refused` while the setting is on.

### Add your browser as the first device

Decisions are signed by your devices, never by the node.
Your first device is added on the node's terminal, with the node's account key.

1. Open `http://127.0.0.1:4400/` in your browser. Always use this address: to the browser, `http://localhost:4400/` is a different site, and it keeps a different key there.
2. Open **Settings**, then **Browsers and apps that sign**, and choose **Add this device**. The page shows a pairing code, such as `8945-bea8-e6d8`.
3. In a terminal, run `agency device-add`. It asks `Add "<name>" with pairing code 8945-bea8-e6d8?`. Answer `y` only if every character matches the code in the browser.
4. The page says that the device is added.

To decide from the terminal as well (`agency decide`), add the CLI device with `agency device-add --cli`.
If the browser is already added, the CLI device asks to be added instead: confirm it under **Settings**, then **Browsers and apps that sign** in the browser, after comparing the code.

### Check that it works

```sh
agency status
curl -s http://127.0.0.1:4400/api/me
curl -s -w ' %{http_code}\n' http://127.0.0.1:4400/api/orgs/acme/teams/app/view | tail -c 200
agency logs --since 10m
```

- `/api/me` lists the account, and the org with the team `app` and `"location":"local"`.
- The team's view ends in `200`. With `503`, the answer's `error` says why the node could not run the team runtime (see [Troubleshooting](#troubleshooting)).
- In the browser, **Decisions** shows what the team waits on you for. Answer one, then check that **Handled** marks it **Applied** and that the team received it.

To check the team runtime by itself, run it the way the node does:

```sh
echo '{"runtime":"agency-runtime/1","org":"acme","team":"app","op":"describe"}' \
  | SCRUM_STATE_DIR=~/teams/app scrum runtime
```

It must print one JSON line whose `result.runtimes` contains `agency-runtime/1`.

## Reaching a node from outside with Cloudflare Access

To use the node from a phone or another machine, or to let other nodes reach it, put it behind a Cloudflare Tunnel and Cloudflare Access.
The node keeps listening on `127.0.0.1`; the tunnel connects to it from the same machine.
Clients sign in to Access, and the node checks Access's token on every request. Other nodes do not sign in: they sign each request with their keys, so their routes bypass Access.

### Change the node's address

Other nodes reach a node at its `url`, and each org records where its teams run.
When the node gets its public host name, set `"url": "https://agency.example.com"` in `~/.agency/config.json`, restart the node, and move each of its teams (on the node that holds the org's root key, which is this node for the orgs it created):

```sh
agency team-move --org acme --team app --node https://agency.example.com
```

Until then, a team the org places at the old address is not served here: the org's definition decides which teams a node serves, by its address. `agency status` and the node's log say which teams other nodes look for elsewhere.
A node that only you use from your own devices, and that no other node reaches, can keep its loopback `url`.

### Cloudflare Tunnel

1. Install `cloudflared` (`brew install cloudflared` on macOS; on Linux, Cloudflare's package for your distribution).
2. In Cloudflare Zero Trust, create a tunnel, and give it a public host name, `agency.example.com`, whose service is `http://127.0.0.1:4400`.
3. Run `cloudflared` on the machine as Cloudflare's instructions for the tunnel say, as a service that starts at boot.

Requests through the tunnel carry Cloudflare's headers, so the node treats them as coming from outside and asks for an Access sign-in, even though they reach it from `127.0.0.1`.

### The Access application

In Cloudflare Zero Trust, add a self-hosted Access application for `agency.example.com`, with a policy that allows only you (for example, your email address).
Note two values from it for the node's setting:

- The application's audience (AUD) tag, 64 hex characters.
- Your team domain, `<team name>.cloudflareaccess.com`.

### Paths that bypass Access

These paths must reach the node without an Access sign-in. Add an Access application (or policy) for each exact path with the action Bypass:

- `agency.example.com/fed/*`: the federation routes. Other nodes cannot sign in to Access; the node checks their signatures instead (see "Federation routes" in [protocol.md](protocol.md)).
- `agency.example.com/.well-known/apple-app-site-association`: Apple's servers fetch it without signing in, for the iPhone app's sign-in. Needed only with `appId` below.
- `agency.example.com/.well-known/assetlinks.json`: Google's verifier fetches it without signing in, for the Android app's sign-in. Needed only with `androidApp` below.
- `agency.example.com/app/redeem`: the apps exchange the code the sign-in gave them for the Access token, and at that moment they have no Access sign-in (the token is what they ask for). The node admits only a code that the sign-in made, with the verifier only the app has; it is single use, lasts a minute, and each client address gets a few tries a minute. Needed only with `appId`, `androidApp` or `allowLoopbackSignIn` below.
- `agency.example.com/claim`: the page a claim link opens. It holds nothing of the node and no token, and is the same for everyone: it keeps the link's code in the browser tab and sends the person on to `/claim/continue`, which stays behind Access. Make it public as a public path of the node's own Access application ("Make specific paths public"), with the pattern `/claim`: such a pattern matches that exact path only, since it has no implicit wildcard. Do not add a Bypass application for `/claim`: an application's rules cover the paths under its path, so `/claim/continue` would then reach the node without a sign-in, the node refuses it, and the claim cannot go on. Never use `/claim/*` or `/claim*` either. Without this, the person signs in before the page loads, and a sign-in that drops the part of the address after `#` loses the code: make a new link then.

Bypass each exact path only, never a wider pattern such as `/.well-known/*`, and nothing else. The node refuses every other request from outside that has no valid Access token, other paths under `/.well-known/` included.

### The access setting

Add `access` to `~/.agency/config.json` and restart the node:

```json
"access": {
  "publicHost": "agency.example.com",
  "teamDomain": "acme.cloudflareaccess.com",
  "audience": "<64 hex characters>",
  "ownerEmail": "alice@example.com"
}
```

- `ownerEmail` is the email you sign in to Access with. Only it, and the emails of the members this node hosts as guests, are let in; any other sign-in gets 403, even if your Access policy lets it through. Only `ownerEmail` may write as the owner (decide, add devices).
- A member this node hosts reads and answers only the requests of teams that run on this node; a team on another node does not show them its requests.
- Once `access` is set, `http://127.0.0.1:4400/` on the node's Mac is for reading only: decide and add devices at `https://agency.example.com/`, signed in to Access, even on that Mac. This keeps other programs on the Mac from writing as you.
- For the iPhone app's sign-in outside its web view, add `"appId": "ABCDE12345.com.example.agency"` (`<team id>.<bundle id>`) and the second bypass above. `appId` alone is enough only for a host that is in the app build's associated domains: the app then signs in through a universal link of the node's own host, which only the app the association file names receives. If you build the app yourself, put your host in `AGENCY_ASSOCIATED_HOST` and leave `allowSchemeSignIn` off: that is the safe way. With an app build whose associated domains you do not control, your host is not in them: either set `"allowSchemeSignIn": true` in `access`, beside `appId` (off by default, and it does nothing without `appId`), or do not sign in to the node from the app (the page at the node's address still works in the browser, and so do notices). The scheme is delivered to the app that started the sign-in, whatever app that is. Turn it on only if every app on every device you sign in from is one you trust. See [apple.md](apple.md).
- For the Android app's sign-in, add `"androidApp": { "package": "com.example.agency", "certFingerprints": ["AB:CD:…"] }` to `access`, with the bypasses of `assetlinks.json` and `/app/redeem` above. `package` is the app's application id. `certFingerprints` lists the SHA-256 fingerprints of the certificates the app is signed with, as Play Console shows them under App integrity: the app signing key, and the upload key too if you install a build from outside Play. There are 1 to 8, each 32 pairs of upper-case hex digits joined by `:`. The node serves them in `/.well-known/assetlinks.json`, so that Android opens the sign-in's link on your host only in that app. Without the setting, the link opens in the browser instead and the app does not sign in. A release before this one refuses a `config.json` whose `access` has `androidApp`: take it out before you go back to such a release.
- For the desktop app's sign-in (Windows and Linux), add `"allowLoopbackSignIn": true` to `access`. It is off by default. The desktop app opens the sign-in in your browser, and after Access signs you in, the node shows a page naming the port the desktop app waits on. Continue only if the desktop app shows the same port; the node hands the session to that port on `127.0.0.1` only after you do. No bypass is needed for it beyond `/app/redeem`. A release before this one refuses a `config.json` whose `access` has `allowLoopbackSignIn`: take it out before you go back to such a release.
- To notify your iPhone of new requests, devices waiting to be added, and refused decisions, add a `push` setting with the app's APNs key; see the README. Add `"hideTitles": true` to it to send no title or label to Apple.
- To notify your browsers too (Chrome, Edge, Firefox, and Safari on a Mac or in the installed app, on Android, Windows, Linux, and macOS; not a browser on an iPhone, which has its own app), add `"webPush": {}` to `config.json` and restart. The node makes its own key in the data directory (`web-push-vapid.key`; keep it private like the account key) and each browser you turn notifications on in (**Settings**, then **Notifications**) is then told even when Agency is closed there. The notices go through the browser's push service (Google, Mozilla, Apple, or Microsoft), encrypted to the browser. `"subject"` tells that push service's operator how to contact the node's operator. By default it is `https://<publicHost>` when `access` has a public host name, or the node origin without `access`; Google, Mozilla, Apple, and Microsoft can read it, so it names this node to them. To name it less specifically, set `"subject"` to a contact such as `"mailto:push@example.com"` or `"https://example.com/contact"`. The setting refuses an empty value, whitespace, or a value that does not begin with `mailto:` or `https://`. Without `access`, Apple's push service refuses the node's own `http` origin, so set a `mailto:` contact. `"extraHosts"` (more push services to allow) is optional. To send no title or label to any of them, Apple included, put `"hideTitles": true` at the top of `config.json`; it hides them for the iPhone too.

A malformed setting is reported at start (see [Troubleshooting](#troubleshooting)); the node then refuses every request through Cloudflare.
"Who is let in" in [protocol.md](protocol.md) says exactly what the node checks.

## Reaching a node from outside with an OpenID Connect provider

Use this when your organization signs people in with its own OpenID Connect provider and not with Cloudflare Access. A node signs people in from outside in one way, `access` or `oidc`, never both: it does not start with both set, nor with either malformed, and says which field is wrong.

### What you need

- An application registered with the provider for this node. Its client id is the audience of its tokens, and its tokens are RS256-signed JWTs. The owner is named by the token's `sub`. A guest is named by an email in a claim (`email` unless you say another) that the provider marks verified (`email_verified` true). The provider's issuer is exactly the `iss` of those tokens.
- A gateway your organization approves (a reverse proxy or an access proxy) at the node's public host name, which signs people in with the provider and sends the signed token to the node in a header on every request. The node checks each token itself and trusts nothing about how the request came, so the gateway does not tell the node who is asking; it only carries the token.
- A node `url` and a public host name as in "Change the node's address", whatever they are called in your network.

### The oidc setting

Add `oidc` to `~/.agency/config.json` (and no `access`), and restart the node:

```json
"oidc": {
  "publicHost": "agency.example.com",
  "issuer": "https://login.example.com/realms/acme",
  "audience": "agency-node",
  "ownerSubject": "00000000-0000-0000-0000-00000000a11c"
}
```

- `issuer` and `keysUrl` are `https://<host>[:<port>][/<path>]`, with no user information, query or fragment. The node finds the provider's keys at `keysUrl`; when you leave it out, it asks `<issuer>/.well-known/openid-configuration` for `jwks_uri`. It follows no redirect, waits at most 10 seconds, and asks again for an unknown key id at most once a minute, so a provider that rotates its keys is followed.
- `tokenHeader` (default `authorization`, read as `Bearer <token>`) is the header the gateway puts the token in. `emailClaim` (default `email`) is the claim that holds the email.
- `signOutUrl` (optional) is where the web client sends a person who signs out. Name the gateway's sign-out there: it ends the session the gateway holds, and it can go on to the provider's own sign-out. It is an `https://<host>[:<port>][/<path>]` address or a path of the public host name that starts with one `/`, either with a query; anything else stops the node (`oidc.signOutUrl …`). For example, for a gateway that signs people out at `/oauth2/sign_out` and then sends them to the provider's `end_session_endpoint`:

  ```json
  "signOutUrl": "/oauth2/sign_out?rd=https%3A%2F%2Flogin.example.com%2Frealms%2Facme%2Flogout"
  ```

  Left out, the node says it has no sign-out, and the web client draws none. The provider's `end_session_endpoint` alone is not a sign-out here: it ends the provider's session and leaves the gateway's, so the person would still be signed in to the node.
- `ownerSubject` is the owner's `sub` in the provider's tokens. The node takes a token as the owner's only when its `iss` is `issuer` and its `sub` is `ownerSubject`; both are compared exactly, a trailing slash included. An email does not name the owner here, since a provider may let people type their own. Find the `sub` by signing in once through this node's own application registration (through the gateway) and reading it from that token, or from the provider's userinfo endpoint. With the token in `$TOKEN`:

  ```sh
  printf '%s' "$TOKEN" | cut -d. -f2 | tr '_-' '/+' | awk '{ while (length($0) % 4) $0 = $0 "="; print }' | base64 -d | jq '{iss, sub, email, email_verified}'
  ```

  A `sub` taken from another application's token will not match: some providers give each application registration its own `sub` for the same person.
- Guests (the members this node hosts) are named by an email, and only by one the token marks verified: `email_verified` is `true`, or the text `true`. A token with an email that is not marked so names no guest, and the log says that. A provider that sends no `email_verified` (some send none unless you turn it on) can sign the owner in by `sub`, but cannot admit a guest by email: turn the claim on at the provider, or the node's guests will not work with it. Any other token gets 403, and so does a request with none. Only the owner may write as the owner (decide, add devices).
- As with Access, once `oidc` is set, `http://127.0.0.1:4400/` on the node's machine is for reading only: write through the public host name, signed in.
- A gateway on the node's machine must pass the public host name on in `Host`. One that rewrites `Host` to `127.0.0.1:4400` or `localhost:4400` hands another machine's request to the node as a local one. The node refuses a request as local when it carries `Forwarded`, `X-Forwarded-*`, `Via` or `X-Real-IP`, but it cannot tell a gateway that sends none of them.
- The iPhone app's own sign-in (`appId`) is Cloudflare Access's and is not available with `oidc`; use the web client in the browser.

### What the path must keep

Whatever stands between the browser and the node is your deployment's choice, but it must keep these:

- TLS from the browser to the gateway, and from the gateway to the node unless they are on one machine: the node itself serves plain `http`.
- The token header, unchanged: not rewritten, not stripped, and not replaced by a token the gateway made.
- The host name the browser used (`Host`), and the path as sent: the node refuses a path with an encoded separator or a dot segment.
- `/fed/*` reaching the node with no sign-in: other nodes authenticate with signatures, not with your provider.

### Check that it works

With a token from the provider for the owner, `curl -s -o /dev/null -w '%{http_code}\n' -H "Authorization: Bearer $TOKEN" https://agency.example.com/api/me` prints `200`; without the header, or with a token the node cannot verify (expired, for another audience), it prints `401`; with another person's token, `403`. The start-up messages for a wrong setting are in "Log lines".

## Adding a phone or a browser

### Send a claim link for a seat

On the root's node, make a claim link for one unclaimed seat and one email:

```sh
agency seat-invite --org acme --seat finance --email carol@example.com
```

It prints the email to add to the Access policy by hand, then a seven-day link. The node never calls Cloudflare and keeps the email only on this node. With Access the link uses the public host; without it, use the local link on this machine only. A newer link for the same seat replaces the old one, and a link ends with its seat: when the seat is removed, hosted, merged into a member, or taken by someone who joins with a seat invite, every link made for it ends.

When the person has opened the link, signed in with that email and let their browser make its key, the claim waits for you on the root's node. Compare the pairing code on their screen with the one the node holds, and confirm or refuse it at the terminal:

```sh
agency claims
agency claim-confirm --org acme --seat finance --pairing 3f2a-9c01-77be
agency claim-reject --org acme --seat finance
```

`agency claims` lists what waits, with the browser's name and its pairing code (never the email); `agency status` counts them. Confirming needs the code the person reads out, so a claim that was replaced or never compared cannot be confirmed: the seat becomes a member this node hosts, with that browser as its device, and the person is let in as that member. Refusing drops the claim; the link stays spent, so make a new one if they should try again.

Each browser and phone that decides for you has its own key, which it makes and keeps; the key never leaves it.

1. On the new device, open the web client: `http://127.0.0.1:4400/` on the node's machine, or `https://agency.example.com/` after signing in to Access. The iPhone app opens the same page ([apple.md](apple.md)).
2. Open **Settings**, then **Browsers and apps that sign**, and choose **Add this device**. The page shows its pairing code.
3. Confirm the code in one of these places:
   - on a device you have already added: open **Settings**, then **Browsers and apps that sign**, find the request, and confirm it if the codes match;
   - in an org where you have no device yet, on the iPhone app, when it is added with its key in hardware to another org whose root key is on this node: open **Settings**, then **Browsers and apps that sign**, and approve the request there. This node adds the device with its account key, and the page names that app;
   - on the node's terminal: `agency device-add`. Without any device yet, it signs with the node's account key; afterwards, with the CLI device once that is added.

A request waits for an hour, and the node keeps at most 10.
A browser makes a key only on `https` or on the node's own machine (`127.0.0.1`); elsewhere the page says it cannot.

### Withdraw an invite

An invite that was sent to the wrong person, or is no longer wanted, is withdrawn on the root's node before anyone uses it. List the invites that can still be used (never their codes; each has an id), then withdraw one by its id or by its code:

```sh
agency invites --org acme
agency invite-revoke --org acme 3f9a0c2e51b7
```

A join with a withdrawn invite is refused as for a code that does not exist. When the root key asks for your presence, a join that used the invite may already wait for your signature: withdrawing the invite still works, names that join, and signs nothing; the join is not signed: the next `agency root-sign` drops it instead of signing it and says why, or you drop it now with `agency root-sign --refuse <handle>`, and the withdrawn invite does not come back. An invite that was used, has ended, or was withdrawn already is not listed and is not withdrawn again. If the first characters you give name more than one invite, the command says so and withdraws none: give more of the id.

### End a person's access

A person who left, or whose device was lost, is ended on the root's node. List the members this node hosts, with how many devices each has (no email), then end one:

```sh
agency guests --org acme
agency guest-remove --org acme --member carol
```

One signed version takes the member out of the org and revokes the keys of their devices, so nothing they signed is taken on any node of the org. The node drops their sign-in, their push registrations and its list of the requests they were told of. The decision log keeps what they decided.

The command is refused while something still names the member: a team on this node that addresses them, a seat they answer for, a department they head. To end a person's access without losing the requests addressed to them, add `--to-seat`: a seat of the member's id takes their place in the same version (with their label, department and what to ask about), and so does one seat for each seat they had taken, as it was in the node's last kept version that still had it (the command says when none does and the seat takes the member's label instead), and a claim link made before for one of those seats stops working.

```sh
agency guest-remove --org acme --member carol --to-seat --answered-by bob
```

`--answered-by` names the members who answer for the seat, in order of preference (repeat it for more); without it, the team's owner answers. Their Access email stays in your Access policy until you remove it there: the node does not change Access.

### Forget an org that is no longer used

An org whose teams were all removed and whose people moved to another org stays on its root's node, and every app keeps listing it, until you forget it there:

```sh
agency org-forget --org old
```

The command refuses while the org is still used, and names each thing that keeps it: a team, on whichever node it runs; a member other than you, the root's person; a team still in this node's `config.json`; a change held for your signature. Remove those first (`agency team-remove`, `agency member-remove`, `agency root-sign`). Otherwise it says what it will do, asks at the terminal, and asks the root key's own check (Touch ID for a key in the keychain, the passphrase for a sealed file; a key in a plain file asks nothing more).

Forgetting keeps an archive and nothing else:

- The org's definition, every version of its history and its unit marks move to `archive/<date>-<org>/orgs/` in the data directory.
- Its root key moves to `root-keys-archive/<date>-<org>/` next to `root-keys/` (or, in the keychain, to the account `archive/<date>-<org>/<fingerprint>`), and its sequencer key likewise. A key that cannot be moved stays where it was, and the command names it.
- This node no longer trusts the org's root key, and the id can be used for a new org.

What cannot be undone: no command puts an archive back, so nothing more is ever signed for the forgotten org, and an app that still lists it drops it at its next read. Delete the archive and the archived keys when you no longer want them; until then they hold the members' names and the root key, as the org's files did.

## Installing the web client as an app

The web client can be installed as an app, so that Android, Windows, and Linux have one without a native build: it opens in a window of its own, with its own icon, and keeps the sign-in of the browser it was installed from. The browser itself offers it: Chrome and Edge in the address bar or in their menu (on Android, Windows, Linux, and Mac); in Safari on a Mac, choose File, then Add to Dock. The iPhone has its own app ([apple.md](apple.md)).

In **Settings**, under **Notifications**, turn on **Get notifications in this browser**. While Agency is open and hidden, the page shows what is new as a notification of the operating system. The switch under it, **Get them while Agency is closed too**, is turned on with it, and can be turned off by itself: the node then tells the browser through its push service. That needs `webPush` at the node (see below) and Web Push in the browser (not a browser on an iPhone, which has the app). Where one of them is missing, there is no second switch, and the first says **They come only while Agency is open.** The browser asks for the permission once, when the first switch is pressed. Each browser is subscribed separately, and each home node has its own subscription. If the node's key is ever made again, the page offers to resume them. **Devices that get notifications**, below the switches, lists every browser and app the node tells.

The installed app keeps the built files of the web client (`/assets/` and `/icons/`) so that it opens fast, and nothing else: no page, since a page carries the node's write token, and no answer of the API, which holds your org's data. When the node cannot be reached it shows a page that says so. When the sign-in expires it deletes what it kept.

Behind Cloudflare Access the node asks for the sign-in on every request, the manifest and the icons included, so the page fetches the manifest with the browser's credentials. No path needs to bypass Access for this. To check an install once the node is deployed:

1. Open `https://agency.example.com/` in Chrome (on Android and on a desktop), and sign in. The address bar or the browser's menu offers to install Agency.
2. Install it. The app opens in its own window on the desk, with the seal icon (not a blank one), already signed in.
3. Close the app, and sign out of Access (or wait for the session to end). Open the app again: it shows the Access sign-in, not an old page.
4. Turn the network off and open the app: it says the node cannot be reached.

If the icon is blank in step 2, the browser did not send the sign-in with the icon request; tell the team, and the icons will be inlined in the manifest.

### Notifications with the app closed: check, and turn off

Once the node has `webPush` in `config.json` (it makes its own key in the data directory the first time it starts with it: `web-push-vapid.key`, readable by its account only), each browser of yours can be told. To check it, once for each browser you want notified (Chrome, Edge, or Firefox on a desktop or Android; not a browser on an iPhone, which has the app):

1. **On the node.** `https://<your node>/api/push/vapid` answers a key (404 means the node has no `webPush`). The start-up log has no line `agency: web push is off: …` (see "Log lines"). Without `access`, set `"subject"` to a `mailto:` address you own: Apple's push service refuses the node's own `http` address, and the log says so.
2. **In the browser.** Open **Settings**, then **Notifications**. Turn on **Get notifications in this browser** and allow them (the browser asks once). This browser then appears under **Devices that get notifications**.
3. **See one.** Close every page of the app (the browser itself must keep running; a browser that is quit is told when it starts again, if the push service still has it: it keeps a message for an hour). When a request starts waiting for you, a device asks to be added, or a decision of yours is refused, a notification arrives within about a minute (the node checks every 30 seconds): "Agency", and under it the team and the request's title, or only "A request is waiting for you" on a node that hides titles. Clicking it opens the request on the desk (a browser or app that asks to be added: **Browsers and apps that sign** in **Settings**). There is no test button: to see one at once, ask one of the team's agents a question that waits for you.
4. **If nothing arrives.** The page says what is wrong under the switch it concerns; the ⓘ beside it says more. **The last notification did not arrive.**: the browser's push service did not take it, with when and whose service it is. This is read when the page is opened, so open it again to see a newer answer. **Notifications have stopped coming.**: the node's key was made again; press **Resume notifications**. **The browser blocks notifications.**: allow them in the browser's site settings for this address, and turn the switch on. The node's log has `agency: a push notification was not sent: …` for a push service that did not take one, with its host and the status it answered, or that it could not be reached (it is tried again, to that browser alone, for a day).

To turn it off, turn off **Get notifications in this browser** in each browser (the browser is then removed from the node, and the notifications stop), or remove `webPush` from `config.json` and restart the node: nothing is sent, and the browsers' subscriptions are kept for when it is on again. To stop one browser or app without opening it, press **Stop notifications** beside it under **Devices that get notifications**; it registers itself again when Agency is next opened there with notifications on. The API does the same: `GET /api/push/subscriptions` lists them by `id`, and `DELETE /api/push/subscriptions/<id>` (with the page's write token) removes one. The iPhone's push tokens are listed the same way at `GET /api/push/tokens`, by `id` and the last 8 characters of the token, and `DELETE /api/push/tokens/<id>` removes one. A browser or an iPhone that registered with the id of its device (`device`) is dropped by the node when that device is removed, and the node's log says so, without the token or the endpoint; a registration that names no device stays until you remove it.

### Speaking a message in the browser

Where the browser offers speech recognition and the page is a secure context (the node's `https` address, or `http://127.0.0.1`), the box for a message to an agent has a **Speak** button. Press it to start and press **Stop** to stop: the words go into the box where the cursor is, in the language chosen under **Settings → Display and input** (the page's language until you pick one; the choice is kept in the browser). You read them, change them, and send them with **Send** like a typed message; nothing is sent by the recognition, and sending while it listens stops it first. It also stops when the page is hidden or left. A browser that has no speech recognition (Firefox, for one) shows no button, and neither does a page that is not a secure context.

The inbox has the same button, with the same words and the same choices, beside the words of a request: the reply or comment in the box to decide, and the comment on a page's place. What you say goes into that field for you to read, and leaves only when you press the button that sends it, or ⌘ + Enter; sending, or asking for the confirmation before it, stops the listening first.

The recognition is the browser's, not Agency's, and where the audio goes depends on the browser and the language. Where the browser can recognize on the device, the page asks it to. Otherwise the browser sends the audio to its maker's recognition service (Chrome and Edge do; Safari uses Apple's recognizer), and the page says to whom and asks before it listens, once for every language. Agency never receives the audio: the node does not see it, nothing keeps a recording, and only the text you send leaves the page, as a message. To turn voice off, open **Settings**, then **Display and input**, and turn **Voice input** off: what is listening stops, and your agreement is taken away, so turning it on asks again. The microphone of a field then opens those settings. The node sends `Permissions-Policy: microphone=(self)` with every page, so a page embedded in it can never ask for the microphone; the permission itself is the browser's, set per site, and a refusal is said in the box while typing goes on.

## AI subscriptions and their usage

The overview lists the node's funding sources with how much of each subscription's limits is used.
A source is one person's own subscription: the node reads it with that person's own login and never shares it with another account.
The node can read the usage of a Claude subscription itself, as many as the machine has logins for.

### Several Claude logins on one machine

Claude Code keeps one login for each configuration directory, the one it runs with as `CLAUDE_CONFIG_DIR`. To add a login, give it a directory of its own and log in once there:

```sh
CLAUDE_CONFIG_DIR=$HOME/.claude-accounts/personal-2 claude
```

Then run `/login` in it. Start Claude Code with the same `CLAUDE_CONFIG_DIR` whenever you want to use that login.

Where Claude Code keeps the login:

| Machine | Where |
|---|---|
| macOS | The Keychain item `Claude Code-credentials-<8 hex characters>`: the first 8 hex characters of the SHA-256 of the directory's text, as it is set in `CLAUDE_CONFIG_DIR`. Without `CLAUDE_CONFIG_DIR` (the login in `~/.claude`) the item is `Claude Code-credentials`. When the Keychain refuses the write, Claude Code uses the file below. |
| Linux | `<directory>/.credentials.json`, mode `0600` (`~/.claude/.credentials.json` without `CLAUDE_CONFIG_DIR`). |

The directory's text is what counts: `/home/alice/.claude-work/` with a trailing slash is another item than `/home/alice/.claude-work`.
Write the directory in the node's configuration exactly as you set `CLAUDE_CONFIG_DIR`, as an absolute path.

### Reading the usage

List the sources in `~/.agency/config.json`, with no secret in it, and restart the node:

```json
"funding": [
  { "id": "personal-1", "label": "Claude (personal 1)", "kind": "subscription",
    "collector": { "type": "claude" } },
  { "id": "personal-2", "label": "Claude (personal 2)", "kind": "subscription",
    "collector": { "type": "claude", "configDir": "/Users/alice/.claude-accounts/personal-2" } }
]
```

- `collector` makes the node read the source itself. Without `configDir` it reads the login in `~/.claude`.
- The usage goes to `usage/<id>.json` in the data directory, or to `usageFile` when the source has one. A source with only a `usageFile` is kept by another tool, as before.
- For each source the node reads the login's access token when it needs it, asks `https://api.anthropic.com/api/oauth/usage` for the 5-hour and 7-day windows, and writes only those two windows. It keeps no token and writes none to a file or the log.
- It also reads `oauthAccount.accountUuid` of the login's `.claude.json` (in `configDir`, or `~/.claude.json` for `~/.claude`), and nothing else of that file, and writes its hash beside the windows (`subscription`). Another node that you let read the usage (below) can then tell that two sources report the same account. The account id and the email are never written or sent.
- It asks each source at most every 5 minutes. After a failure it waits twice as long each time, up to an hour, and longer when the service asks for it. A failed read leaves the last file in place, and the overview shows when the file was last written.
- It never renews a token itself. A refresh token is used once and replaced by a new one, so two programs that renew the same login at once leave one with a token that no longer works, and Claude Code then forgets the login. An access token lasts some hours and Claude Code renews it when it runs with that login. A login nobody uses would stay expired, its usage would be `unknown`, and nothing would ever be moved onto it, so the node has `claude` renew it:
  - When a login's token has been expired for 10 minutes (a session that uses the login would have renewed it by then), the node runs `claude -p "Reply with the single word: ok" --model haiku --no-session-persistence` once, with that login's `CLAUDE_CONFIG_DIR`, from an empty directory (`renewals/work` in the data directory), with `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, and `CLAUDE_CODE_OAUTH_TOKEN` removed so that it uses the login. It stops it after 60 seconds, throws its output away, and reads the login again. It does not touch the credentials itself.
  - The limits for a login: at most one run in 3 hours and four in 24 hours, and no run for 6 hours after one that failed. They are kept in `renewals/` of the data directory, so a node that restarts does not start counting again. A run costs a few tokens of the subscription. The log says when it runs (event `usage`: `running claude once to renew an expired login`), and a failed run is in the line of the failed read, with why: `claude` was not found (put its directory on the `PATH` of the launchd agent or the systemd unit, or set `command`), it did not finish, or it exited with an error, which is usually a refused login that needs `claude` and `/login` for that `CLAUDE_CONFIG_DIR` again.
  - The one case in which this can collide with Claude Code is a session that is open on the same login and renews it in the same second as the run, which is the collision two Claude Code sessions have with each other. The 10 minutes make it unlikely. `"renew": false` in the source's `collector` turns the run off; `"command": "/path/to/claude"` names the program (default: `claude` on the node's `PATH`).
- On macOS, the first read of each Keychain item asks you to allow `security` to use it. Choose **Always Allow**. The node waits 20 seconds for the answer and tries again later.

To read a ChatGPT plan that you use through Codex, log in with ChatGPT (`codex login`) and list it as a source:

```json
{ "id": "codex", "label": "ChatGPT (Codex)", "kind": "subscription",
  "collector": { "type": "codex" } }
```

- `codexHome` names the `CODEX_HOME` of another login (default `~/.codex`). `command` is the path of `codex` when it is not on the `PATH` the node runs with.
- The node starts `codex app-server` and asks it for the plan's rate limits (`account/rateLimits/read`). The 5-hour and the weekly window go to the usage file, as for Claude, on the same schedule.
- Codex holds its own login, so the node reads no Codex token. Codex renews its login as it does for any run.
- The answer names the plan's account by an id. The node keeps only its hash, as for a Claude login, so that another node can tell that two sources report the same account.
- A login that uses an API key has no plan windows; the log says so. Codex marks `app-server` as experimental; this was checked with Codex CLI 0.151.

### Choosing the subscription for new sessions

The program that launches agent sessions can ask the node which subscription a new session should run on. The order of `funding` is the order of preference, and each source with a `collector` can set a threshold on its 7-day window:

```json
{ "id": "personal-1", "label": "Claude (personal 1)", "kind": "subscription",
  "sevenDayThreshold": 90, "collector": { "type": "claude" } }
```

`sevenDayThreshold` is a percent from 1 to 100 (default 80).

When `homeOrg` in `config.json` names an org whose definition describes this node with a threshold (`nodes[].funding.sevenDayThreshold`, which only the org's root signs), that one threshold applies to every source and the sources' own are not read. Another org's description of this node is never read.

```json
{ "homeOrg": "acme" }
```

```sh
agency funding pick --tool claude
```

prints one JSON object. `source` is the source to use, `env` is what to set for the session (`CLAUDE_CONFIG_DIR`, or `CODEX_HOME` for `--tool codex`; empty for the default login), and `reason` says why. `state` is:

| `state` | Meaning |
|---|---|
| `ok` | The first source whose 7-day window is below its threshold. |
| `unknown` | None is known to be below its threshold, and this source's usage cannot be read (the file is older than 30 minutes, or its window has reset). Unknown is not over. |
| `overThreshold` | Every readable source is past its threshold; this one has the most room before 100%. Sessions go on, and the overview should say so. |
| `none` | Every source has reached a limit (a window at 100). There is no `source`, and the command exits with 3. |

`env` names the login's directory. When the sessions of a source run with another directory than the login that reads its usage, name that one in the `collector` too: `sessionConfigDir` for `claude`, `sessionCodexHome` for `codex`, as an absolute path.

```json
{ "id": "personal-2", "label": "Claude (personal 2)", "kind": "subscription",
  "collector": { "type": "claude", "configDir": "/Users/alice/.claude-accounts/personal-2",
    "sessionConfigDir": "/Users/alice/.claude-accounts/sessions-2" } }
```

The node still reads the usage with the login in `configDir` (`codexHome`), and it is the Claude login there that it has renewed. `pick` and `list` give the session's directory in `env`. The node never opens the session's directory: sign in there yourself, with the same subscription, or the usage is that of another one. A version of the node that does not know these settings refuses the configuration, so update the node before you add them.

`agency funding list` prints the same sources in order, with their `env`, threshold, and where each stands now, for a program that needs to know every configuration directory and which logins are past their threshold. Each source has three flags, always present:

| Flag | True when |
|---|---|
| `overThreshold` | its 7-day window is at or past its threshold (also at 100) |
| `blocked` | a limit of the plan itself is reached: the 7-day window at 100, or the 5-hour window at 100 and not yet reset |
| `unknown` | its usage cannot be read now (no file, a file older than 30 minutes, or a window that has since reset); the other two flags are false then, since unknown is not past |

A program that moves running sessions off a login should do so only when that login is `overThreshold`, and not move them onto one that is `blocked` or `overThreshold`. `pick` carries the same flags for the source it chose. Neither command needs a running node or the account key, and neither prints a secret: `env` holds paths.

A session that is running keeps the source it started on; only new sessions move. The usage can be 5 minutes old, so a source can pass its threshold by what 5 minutes of work uses: leave room under 100.

Each source is one person's own subscription, and a node serves one account, so switching stays within one person's subscriptions. Never share a login with another person or pool logins across people: Claude's consumer terms forbid sharing an account. Switching is also not a way around a limit: a source at its limit is not picked until its window resets.

### Forecasting a source to its reset

`agency funding pick` and `list` say where each source stands now. To decide how many sessions to run, ask where each is going:

```sh
agency funding forecast --running personal-1=5 --running personal-2=2
```

prints, for each source with a collector, as JSON: `used` (the 7-day window's percent now), `resetsAt` and `hoursToReset`, `percentPerHour` (the rate over the last `--hours` hours, 6 by default, from the readings the node's collector keeps in `usage/<id>.readings`), `reachesThresholdAt` and `reachesThresholdBeforeReset` (when the window reaches the source's threshold at that rate, and whether that is before the reset), `usedAtReset` (the use at the reset at that rate; it can pass 100), and `summary`, one sentence that says the same. `--tool` limits it to one tool.

`--running <source>=<n>` says how many sessions ran on a source over those `--hours` hours, once for each source (a source named twice is refused). One session is taken to use the rate over `n`, so give the number that did the work the rate was measured on, not the number you plan to run, and `sessions` says `canCarry`, how many such sessions fit between now and the reset without passing the threshold (those running included), and `more`, how many more can start (below 0, how many too many run). `--running-from <file>` (or `-` for the standard input) takes the counts from the harness's list of members instead of typing them: `scrum member list --json | agency funding forecast --running-from -`. Each member whose `running` is true, whose `standby` is null, and that has a `source` counts for that source (the list's `state` is not read); a source this node does not have is left out (it is another node's), and a source named both by `--running` and by the list is refused. The list says who runs now, while `--running` says who ran over the `--hours` window, so they agree only when the same members ran the whole window: after members start or stop, either use a shorter `--hours` (the readings must span an hour) or give the counts with `--running`, since a count taken too high makes each session look cheaper than it was. Without `--running` or `--running-from` there is no `sessions`.

The running node's own route (`GET /api/funding/forecast`, which the web client and the `funding_forecast` tool of `agency mcp` read) needs no counts: for a source it is given none for, the node counts the sessions itself. It asks the runtime of each team it hosts for its members (the optional op `members`, which the harness lists in `describe`) and counts the members that run now, are not on standby and run on that source, added up over the teams; a member that runs on a login of its own, or on a source of another node, is not counted. A team that does not answer, or whose runtime is too old to list `members`, gives no count: the node then has no count for the sources it was not given one for, and says no `sessions` for them (never 0). The members are those running now, while the rate is measured over the last hours, so right after members start or stop the count and the rate disagree: use a shorter `hours`, or give `running`, which always wins for its source. The command `agency funding forecast` does not ask the teams (it needs no running node): give it `--running` or `--running-from`.

`state` is `ok` when there is a rate, `notEnoughReadings` when the readings do not span an hour yet (the node keeps none from before it first ran this version, and a source whose usage file another tool keeps has none), and `unknown` when the usage cannot be read now, as for `list`. The rate is the use at the last reading less the use at the first, over the time between, and the use is a whole percent, so a rate over a few hours is rough: widen `--hours` to smooth it. A source with a use that is not rising has `percentPerHour` 0 and no `reachesThresholdAt`. Like `pick`, the command needs no running node and prints no secret.

### Reviewing the org's progress

```sh
agency progress --org acme --days 7
```

asks the running node (over loopback, as its owner) how the org is doing over the last days (default 7, at most 90) and prints a short table: the pull requests merged by type and by day, the members' busy, waiting and idle time and their cost, the cost, the utilization (busy over busy and idle time of the members) and the cost per merged feature and per merged pull request, and where each funding source of every node stands, with its threshold for this node's. `--json` prints what `GET /api/orgs/<org>/progress` answers instead (see "Progress" in [protocol.md](protocol.md)), for a program. The numbers are those of the evaluation and of the funding view, from every node the org's teams run on; a team whose node cannot be reached is named at the end, and the others are still counted. The node must be running, and it must be the owner's.

The table adds, for each team that has a plan, an effort or a spend to tell, the measured split of its cost by work type beside its plan's allocation, its cost by work type (what no work type was found for is named `unclassified`), and this week's spend against its weekly budget with where that stands (`ok`, `warning` from 80 percent, `over`), then the org's budget for the week. A team whose effort or usage could not be read has no such numbers and is named, never shown as zero.

What GitHub adds is read from the repositories of the teams this node hosts (their `delivery.repos`, each once), or from the ones the node's `progress` setting names:

```json
"progress": { "repos": ["acme/app", "acme/web"], "ownerRequestLabel": "owner-request", "releaseRepo": "acme/app" }
```

`repos` (at most 50, each `owner/name`; with `host` for a GitHub Enterprise Server) replaces the teams' repositories. `ownerRequestLabel` is the label of the issues the owner asked for (default `owner-request`; no comma). `releaseRepo` is where the nodes' releases are cut (tags `v<release>`); without it, the one repository of the review when there is exactly one, and no distance is told otherwise. The table then adds the issues closed (and the owner's requests closed and open, with the oldest open one), the releases cut, each repository's merged pull requests, and for each node of the org the commits its release is behind the default branch (and how many begin with `feat`; the feature count is left out when GitHub lists fewer than all of them). A repository that cannot be read is named and the others are counted. GitHub is read with the machine's `gh` login, read-only, and what it said is kept like the pull requests are (see "Delivery metrics"): the review answers at once from what is kept, and waits at most 8 seconds for what is not, naming the repositories and releases that are still being read ("the numbers are still being read from GitHub; ask again in a moment"); the read goes on, and a review asked a minute later has it. So on a node that has just restarted the first review may name the busiest repository, and the next one does not. The issues closed are counted by GitHub's search API, which has a rate limit of its own (30 requests a minute, and a repository takes two), so a cold read of many repositories (`progress.repos` takes up to 50) can pass it: the repositories that were refused are named as unavailable (never counted as zero), and a review asked a minute later reads them. The `ownerRequestLabel` may hold no quote or backslash. `agency progress` waits up to 90 seconds for the node; if it says the node did not answer within that time, the node is running and still reading: try again in a minute.

### Starting a plan from what was measured

```sh
agency plan-suggest --org acme --days 28 --margin-percent 25
```

asks the running node (over loopback, as its owner) for the org's effort over the last days (default 28, at most 90) and prints, for each team, a table row and the plan it would have if it started from what was measured: the split of the team's cost by work type in whole percents that add up to 100 (the cost that no work type was found for, such as work not merged yet and reverts, is shown as its own share and is left out of the split), and a weekly budget, the period's cost for a week plus the margin (default 25 percent), rounded up to whole dollars. A team with no classified cost has no split and gets no line; a team whose numbers cannot be had is named with the reason, never shown as zero. Under the table is **one** `agency team-plan` command that sets every team's plan together, in one version with one signature, so the root's node asks for the owner's presence (Touch ID) once and not once for each team: `agency team-plan --org acme --plan app=56/0/28/11/5/88 --plan web=50/50/0/0/0/7` (each `--plan` is `<team>=<new feature>/<improvement>/<maintenance>/<debt>/<incident>/<weekly budget>`: percents that add up to 100, then whole US dollars). The plans are set together or not at all: one that does not add up to 100, a team that is not in the org, or a team named twice refuses all of them, and a team that already has the plan is left and named. `--json` prints the plans as JSON instead of the table, and `agency team-plan --org acme --from -` reads that JSON from the standard input (`--from <file>` from a file): `agency plan-suggest --org acme --json | agency team-plan --org acme --from -` signs what the table would have said, which may differ from the table you read when the node measures again in between, so read the table first. A team with no plan in the JSON (no cost was classified) is left as it is. The command `plan-suggest` prints only: nothing is signed or written. The node must be running, it must be the owner's, and it needs the `effort` capability.

### Letting another node read the usage

When some of your teams run on another node, your home node can read that node's subscriptions beside its own, so that you can see how close each one is to its limits, and when two sources on two nodes report the same account. Your home node gives them to you at `GET /api/funding` of its Client API (see "The owner's view: `GET /api/funding`" in [protocol.md](protocol.md)). The web client shows them in a unit's **Budget** tab, under **Subscriptions**: for each node that runs one of the unit's teams, its subscriptions, or why they could not be read, and on each card the sources the node says report the same subscription. That is the node's word, from the accounts the sources report, never something the screen checks. The apps do not show them in this release. The other node answers only the members its owner lets read its funding, and by default no one. On the other node, run:

```sh
agency funding allow --org acme --member alice
```

- It pins alice's account key as acme's definition on that node gives it now. Only a read by alice in acme, signed with that key, is answered. Anyone else gets the answer a stranger gets, as does alice herself after her key changes; run `allow` again then.
- What she reads is each source's id, label, kind, usage windows and when they were read, and a value that tells her two sources report the same account. She never reads the account, the email, or anything of how the node reaches a source (files, configuration directories, programs).
- `agency funding readers` lists who may read, and says when a pinned key is no longer the member's. `agency funding disallow --org acme --member alice` takes the entry out.
- The commands change `federation.fundingReaders` in `config.json`, and need neither a running node nor the account key. A running node takes the change at its next write of `config.json`: restart it to take it now.
- A node of an older release does not offer this (its `about` does not list `fundingReads`), and is not asked.
- Your home node names each other node by your label for it in `homeNodes`, or else by its host, never by what the node says. It gives each one as read, not shown (the node does not let you read it), not offered (an older release), or unreachable, with the reason. It reads the nodes again at most once a minute, and at most 16 reads at a time. "Reports the same account" is the nodes' word, which nothing can check.

## Delivery metrics

The evaluation screen shows how fast each team ships: the pull requests it merged by type, how long they took from open to merge, how long its default branch's CI was red, reverts, and what its tokens cost for each merged pull request ([protocol.md](protocol.md#evaluation) defines every number). The node a team runs on works the numbers out from the team's repositories on GitHub, and other nodes read them from it.

To turn it on for a team, name its repositories (`owner/name`) in `teams[].delivery` of `~/.agency/config.json`, and restart the node:

```json
"teams": [
  { "org": "acme", "team": "app", "owner": "owner",
    "runtime": { "command": ["scrum", "runtime"] },
    "delivery": { "repos": ["acme/app", "acme/web"] } }
]
```

- A team whose repositories are on a GitHub Enterprise Server names its host in `delivery.host`: a host name with no scheme, path or port, and `github.com` when it is left out.

  ```json
  "delivery": { "host": "git.example.com", "repos": ["acme/app"] }
  ```

  `owner/name` is then a repository on that host. A host that is not a host name (letters, digits, hyphens and dots, with no scheme, port or path) stops the node at start, naming `teams[n].delivery.host`. The node tells `gh` the host (`gh api --hostname`, which wins over `GH_HOST`) and asks the same questions as for github.com, so the host has to know the types of the board's projects that they read. To check, run the command below as the account that runs the node: both `a` and `b` must answer a name, and a `null` means the Server is too old for that type, so its numbers show the reason that the host did not answer the request.

  ```sh
  gh api --hostname git.example.com graphql -f query='{ a: __type(name: "ProjectV2ItemStatusChangedEvent") { name } b: __type(name: "ProjectV2ItemFieldSingleSelectValue") { name } }'
  ```

  The login the node needs is the host's own: run `gh auth login --hostname git.example.com` as the account that runs the node, with the same advice as below. A team that names no host, or `github.com`, is read exactly as before. The reasons below that say "the GitHub host the team names" never name it, since they go to everyone who reads the team.
- `delivery.repos` holds at most 50 repositories, each written `owner/name`, none twice (names ignore case); a node that finds otherwise stops at start and names `teams[n].delivery.repos`. A team that works in two or more repositories is also shown the numbers of each (`byRepository`, see [protocol.md](protocol.md#evaluation)).
- The node reads GitHub through the machine's own `gh` login, read-only: it runs `gh api` for reads only (a GraphQL query for merged pull requests, the issues they close, their labels and their single-select fields on the board ("Work type", and the field that names the team), and when those moved to In Progress on the board, and a read of the workflow runs on the default branch). It holds no token, and the configuration has none. It keeps what it read for each repository in memory (not on disk): the numbers that are less than 10 minutes old are served as they are, and older ones, up to a day, are served at once while the node reads again, with the time they were read (`readAt`), so a screen never waits for a read of GitHub that has been made. Right after the node starts, the first read of a busy repository takes tens of seconds: the screen then shows each team as unavailable with "the numbers are still being read from GitHub; ask again in a moment" after at most 20 seconds, and the read goes on, so the next look has the numbers. `gh` must be installed, on the `PATH` of the launchd agent or the systemd unit (see "Run it with launchd"), and logged in as the account that runs the node (`gh auth login`). `GH_HOST` and the rest of `gh`'s environment work as they do for `gh`.
- Prefer a login that can only read: `gh auth login --with-token` with a fine-grained token that has read access to the repositories' pull requests, issues, Actions, and metadata, and to the project (for the time an issue moved to In Progress).
- When several teams merge into one repository (the node team, the web team, and the Apple team of one org, say), each would show the whole repository's numbers. Give the board a single-select field that says which team an issue belongs to (for example `Team`, with one option for each team), set it on the issues, and name it in each team's `delivery` together with the team's own option:

  ```json
  "delivery": { "repos": ["acme/app"], "teamField": "Team", "teamValue": "Keel" }
  ```

  The team then counts only the pull requests that close an issue with its option. A pull request that closes no issue, or an issue with no `Team` value, counts for no team, so set the field when you file an issue. The numbers then also say how many such pull requests there are, for each repository and type (`withoutTeam`, on the team and, each pull request once, on the org's answer), so that the teams' pull requests and these are every pull request merged. The two keys go together: a node refuses to start naming the setting when only one is given. Main's CI belongs to the repository, so teams sharing it show the same red time. Without the keys, nothing changes: every pull request of the repositories counts.
- When the team's runtime reports participants (`participantMetrics`), the team's numbers also say, for each participant, how long their sessions worked, waited for a human's decision, and sat idle, what their tokens cost, and how many of the merged pull requests are theirs (`merged`, and `unattributedMerged` for the ones whose author the runtime does not know). The node asks for the same days at its own time zone. Without the op, or when what the runtime answers is not what was asked for, the participants are left out and everything else is the same. The time spent waiting for a human is a lower bound where the runtime sees only some of the waits.
- What GitHub said is kept in memory for each repository (see the first bullet of this list), so reading the screen does not spend the login's rate limit. Nothing is written to disk.
- For the effort screen to tell improvement from new feature, give the board a single-select field named `Work type` with the options `New feature`, `Improvement`, `Maintenance`, `Tech debt`, and `Incident`, and set it on the issues. A pull request that closes an issue with no value is split by its title's type, and a fix of an issue labeled `incident` is incident.
- The effort screen (where a team's tokens went, by work type, at `/api/orgs/<org>/effort`) is worked out from the same repositories and from the token usage the team's runtime reports (`tokenUsage`). It is an estimate: the runtime reports cost by day, so a day's cost is shared out among the types of the pull requests merged that day, or, on a day nothing merged, among those of the next day that has some ([protocol.md](protocol.md#evaluation) has the rule). A team whose runtime does not report token usage is listed with a reason, never with zero.
- A team with no `delivery`, or whose numbers cannot be read, is not an error: the screen lists it with the reason:

| Reason on the screen | What to do |
|---|---|
| no repositories are configured for this team | Add `delivery` to the team on the node it runs on. |
| the GitHub CLI (gh) is not installed on the team's node | Install it, and put its directory on the `PATH` of the agent or the unit. |
| the GitHub CLI (gh) on the team's node is not logged in | Run `gh auth login` as the account that runs that node. |
| the numbers are still being read from GitHub; ask again in a moment | Nothing is wrong: the first read of a busy repository takes tens of seconds, and goes on after the screen stopped waiting. Look again in a minute. |
| GitHub's rate limit is used up for now | Wait; the node asks again after ten minutes. |
| GitHub did not answer in time, or did not answer the request | Check that machine's network, and that the login can read the repositories. |
| the GitHub CLI (gh) on the team's node is not logged in to the GitHub host the team names | Run `gh auth login --hostname <host>` as the account that runs that node. |
| the rate limit of the GitHub host the team names is used up for now | Wait; the node asks again after ten minutes. |
| the GitHub host the team names did not answer in time, or did not answer the request | Check that machine's network to the host, that the login can read the repositories, and that the host can answer the same questions as github.com. |
| the team's node does not give delivery numbers | That node is older than this feature: update it. |
| the team's node does not give delivery numbers to this account | The account is an answerer in the org, who does not read them. |
| the team's runtime does not report token usage | Use a runtime that lists `tokenUsage`; until then the team's effort is not shown. |
| the team's node does not give effort numbers | That node is older than this feature: update it. |
| the team's node does not give effort numbers to this account | The account is an answerer in the org, who does not read them. |
| a repository of the team is not written owner/name | Fix `delivery.repos` in the configuration of the node the team runs on. |
| the team's node did not answer | That node is down or unreachable. |

## The org's numbers

The org states what it measures (its KPIs) in its definition, with no number. The numbers themselves (revenue, retention, a lead time) are business data, and the node keeps them in `outcomes/<org>.jsonl` of its data directory, one line for each number, with the directory readable by its owner only (`0700`, the file `0600`). Nothing else the node serves holds them, and only the node's owner reads or enters them: `agency outcome-add --org acme --kpi revenue --date 2026-11-24 --value 1350000` enters one, and `agency outcome-list --org acme --kpi revenue` lists a KPI's numbers.

- **Back this directory up, and keep it out of anything shared.** A backup of the data directory holds the numbers, so treat it like the account key.
- The numbers are for reading how a measure moves, not for accounting.
- **Numbers the node works out itself.** A KPI of the delivery of a team that runs on this node can take its daily number from the node's delivery numbers instead of being typed in. List it in `config.json` and restart the node:

  ```json
  "outcomes": { "connectors": [
    { "org": "acme", "team": "app", "kpi": "features-merged", "metric": "newFeaturesMerged" }
  ] }
  ```

  `metric` is one of `newFeaturesMerged` (a count), `newFeaturePrLeadMedianSeconds`, `prLeadMedianSeconds` and `mainRedSeconds` (seconds), and `costPerMergedPrUsd` (money in USD); the KPI's unit must be that one, and the node refuses to start, naming `outcomes.connectors[n].metric`, when it is not. The team must run on this node and have `delivery` set (see "Delivery metrics"), and a KPI has one connector. Once a day is over (in the node's time zone) the node enters that day's number with the source `connector` named `delivery`, for the last 30 days at most when it first starts. It never enters a day that already has a number of any kind, so a number entered by hand stays, and it enters a day once (and only from numbers read after the day was over: a day that ended after GitHub was last read waits for a newer read): when GitHub's facts are corrected later, the number is not written again (enter a corrected one by hand to replace it, as for any number). A day with nothing to compute a median or a cost from has no number, which is not 0; a KPI that the org's definition does not list yet waits until it does. What the node could not read (GitHub not answering, a runtime that gives no token usage for the cost) is tried again after ten minutes and said once in the node's log.
- **Showing a number to a team.** A team's harness is handed no number by default. The owner marks a KPI with `agency kpi-add ... --shown-to-teams` (or `agency kpi-set --org acme --kpi activation --shown-to-teams true`; `false` takes it back), which is a new version of the definition like any KPI change, and from then on the node hands the harness of a team whose plan aims at that KPI the latest number it holds for it, with the day it is of and whether it was typed by the owner or brought by a connector (`manual` or `connector`; a connector's own name is never sent), and nothing else (`figures` of the runtime's `view`, see "Figures for a team's harness" in protocol.md). A KPI the team's plan aims at that is not marked is handed as "not shared", which is not the same as "no number". Every node of the org must list `orgKpiShown` before the root signs the first mark.
- **The readings.** `GET /api/orgs/<org>/outcomes/readings` (the owner only, like the numbers) says how each KPI a team's plan aims an epic at stood around the day the epic shipped. A team's view keeps a finished epic for a limited time (30 days for the scrum harness), so the node writes the day it first sees an aimed epic finished into `outcomes/<org>.ships.jsonl` (the same directory, the file `0600`; it holds a team, an epic and a time, and no number) and never changes it. Keep it with the numbers, and back it up the same way: without it, a reading of an epic that left the team's view cannot be made.

## The maintenance state of repositories

A unit that is kept only in maintenance (a finished open-source project) is watched by the state of its repositories rather than by a growth number. The node has a plugin for it, `agency-maintenance`, which reads, for each repository you list, its open Dependabot alerts by severity and its open pull requests from Dependabot or Renovate with the age of the oldest. Its rules are no open critical or high alert and no update pull request older than 7 days; a repository whose alerts are turned off is shown as "cannot be read", never as 0, and its rule is unknown.

Make a GitHub token that may read the Dependabot alerts and the pull requests of those repositories, put it in an environment variable of the node's process (in the unit file or the launchd plist, never in `config.json`), and list the plugin in `config.json`:

```json
"plugins": [
  { "id": "agency-maintenance",
    "keys": [{ "name": "GitHub token", "env": "AGENCY_GITHUB_TOKEN" }],
    "settings": { "repos": ["acme/app", "acme/web"] } }
]
```

`repos` are at most 30 lines of `owner/name`, each at most 80 characters and none named twice (without regard to case). The node refuses to start for one that is not, naming it. Restart the node, switch the plugin on (`POST /api/plugins/agency-maintenance/on`) and attach it to a unit. `api-origin` is optional: `https://host` (with a port if it has one, and no user, path or query) names the GitHub API of a host of your own, such as `https://api.acme.ghe.com`; for a GitHub Enterprise Server, whose API is under `/api/v3`, write `https://host/api/v3` (exactly that path, with no final `/`). Without it the plugin reads `api.github.com`. The node refuses to start for a value that is not such an origin, or that names a place off the public internet (`localhost`, a private or link-local address), and connects to a name only at addresses it has found public. The token goes to the one host the entry names (`api.github.com` without `api-origin`), only under the path it names, and to no other host, and it is in no log line, error or answer. `docs/data.md` says what the node sends, and `docs/protocol.md` ("Plugins") what the plugin answers.


## Moving an org to units

An org is written with departments and teams until its root moves it to units: areas that nest, a team being the area a harness runs, the org's AI agents, and a head for each unit and for the org. The move is one signed version, and it is one way: a later version is written in units too. Run it on the root's node:

```sh
agency org-shape --org acme
```

It reads the runtime of each team that runs on this node and prints what it would sign: the move, an agent for each AI agent a team reports (its name made into an id, with the team's id before it when the org has that id already), and each team's lead as the head of its unit when the lead is one of those agents or, for a person, a member the team's `people` map names. The plan lists each agent with its runtime name, team and label side by side, each quoted with the quote and the backslash escaped, so that a name cannot end its own column; it warns under an agent whose label looks like a member's, seat's or external party's (a Cyrillic А for the Latin one, say), holds one inside it (`Owner (Alice)`) or mixes Latin letters with lookalikes of another script, and it ends with a line that counts what it does (`org-apply` shows the same). An agent is left out, and the plan says why, when its label is the label of a member, seat or external party (ignoring case and spaces: an agent's label comes from its runtime, and must not pass for a person) or when the team's `people` map gives its runtime name to a member; `agent-add` and `org-apply` refuse such a label too. It also writes, once the version is signed, a `people` entry in this node's `config.json` for each agent it made (the runtime's own name for it, mapped to its id, where the team's map has none for that name), so that the team's lead who became its unit's head is not marked as one the team's harness disagrees with; restart the node for the entries to count. It then asks before signing, so the root key's one prompt covers all of it, and the prompt names every removal and every change to a team, however long the list. A team that runs on another node is not read: that node's agents are added with `agent-add` or `org-apply`. `--yes` signs without asking, and `--plain` moves the org and nothing else (no agents, no heads).

It is refused, with the reason, when a department and a team share an id (there is no rename: add a department with another id, move what the old one holds, and remove it), when the org is in units already, or when a node of the org does not list `unitShape` yet: the refusal names each node that is behind. Update those nodes, then run `agency sync` and try again. Every team keeps its id through the move.

Once the org is in units:

- `unit-add --org acme --unit studio --label Studio [--parent product] [--head alice]` adds a unit that no harness runs, `unit-set` changes its `--label`, `--parent` (or `--no-parent`) and `--head` (or `--no-head`), and `unit-remove` removes one that holds nothing. `unit-set --node https://agency.example.com` makes a unit a team, run by the harness of the node at that origin, and `--no-node` makes it no team. The root's node reads that node first, as `team-add` does. The node the version places the team on serves it from that version on, with no command and no restart, once it can run it (see "The team runtime"). A team that is on a node already moves with `team-move`, and a team with a plan keeps its place until `team-plan --none` clears the plan. As with `team-remove`, `--no-node` (and `node: null`) is refused while this node's `config.json` still runs the team: take it out of `teams` first. Units nest at most 16 deep and an org has at most 200 of them; the refusal names the limit.
- `unit-budget --org acme --unit product=1000 --unit web=300 [--clear studio]` sets the weekly budget of each unit, in whole US dollars at API prices (at most 1000000), in one version with one signature: one presence prompt for all of them, and all or none, so a unit that does not exist, one named twice, or one that has a plan (its budget is its plan's: change it with `team-plan`) refuses every unit. `--clear <unit>` takes a unit's budget away, and a unit that is already as asked is left and named. What a unit gives to the units below it may pass its own: `GET /api/orgs/<org>/budget` says so (`exceeded`) and nothing is refused or stopped. The org's frame is the budget of its one top unit. Every node of the org must list `unitBudgets` before the root signs the first budget.
- `agent-add --org acme --agent app-lead --label "App lead" [--unit app]`, `agent-set` and `agent-remove` change the org's AI agents. An agent has no key, no account and no devices: it signs and answers nothing. One that heads a unit or the org is kept until another head is named.
- `org-head --org acme --head alice` names the org's head, and `--none` leaves it to the root's person.
- A head is a person or an agent of the org. It decides nothing: it shows who reports to whom on the org chart.
- A delegation lets a member sign the changes below a unit with a key of their own, without the root key each time (agency#684):
  - `sequencer-key-set --org acme` makes the org's sequencer key on the root's node, and names it in a version. The node marks each version a unit's key signs with it, unattended and without the root key. It is kept outside the data directory, never in an export or a backup. On macOS that is an item of your login keychain under its own name ("agency sequencer key"), which only the `agency` binary that made it can read without the keychain's own question, so another program of your user cannot read it silently; marking a version asks nobody (no Touch ID). On Linux it is a file of its own (`~/.config/agency/sequencer-keys/`, readable by your user only). On macOS you can keep it in that file instead by setting `AGENCY_SEQUENCER_KEYS_IN_FILES=1` when you make it and each time the node runs; the keychain item and the file are not read as each other. Elsewhere the command refuses unless you set `AGENCY_SEQUENCER_KEYS_IN_FILES=1`. After `agency` is updated or rebuilt (a build without a signing identity is a different program to the keychain), the keychain no longer gives the new program the key without asking, and the node never waits for an answer: versions a unit's key signs are then not marked, and `agency status` and the error say why. Run `sequencer-key-set --org acme` again: the updated program makes a key it made itself, and removes the old one once the new version is written (an old item the keychain will not let it remove stays in the login keychain: remove "agency sequencer key" in Keychain Access). Setting a key again always removes the key it replaces, and a key made for a version that could not be written.
  - `unit-key-set --org acme --unit dev --account bob --public-key <key> --units 20 --agents 20` delegates `dev` to bob's key. The two numbers are the most units below `dev`, and agents in it, that a version his key signs may have. `unit-key-remove` takes the delegation away in a version.
  - `unit-key-suspend --org acme --unit dev` makes the root's node mark nothing that key signs, at once and with no version, for a key that may be lost, and nothing a key handed on from it signs; `unit-key-resume` undoes it. The key is suspended for `dev`: a new key you set for `dev` works at once, and the same key set again for `dev` stays suspended.
  - Removing a member or a unit that a delegation names is refused until the delegation is removed.
  - On the member's own node, `unit-key-create --org acme --unit dev` makes the key and prints its public key, for `unit-key-set` on the root's node. It is kept as a root key is, and the prompt names the change each time, removals always. In the keychain (`rootKeys: keychain`) each signature asks for your presence. In files it signs without asking, whenever a program of your OS user asks, so the command says so, and on a system other than Linux it refuses unless you set `AGENCY_UNIT_KEYS_IN_FILES=1`.
  - `unit-apply --org acme --unit dev --file changes.json` then signs a list of changes below `dev` with that key, in the same file format as `org-apply`, and sends it to the root's node. The root's node marks it and sends it out, with no root key and no prompt on its side. If the root's node has a newer version, your node takes it and signs the change again once. A root's node of an older release answers that it does not take it.
  - **Delegating a unit to an agent** (an agent-held delegation, for an agent of the unit that signs without you each time): on the root's node, `unit-key-set --org acme --unit dev --agent scout --public-key <key>` hands over the whole unit (the units below it and its agents, the ones you add or move in later too, and removing one needs no new delegation) unless you name less with `--reach-units`, `--reach-agents` and `--reach-externals`. A reach you name stays the list you named; removing what it names takes it out of the list in the same version. Every node of the org needs a release that lists `agentUnitWholeSubtree` first. `--until` sets an end, `--per-hour` and `--per-day` the most versions the key may sign, `--removals-per-version` and `--removals-per-hour` the most removals it may make before a version waits for you (each optional: one you leave out is no limit), `--budget-ceiling-usd` how far it may raise the weekly budgets, and `--under` hands the delegation on from the one above. A change that gives a person or a device a key, or sets a delegation, is never marked for an agent's key: your node holds it for you to sign.
  - Where the agent runs, `unit-key-create --org acme --unit dev --agent scout` makes its key in a file only that account reads (`$XDG_CONFIG_HOME/agency/agent-keys/`, never inside a git work tree) and prints the public key for the command above. Every process of that OS account can use the file: run each agent that holds one under an account of its own. `unit-apply --org acme --unit dev --agent scout --key-file <file> --file changes.json [--note "<words of whoever asked>"]` signs a list of changes below `dev` as that agent and sends it to the root's node, which marks it, or tells you it holds it for the owner.
  - **Taking back.** On the root's node, `unit-take-back --org acme --unit dev [--version <n>]` shows what returning everything the key may change to version `n` (default: the version before the newest the key signed) would do, signs it with the root key, and in the same step suspends the key of `dev` and of every delegation below it; `unit-key-resume` lets one again. `unit-key-suspend` alone stops marking without a version. `agent-key revoke`, run on the root's node, also suspends a delegation whose key is the revoked grant's key; run on another node it says that the delegation goes on until the root suspends or removes it.
- `dept-add`, `dept-set`, `dept-remove`, `team-add`, `team-dept`, `team-set`, `team-move`, `team-plan` and `team-remove` keep working on both shapes. In units a team may be put under another team (`team-dept --dept <a team's id>`).
- `org-apply --org acme --file changes.json` applies a list of changes as one version, for a later reorganization: all of it or nothing, so one change the org refuses writes nothing. The file is JSON; a field you leave out stays as it is, and `null` clears it (a new unit, agent, or seat needs its `label`; a seat is a place no one has taken yet, which `seat-add --unit` and `seat-set --unit` place too; a unit's `node` makes it a team run by that node, as `unit-set --node` does, and `null` makes it no team; `team-move` moves a team that is on a node already):

  ```json
  {
    "units": [ { "id": "studio", "label": "Studio", "parent": "product", "head": "alice", "node": "https://agency.example.com" } ],
    "agents": [ { "id": "planner", "label": "Planner", "unit": "studio" } ],
    "seats": [ { "id": "carol", "label": "Carol", "unit": "studio" } ],
    "head": "alice",
    "remove": { "units": [], "agents": [] }
  }
  ```

  What is removed goes last, so one file can move a head off an agent and remove the agent.
- A team's `people` map in `config.json` may name an agent, so that the chart says who the team's harness calls its lead.
- Once the org is written in units, the root can name a team's owner and its participants in the definition instead: `agency team-parties --org acme --team app --owner alice --participant lead=planner` (the name the team's harness knows a participant by, then the id of the agent or party of the org it is; repeat `--participant` for each, and `--clear` takes them out again). The team's node then reads them from the definition, with no restart, and its own `owner` and `people` in `config.json` are no longer read: `agency status` names the entries there that differ. Every node of the org must list the capability `teamParticipants` first.

When a team's runtime names a lead who is not the unit's head, or names one while the unit has none, `agency status` says so under the org, with the command that fixes it. The node never changes the definition itself: the org's word wins, and the chart draws the head.

## Updating a node

```sh
cd ~/src/agency
git pull
(cd web && npm ci && npm run build)
cargo build --release -p agency-node
cp target/release/agency ~/.local/bin/agency.new && mv ~/.local/bin/agency.new ~/.local/bin/agency
launchctl kickstart -k gui/$(id -u)/local.agency.node
```

On Linux, restart the unit instead of the last line: `systemctl --user restart agency-node`.
With a release build, unpack the new tarball and install its binary as in "A release build", then restart the unit.
On macOS, `scripts/deploy-macos.sh` does these steps with a check at the end and a way back:

```sh
scripts/deploy-macos.sh --agency ~/.local/bin/agency --dir ~/.agency --label local.agency.node
```

- It builds the web client and the node from the repository the script is in. It refuses a working tree with uncommitted changes (`--allow-dirty` allows one), and checks that the new binary starts and serves on a throwaway data directory first (port 4790, or `SMOKE_PORT`; `--skip-preflight` leaves the check out). `--binary <file>` deploys a binary you built, without building.
- It signs the new binary, on a copy, with the code-signing certificate of the keychain (`scripts/sign-macos.sh`; what the signature is for is said with the root keys in the login keychain, above), and installs the signed copy. With no certificate it installs the binary as it is and says that the keychain will ask again after each update. It stops, with the node untouched, when a certificate is found and the signing fails. Under CI (the `CI` variable set) it signs only with the identity that `AGENCY_CODESIGN_IDENTITY` names, and stops after `AGENCY_CODESIGN_TIMEOUT` seconds (120) when the keychain asks a question, since nobody is there to answer it.
- It puts the new binary in place with one rename, and keeps the one it replaces as `agency.previous` next to it. The running node keeps the file it started from until the restart.
- It restarts the job, then waits up to 60 seconds (`--timeout`) for the node to answer at its `listen` address (`--url` names another) from a new process, and for that process to keep running for 5 seconds (`--settle`), so a node that starts and stops again is not taken for a good one.
- If the node does not answer, it puts the previous binary back, restarts the job again, and checks again. The exit status says what happened: 0 deployed; 1 not deployed, and the previous binary is back and answering; 2 not deployed, and the previous binary does not answer either (look at the node now).
- `--rollback` swaps the installed binary and the previous one, restarts, and checks the same way; running it twice goes back and forth.

The job must already be loaded (see "Run it with launchd"). The script does not touch the data directory or the job's file. Only one deploy runs at a time.

The data directory is not touched.
The node picks a new write token each time it starts, so open pages reload once before their next write.

### Signed reads between nodes of different releases

Nodes of one org read each other with signed reads. A node of this release makes a read for one particular node (it signs that node's id with it), once it knows that node lists `readAudience`; a node takes such a read only if it names itself. Update the nodes of an org in any order. A node still reads an older one the old way, and answers an older one the old way too, with two things to know:

- Once a node has taken a read that names it from an account, it takes no older read from that account. If one account has two nodes (for example one on a Mac and one on another machine) and you update one of them, the other one's reads of the updated node are refused (the node answers `404`, like for any read it refuses) until you update it as well. The updated node writes the reason to its log (`agency logs`): `a read signed by alice that names no node; …`.
- To let the older node through until you update it, add the account to `config.json` of the node that refuses, and restart it:

  ```json
  "federation": { "unboundReadAccounts": ["alice"] }
  ```

  Take the line out once both nodes are updated. The same line helps an account whose node you rolled back to a release without `readAudience`. A node keeps the accounts it has taken such a read from in `bound-readers.json` in its data directory, so a restart does not reset anything, and `agency status` lists them.
- When every node of the org is updated, set `"federation": { "requireReadAudience": true }` on each node to refuse the older reads from every account. Without it, a read that was made the old way and captured before its account first named the node can still be replayed there. `requireReadAudience` needs `url` to be this node's origin as `https://<host>[:<port>]` (or `http://` on a loopback address), and the node refuses to start otherwise.
- A team's node must be at an address on the public internet. A node refuses to write a version that places a team at `localhost`, a loopback, private, link-local or unspecified address, and to take one from another node, and connects to another node only at a public address. For nodes on one LAN, and for tests, set `"federation": { "allowLocalOrigins": true }` on every node of the org and restart them: they then write, take and connect to such origins, except in a version that an agent's key signed, which is always refused.

### The oldest app release the node serves

The apps say which release they are on every call, and `agency status` lists the releases this node has seen, with when each was last seen. When a change of the Client API is to leave old apps behind, set the oldest release this node serves on each platform in `config.json`:

```json
"oldestApp": { "ios": "0.4.0", "macos": "0.4.0" }
```

- Discovery (`/api/about`) gives it to your apps and to your guests' apps. Each app compares it with itself at start and says to update when it is older, instead of showing a broken screen. Another node never reads it.
- `agency status` prints it above the apps seen, and marks each release seen that is older than it.
- A platform is `ios`, `macos`, `android`, `windows` or `linux` (the last two are the desktop app), and a release is exactly `MAJOR.MINOR.PATCH`. Anything else stops the node at start, as every setting of `config.json` does.
- Leave it out while no change needs it. A node without it sets no floor.
- A running node takes a change at its next write of `config.json`, or when it restarts: restart it to take it now.
- A release before this one refuses a `config.json` that has `oldestApp`. Take the line out before you go back to an earlier release.
- A release that does not know `windows` and `linux` stops at start when `oldestApp` names either. Take them out before you go back to such a release.

### The measurements

The node times every request it answers and writes the numbers to `~/.agency/metrics/`, one file for each UTC day, for 30 days. They are the node's own data, on this machine only; nothing leaves it unless you scrape it (below). A request is named by the route it matched (`GET /api/orgs/{org}/teams/{team}/usage`, never the path with the ids in it), what matched no route is one series, `unmatched`, and no body, token, query, or address is kept. The owner reads them:

```sh
curl -s 'http://127.0.0.1:4400/api/metrics?days=1' | python3 -m json.tool | head
curl -s http://127.0.0.1:4400/metrics            # the text a Prometheus scrape reads, since the node started
```

- `GET /api/metrics?days=<1 to 30>&kind=&name=` answers, for each series (a route, a call the node makes, or what a client reported), how many calls, how many were errors, and the median, 95th, and 99th percentile in milliseconds, by hour for a range of up to 7 days (add `hourBuckets=1` to get each hour's buckets too, so that a screen can add the hours of several series and read the percentile of the whole; the answer is about 1.7 times larger). A percentile is the **upper bound** of its bucket (1, 2, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10 000, 30 000 ms): "p95 100" means at most 100 ms. The answer also says which series the performance budget applies to (a read the node answers from its own state, held to a 95th percentile of at most 100 ms in the reference environment) and the budget itself.
- To hold the node to your own numbers, set objectives in `config.json`, then restart the node: `"metrics": { "objectives": [ { "group": "teams", "p95Ms": 200 } ] }`. A `group` is one of `desk`, `teams`, `usage`, `evaluation`, `outcomes`, `devices`, `push`, `federation`, `metrics`, or `other` (the answer names the group of each series), and `p95Ms` is 1 to 30 000; a value outside these stops the node at start and says which. `GET /api/metrics` then says, for each, over the days asked for: `met` (the 95th percentile is within it), `notMet` (every duration in the bucket of the 95th percentile is over it), `undetermined` (the objective falls inside that bucket: the measurement cannot say), or `unknown` (no calls in the range), with the upper bound of that bucket, for the whole group and not for an answer narrowed to a kind or a name.
- `agency metrics [--days n] [--kind serve|call|client] [--name <name>] [--json]` prints the same as a table, from the files, so it works while the node is stopped and needs no key. `<=100` means at most 100 ms (the upper bound of the bucket), `>30000` is slower than the last bound, and the BUDGET column says `ok` or `OVER` for the reads the performance budget applies to. A running node writes its numbers once a minute, so the last minute is only in `GET /api/metrics`.
- The web client and the apps report to their node how long their own calls took, with `POST /api/telemetry` (a batch each minute); you do not set anything. Only the owner's clients are heard, a route that is not one of the node's is dropped, and the numbers appear as the `client` series of `GET /api/metrics`, so you can see what the person waited next to what the node took. A web client reports to the node that served it, and an app only to its own home node, so a node holds the numbers of the apps whose home node it is. The iPhone app reports and the Mac app does not (the node names a series by `web` or `ios`). An older app, from before the version that reports, sends nothing. An app that meets a node without the route (404), or that the node tells it is not the owner (403), stops reporting until it is opened again; the node's own `serve` and `call` series are complete without the reports.
- The iPhone and Mac apps report their own crashes and hangs to their home node, with `POST /api/diagnostics`, and to no one else; you do not set anything. Only the owner's apps are heard. A report holds the kind, when it happened, a few numbers, the app's version and build, the OS version and whether it was an iPhone, an iPad or a Mac, and the call stack as build layout (binary, UUID, offset, address): no path, account, node address or text of yours. The node keeps them as `diagnostics/<yyyy-mm>.jsonl` while the failure is at most 90 days old, at most 200 a day and 8 MiB in all, and sends them nowhere. `agency diagnostics` lists the last ones (`--last 50`, or `--json` for `jq`), also while the node is stopped.
- It is the owner's alone: the direct local request, or Access signed in as the owner. Another person Access lets in gets 403. `/metrics` is read only on the node's own machine, so a Prometheus scrapes it there (not through the tunnel).
- Nothing is recorded in the data directory by a command that is not `serve`. A node that cannot write its directory keeps what it has in memory and tries again.

### The decision record

A team's node keeps a lasting record of the decisions it applied to the team, so that "who decided this request, from which device, and when" has an answer after the week in which a copy of a decision is still refused. Nothing is set up: the node writes it as it applies decisions, under `audit/<org>/<team>/` in its data directory (one file for each UTC day, only appended), and only its account can read it. Read it on the node:

```sh
agency decisions --org acme --team app --since 2026-11-01T00:00:00Z
agency decisions --org acme --team app --json | jq 'select(.member == "bob")'
```

A line says when the decision was applied, its kind, the request or ticket, the member, the device that signed it, and the seat or external party it answered for. It does not say what was decided: the text and the choice are kept only if you turn that on. Set it in `config.json`, then restart the node. Both fields are optional, and a value out of range stops the node at start and says which:

```json
"audit": { "keepDays": 365, "keepText": false }
```

| Field | Meaning | Allowed | Default |
|---|---|---|---|
| `keepDays` | How long a day's lines are kept. A day older than that is no longer read, and its file is deleted whole when the node starts, once a day after that, and when the next line is written, whether or not the team gets new decisions or the node still runs it | 1 to 3650 | 365 |
| `keepText` | Whether a line also holds the decision's text and choice. Turning it off keeps no more text from then on, but does not remove the text already written | `true`, `false` | `false` |

To drop the text that `keepText` wrote earlier, delete the day files of the days it was on, in `audit/<org>/<team>/` of the node's data directory (for example `rm audit/acme/app/2026-11-*.jsonl`). The files are deleted whole, so the lines of those days, with who decided and when, go with them; the days you keep stay as they are. The node reads the files each time, so it needs no restart, and a day's file is only appended to while the day is today, so leave today's file out if the node is running.

If a line cannot be written (a full disk), the decision still stands and the log says so (`agency logs --event audit`); that line is missing from the record. The record is only on the node that runs the team: it does not hold the decisions of a team on another node.

### The log

While it runs, the node writes what it has to say to `~/.agency/logs/node.jsonl`, one JSON object on each line:

```json
{"ts":"2026-11-26T04:55:22.123Z","level":"warn","event":"runtime","message":"team acme/app: the team runtime fails: …"}
```

- `ts` is UTC. `level` is `error`, `warn`, `info`, or `debug`; the node writes `info` and the more urgent ones unless `logging.level` says otherwise.
- `event` names the part that wrote the line: `start`, `runtime`, `refused`, `access`, `usage`, `push`, `placement`, `replicas`, `requests`, or `outbox`. The `message` is a sentence about the node, never a request body, a token, or a query string.
- When the file passes `maxSizeMib`, the node closes it as `node-<UTC time>.jsonl` and starts a new one. It deletes the closed files that are older than `maxAgeDays` days, and all but the newest `maxFiles` of them, when it starts and each time it closes a file. Only the node's account can read the files.
- Run in a terminal, the node also prints each line there. When the file cannot be written, the lines go to standard error, which is `serve.log` under launchd or systemd.

`agency logs` reads the files, the closed ones too, also while the node is stopped, and prints the lines oldest first, without needing the account key:

```sh
agency logs --since 1h --level warn          # warn and error, from the last hour
agency logs --event runtime                  # one part
agency logs --json | jq 'select(.event == "push")'   # the lines as they are in the file
```

`--since` is a whole number and `s`, `m`, `h`, or `d` (`90s`, `30m`, `2h`, `1d`); `--level` keeps that level and the more urgent ones; `--event` keeps one event. A line that is not a whole line, such as the last one of a file the node was writing when it crashed, is skipped.

Set it in `config.json`, then restart the node. Every field is optional, and a value out of range stops the node at start and says which:

```json
"logging": { "level": "info", "maxSizeMib": 20, "maxAgeDays": 14, "maxFiles": 50 }
```

| Field | Meaning | Allowed | Default |
|---|---|---|---|
| `level` | The least urgent level that is written | `error`, `warn`, `info`, `debug` | `info` |
| `maxSizeMib` | The size at which the file is closed, in MiB | 1 to 1024 | 20 |
| `maxAgeDays` | How long a closed file is kept | 1 to 365 | 14 |
| `maxFiles` | How many closed files are kept | 1 to 1000 | 50 |

`serve.log` keeps what launchd or systemd catches: the lines printed when the node starts, the line of a failure that stops it, and a crash. It is small, and nothing rotates it.

## Troubleshooting

### Log lines

The node writes these to `~/.agency/logs/node.jsonl`. The table shows each as `agency: <message>`, as a terminal and `serve.log` show it; in `node.jsonl` the text after `agency: ` is the `message` of the line. `cannot listen` and the line of a failure that stops the node are in `serve.log` only.

| Line | Meaning |
|---|---|
| `Node running: <url> (listening on <address>)` and `Web client: …` | The node started. |
| `agency: cannot listen on 127.0.0.1:4400: Address already in use` | Another process holds the port; launchd or systemd tries again every 10 seconds. `lsof -nP -iTCP:4400 -sTCP:LISTEN` shows which. |
| `agency: team acme/app runs on this node (…), but the org places it at …` | The node's `url` changed. Run the `agency team-move` the line gives. If only the spelling differs (the host's case, the default port), nothing else changes; after a real rename, decisions made before it and not yet delivered are refused and must be made again. |
| `agency: team acme/app moved to …: this node takes no decision, message or agent-message notice for it any more` | The org's latest version places the team on another node than this one, after it was placed here. This node answers 409 `teamMovedAway` for it (decisions and messages made for this node must be made again, on the team's new node). If the move was a mistake, run the `agency team-move` back that the line gives on the root key's node; otherwise take the team out of `config.json`. A team the org never placed here is not refused: it only gets the line above. |
| The node does not start and says `access.<field> …` or `oidc.<field> …` | That field of the setting is wrong: fix it in `config.json`. |
| The node does not start and says `access and oidc are both set …` | Keep one of them. |
| `agency: the access appId is malformed (…)` | Fix `appId`. The rest of `access` still works; the app sign-in does not. |
| `agency: the access androidApp is malformed (…)` | Fix `androidApp`: an application id, and 1 to 8 fingerprints as Play Console writes them. The rest of `access` still works; the Android app's sign-in does not, and `/.well-known/assetlinks.json` answers 404. |
| The app's sign-in sheet shows `this node signs the app in only through the universal link of its own host; the custom scheme is off (access.allowSchemeSignIn)`, and the node answered `400` to `via=scheme` | Your host is not in the app build's associated domains, so the app asks for the custom scheme, which the node refuses by default. If you build the app yourself, put the host in the build's `AGENCY_ASSOCIATED_HOST`. Otherwise set `"allowSchemeSignIn": true` in `access`, beside `appId` (read the risk where it is described, above). |
| The desktop app's sign-in shows `this node does not sign the desktop app in; the loopback callback is off (access.allowLoopbackSignIn)`, and the node answered `400` to `via=loopback` | Set `"allowLoopbackSignIn": true` in `access` (read what it does where it is described, above). A node of an earlier release answers `400` with a text that names `via (link or scheme)`: update the node. |
| `agency: refused an Access request (no Access token)` | A request came through Cloudflare without an Access sign-in: a bypass covers more than the paths above, or Access is not in front of the host name. |
| `agency: refused an Access request (wrong audience)` | `audience` is not the application's AUD tag. |
| `agency: refused an Access request (wrong issuer)` | `teamDomain` is not your team domain. |
| `agency: refused an Access request (expired)` or `(not valid yet)` | The sign-in expired, or this machine's clock is off. |
| `agency: refused an Access request (cannot fetch the Access certs: …)`, `(unknown signing key)`, or `(the signature does not match)` | The node cannot get Access's keys from `teamDomain`, or the token was not made for this team domain. |
| `agency: team acme/app: the team runtime fails: …` | The team's runtime could not run or answered 5xx; the rest of the line says why (see the answers below). It is written once when the runtime starts failing and again only if the reason changes. |
| `agency: team acme/app: the team runtime answers again` | The runtime works again after a failure. |
| `agency: refused GET /fed/v1/…: …` | Another node's request was refused, and the line says why (for example "a read signed by bob at …, 400 seconds behind this node's clock; check the clocks"). The caller only got "not found". At most 20 such lines are written a minute, then one line says how many more were not; a refusal of a request validly signed by a member is always written. |
| `agency: push notifications are off: …` | The `push` key cannot be read. Nothing is sent. |
| `agency: a push notification was not sent: …` | APNs, or a browser's push service, did not take one (the line names the host and the status, never the message); it is tried again at each check, to that destination alone, for a day. |
| `agency: web push is off: …` | The `webPush` setting or its key file cannot be used (a host that is not a name in `extraHosts`, a `subject` that is not a `mailto:` or `https://` address, a key file other accounts can read). Nothing is sent to browsers. |
| `agency: usage of "<id>" could not be read: …; trying again in <n> minutes` | The collector of that funding source failed; the text says why (no login found, expired token, refused token, the service unavailable). The last usage file stays. The node runs `claude` to renew an expired login (see "Reading usage"); log in again in that source's configuration directory when the text says the login was refused, and the next read succeeds. `agency: usage of "<id>" is read again` follows. |
| `agency: re-reading the replicas failed: …`, `agency: checking for new requests failed: …`, or `agency: retrying the outbox failed: …` | The node could not write to its data directory (for example, the disk is full). Another node that cannot be reached is not logged: `agency status` lists what waits in the outbox, and the web client shows when the replica of a team on another node was last read. |
| `agency: team acme/app: a command the team runtime runs was not found: …` | The team runtime failed because a command it runs (such as `gh` or `node`) is not on the `PATH` of the launchd agent or the systemd unit. Check with `command -v` in your terminal, run the script of "Run it with launchd" or "Run it with systemd" again from a terminal where they work, and restart. It follows the line `the team runtime fails: … ENOENT`. |
| `agency: <message>`, and the node stops | It could not start, for example because `config.json` does not parse. launchd or systemd tries again every 10 seconds. |

### Answers from the node

The node's answers, in the browser or with `curl`, say what went wrong in their `error`:

| Answer | Meaning |
|---|---|
| `503` `cannot start the team runtime: No such file or directory` | The team's runtime command is not at the path in `config.json` (`teams[].runtime.command`). |
| `503` `the team runtime did not answer within 20 seconds` | The runtime hangs, or is too slow, or the machine is busy: every team on it fails at once for as long as it is. An agent's write (`ask`, `reply`, `close`, `talkReply`) is looked for after 2 seconds and run once more when it is not there, and the agent is told whether it was taken. |
| `503` `the team runtime did not write an agency-runtime/1 response (…): …` | The runtime failed; the end of the answer is what it wrote to stderr. Often a tool missing from the `PATH` of the launchd agent or the systemd unit. |
| `503` `the team runtime's answer is not taken: it …` | The runtime answered, and not with what was asked: a result of another shape, a view of another team or beyond the limits, or another version than agency-runtime/1. The runtime is to be mended or updated. |
| `421` `wrong host` | The page was opened at an address other than `127.0.0.1:<port>` or `localhost:<port>`. |
| `403` `the Client API is local only` | A request from another machine reached the node without Cloudflare. |
| `403` `missing or wrong write token` | The page is older than the node's last start. Reload it. |
| `403` `only the node's owner may decide` | Signed in to Access with an email other than `ownerEmail`, or through an OpenID Connect provider with a `sub` other than `ownerSubject`. |
| `403` `this sign-in is not the node's owner or a guest of it` | Signed in to Access with an email that is neither `ownerEmail`, nor a guest's, nor the address of a claim link that can still be used, or with a service token; or through an OpenID Connect provider with a `sub` that is not `ownerSubject` and an email that is not a guest's or that the token does not mark verified. |

## The team runtime

The node never reads the harness's files, except for `agency talk-check` (below), which only reads them. For each team, it runs the team's runtime command (`<scrum> runtime`, with `SCRUM_STATE_DIR` set to the team's state directory) and talks to it in agency-runtime/1; see [protocol.md](protocol.md#agency-runtime1).
Set up the harness by its own instructions. What the node needs from it:

- A command that answers agency-runtime/1: `describe`, `view`, and `decide`, and `tokenUsage` for the costs screen. Each call must answer within 20 seconds.
- The team's state directory, the same one as `team-add --state-dir`.
- Every tool the runtime calls (for the scrum harness `node` and `gh`), on the `PATH` written into the launchd agent or the systemd unit. A command that is not there stops the runtime, and the node's log says so.
- Requests for you leave `to` out or set it to `owner`. In an org where you are the only member, every request is yours. A participant waiting on you has `waitingOn` set to `{ "kind": "person", "person": "owner" }`.

While it runs, the node asks the runtime for the team's view every 30 seconds and each time a page reads the team, so `view` should be cheap.

### Teams the org places on the node

The node serves the teams that the org's definition places on its `url`, and stops serving a team the definition moves away or removes, at the next version it takes, with no restart. Nothing the team stored is deleted, so a team placed back finds it. `team-add` puts a team's own entry in `teams` of `config.json`; a team the definition places on the node with no such entry runs with `runtime`, one command for every team:

```json
"runtime": {
  "command": ["/usr/local/bin/scrum", "runtime"],
  "env": { "SCRUM_STATE_DIR": "/srv/teams/{org}/{team}" }
}
```

`{org}` and `{team}`, as a whole argument or a whole part between `/`, become the team's ids, so each team has a state directory of its own; set the directory up with `scrum init` before the team is placed on the node.

When the org names the kind of runtime this node runs (`nodes[].runtime` in the definition of the org `homeOrg` names), give each kind its command in `runtimes`, written as `runtime` is; the named one runs the teams in place of `runtime`:

```json
"runtimes": {
  "scrum-harness": {
    "command": ["/usr/local/bin/scrum", "runtime"],
    "env": { "SCRUM_STATE_DIR": "/srv/teams/{org}/{team}" }
  }
}
```

A name the org gives with no command in `runtimes` runs no team with another command in its place: the teams are not served until you add it, and `agency status` says so. A team's entry in `teams` runs it in place of `runtime`, and gives its `delivery`. The definition says the team's owner, its participants and who may write to its agents; for a team whose owner it names, those of the entry are not read. A team the definition places here is not served while it names no owner and `config.json` has no entry for it, while `config.json` has no command to run it (no `runtime`, or no command in `runtimes` for the runtime the home org names), or, when an agent's key added it, until a version the root signs has it. A node that does not keep the org's versions back to one a person signed (`agency audit` lists a version not kept) runs none of its teams, its own entries in `teams` included, until the missing version is back or a version the root signs has them. `agency status` and the node's log name each one, with why.

To write to the team's agents from the app, see [Talking to a team's agents](talk.md): which device can write, and how to turn it on for a team and off again.

### Agents' tools: `agency mcp`

An agent of a team on this node can ask you things, read your answers, and answer your messages through Agency itself, with `agency mcp`, an MCP server over stdio. The harness writes it into each agent's MCP configuration, with that agent's own name:

```json
{ "mcpServers": { "agency": { "command": "agency", "args": ["mcp", "--org", "acme", "--team", "app", "--as", "backend"] } } }
```

- **The tools.**
  - `ask_owner`: a question or a proposal to you, or to the person that `to` names, with an explanation of what you need to decide it (the tool's description says how an agent writes one).
  - `page_guide`: the short guide it reads before it makes a request's main body a page of its own ([request-page-guide.md](request-page-guide.md)).
  - `page_template`: a whole working page to start from, with the request's options in it, which the agent edits rather than writes from nothing.

  A runtime that takes MCP skills (Claude Code 2.1.331 and later) is also offered the `request-page` skill: the same guide, how to go from `page_template` to a request, and two whole example pages. When `ask_owner` finds a page that breaks a rule (a link, a colour of its own, an option with no place, a button that looks as if it decided), it sends nothing and tells the agent each problem, where it is and how to fix it.
  - `my_requests`: its requests, with your answers in their threads, and your messages to it.
  - `reply`: a reply in the thread of its own request.
  - `close_request`: closes its own request once it has acted on your answer, with a note of what it did.
  - `directory`: whom to ask about what.
  - `talk_reply`: an answer to your message.
  - `funding_forecast`: only for the agent whose `args` end with `"--reads-numbers"`, which is the one that reviews how the org is doing: where each funding source of this node is going and how many sessions fit until its reset (the same as `agency funding forecast`). It tells what you pay, so give the flag to that agent alone. This is an offer and not a protection: every process of this machine reaches the node over loopback as you, so any local agent can call `GET /api/funding/forecast` itself, flag or no flag; the flag only decides which agent is shown the tool.
  - `org_progress`: with `funding_forecast`, for the same agent: how the org is doing over the last days (the pull requests merged, the issues closed and your requests, the releases, each member's time and cost, the utilization and the cost per feature, the funding, and each team's plan beside the measured split and this week's spend), as `agency progress` prints it, with the data after the table. The same offer-and-not-protection limit holds, and the server refuses to start toward a node that is too old to have it.

  A request it files is in your inbox on the web and on the phone like any other.
- **The harness.** The node makes the writes through the team's runtime, which must list `ask`, `reply` and `talkReply` in `describe`. Until it does, the tools say the harness does not take them yet.
- **This machine only.** It calls the node over loopback, where every process of this machine is you, the node's owner. On a node behind Access or another sign-in, a process of this machine still writes nothing as you: it can act as an agent through these tools, and never as the owner. So `--as` names the agent and is not a password. The node keeps agents apart from each other's requests and messages, but it does not keep a process of this machine away from your own routes. Run here only agents you would let act as you.
- **Not over loopback where local clients are refused.** A node with `"localClients": false` (see above) refuses `agency mcp` over loopback: give each agent a key of its own instead (next section).
- The node must be running, and of a release that lists `agentTools`.

### An agent with a key of its own

An agent key lets one agent use its own tools without being you: on a machine that other accounts log in to (a node with `"localClients": false`), or on another machine than the node's. The key acts for that one agent of that one team, never as you, and only until you revoke it or it expires.

1. **Where the agent runs**, as the account it runs as:

   ```sh
   agency agent-key new --org acme --team app --as backend
   ```

   It writes the private key to `~/.config/agency/agent-keys/acme-app-backend.key` (only that account can read it) and prints the public key and the command to grant it. It refuses to write the key inside a git work tree: agents work in work trees, and a key there is one `git add` away from a repository.
2. **On the node that runs the team**, you grant it:

   ```sh
   agency agent-key add --org acme --team app --as backend --key <the public key>
   ```

   It lasts 90 days unless you give `--days` (365 at most). A name the team's `people` maps to an agent of the org's definition is granted like any other (the owner writes to that agent through `people`); a name it maps to a member of the org, to an id the definition no longer has, or, when this node holds no definition of the org, to any id, is refused: a key is never a person.

   Give `--from` with the address the agent's machine calls from (`203.0.113.7`) or its network (`203.0.113.0/24`), once for each, and the key works from there only: a copy of the file used anywhere else is refused. Without `--from` it works from anywhere. `agency agent-key list` shows the address each key was last used from, which is the one to give.
3. **The agent's MCP configuration** names the key, and the node's URL when the agent is on another machine:

   ```json
   { "mcpServers": { "agency": { "command": "agency", "args": ["mcp", "--org", "acme", "--team", "app", "--as", "backend", "--key", "/home/backend/.config/agency/agent-keys/acme-app-backend.key", "--node", "https://work.example.com"] } } }
   ```

   Without `--node` it calls the node of its data directory on this machine. `--node` is the URL the node is configured with (its `url`): each call is signed for that node only. The server reads the key file as ssh reads a private key: a regular file, not a link, that is yours and that only you can read and write, with no extended ACL, in a directory that is yours and that the group and others cannot write. It also refuses one inside a git work tree. When it starts, it makes one call, and stops with the reason when the node refuses it. `--reads-numbers` is not given with a key.

- **What it can do.** The tools above but `funding_forecast` and `org_progress`, for that agent only. A request it files shows in your inbox with a mark that it came with a key, and a mark that the key was revoked once you revoke it.
- **Seeing and stopping it.** `agency agent-key list` shows each key's agent, state, expiry, and when and from which address it was last used. `agency agent-key revoke <fingerprint>` stops it at its next call, with no restart. Its agent messages that still wait are not delivered after that. Taking the agent out of the org does not stop its key (the key is for a runtime name, which the org's ids do not reach): revoke the key when the agent's work ends. It does stop the messages that wait for the agent, or that it wrote, when the team's `people` map its name to the id the org no longer has.
- **Revoke it when the agent's work ends.** A key holds for whoever has its file, whatever session it was made for.
- **What it does not keep apart.** The processes of one operating system account can read each other's key files. Agents that must be kept apart from each other run as accounts of their own.

### Before messages to a team's agents are turned on

`agency talk-check --org acme --team app`, on the team's node and then on your home node, runs the checks to make before the first message to the team's agents, and changes nothing. Each line says `passed`, `FAILED` with what to do, `not here` with where it can be checked, or `by hand` for a step no program can make for you. The command fails when any check fails.

- **The team's `talk`:** the org's setting, or hardware keys only when it sets none. A `talk` in `config.json` is not read, and the line says so. A `by hand` line says how to stop messages to the team at once. Try that once before the first real message.
- **By hand, on the live machines:**
  - restart every member's session after `scrum install`;
  - one round from the phone (the frame in the agent's session, and the reply back);
  - a reply holding a made-up token-shaped string, shown as held;
  - a message from a browser, shown as not delivered with the custody reason;
  - a message to an agent that is away, shown as expired after an hour.
- **The root key:** in the keychain, asking for your presence, and not this node's account key. This is checked on the root's node. And **your phone**, added as a `hardware` device, with its pairing code to compare on the phone. The check lists each device you have with where its key is kept; a device added before devices said so states none and counts as a file key, and the check names it and says to add it again from the app, which states it. A node that listens on a loopback address and gives a loopback `url` is reached from its own machine only, and no phone can reach it: the check then names the app on this machine, with a key the hardware keeps, in place of the phone.
- **The harness, as this node finds it itself:**
  - the paths come from the team's `SCRUM_STATE_DIR` (or `~/.claude/scrum`) and `SCRUM_RUNTIME_SOCKET`; a team that names no socket has the one the harness chose, in a private directory it makes and may move, so the runtime's own answer is the place (its `socket` and `socketDir`, which must be absolute, the socket in that directory), and the owner and mode of both are checked like every other path (the directory 0700, the socket 0600, this user's); a team that names a socket keeps the node's expectation, and a runtime that says another fails;
  - `runtime.talk` is read from its `config.json`;
  - both are compared with what the team's runtime answers (`talkSettings`), so a runtime that answers for another team fails;
  - a harness too old to answer `talkSettings` fails, and the lines of its `config.json` say `not here` until it answers, since nothing confirms it reads the file as written here.
  
  The pins must be this node's trusted root key and the team's owner, org and team, with `custody` left at `["hardware"]`.
- **The guard:** in each Claude Code `settings.json` the harness installs into (the `settings.json` of the team's `CLAUDE_CONFIG_DIR` in its runtime environment, which is the directory its members run under; else `SCRUM_SETTINGS`; else its `claudeConfigDirs`). The place never comes from what the runtime answers, and a failure names the file it looked at, the harness's PreToolUse hook names `Edit`, `Write`, `MultiEdit` and `NotebookEdit`.
- **The harness's package:** where it checks every message. Every file and directory in it is this user's and not writable by the group or others. On a machine whose umask is 002, a fresh clone fails this until you `chmod -R go-w` it. A link out of the package is followed, and a directory it leads to is walked too.
- **The directories above** the harness's package, its state directory and this node's data directory, up to `/`, both on the path as configured and on the one its links resolve to: each is yours or root's, and none is writable by the group or others unless it has the sticky bit (as `/tmp` does), since whoever can write one can put another directory in its place.
- **Permissions:** this node's data directory, the harness's state directory, `talk/` and the socket's directory are 0700, and `config.json` and the socket are 0600 (or stricter: only a bit for the group or others fails), each this user's. A link is followed and its target judged. A `talk/` not made yet, or a socket while no runtime server runs, is said rather than failed.
- **Versions:** this node's release, and every other node of the org's as this node last read it (`agency sync`), with whether each lists `agentMessages`.
