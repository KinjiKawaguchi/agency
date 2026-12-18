# Releasing

The node is released as versions of the whole repository: the node, the protocol it speaks, and the web client it embeds go out together under one number. Releases are made from the Conventional Commits titles of the merged pull requests, by [release-please](https://github.com/googleapis/release-please). Nobody edits a version or `CHANGELOG.md` by hand.

## The version number

Versions are `0.MINOR.PATCH` until the first 1.0. How the number moves, from the titles since the last release:

| Titles since the last release | Next version |
|---|---|
| a `feat`, or a breaking change (`feat!:`, `fix!:`, or a `BREAKING CHANGE:` footer) | the minor number goes up (0.2.0 to 0.3.0) |
| only `fix` and `perf` | the patch number goes up (0.2.0 to 0.2.1) |
| only `docs`, `test`, `chore`, `ci`, `build`, `style`, `refactor` | no release is proposed |

A `refactor` is listed in the changelog, but it does not call for a release by itself. Before 1.0, a breaking change raises the minor number, as a new feature does, so read the changelog before updating across a minor number. What counts as breaking at each boundary (nodes, the Client API, the team runtime, the apps) is the subject of the compatibility policy ([compatibility.md](compatibility.md)), and the release numbering follows it.

## Pull request titles

A pull request's title is the commit title of its squash merge, so release-please reads it. CI checks it (a step of `pr-result` in `pr.yml`, which runs again when the title is edited):

- The title is `<type>(<scope>)!: <description>`: a type from the table above or `revert` (the repository's reverts use it; it has no changelog section), an optional scope, an optional `!`, and a description. A title that GitHub's revert button writes, `Revert "<such a title>"`, is accepted.
- It is at most 70 characters (characters, not bytes). A bot's title, such as a dependency update, is not held to the length. A title that is too long is shortened with `gh pr edit <number> --title "..."`; no commit is needed.
- A breaking change, which is a `!` in the title or a `BREAKING CHANGE:` footer in the body, says which boundary it breaks, in a body line of its own:

```text
BREAKING CHANGE: client API: the desk answer no longer has a `pending` field
```

  The boundary is one of `federation`, `signed text`, `team runtime`, `client API` (the contracts of [compatibility.md](compatibility.md)) or `data` (the files a node keeps). release-please copies the line into the changelog, so a reader of the changelog sees what to check before updating.

## How a release is made

1. Merge pull requests as usual. The pull request title is the commit title (a squash merge), so it must follow Conventional Commits.
2. release-please keeps one open pull request for the node, **chore: release X.Y.Z**, that raises the version in `Cargo.toml`, and in the web client's `package.json` and `package-lock.json`, and adds the new section of `CHANGELOG.md`. A second job of the same workflow adds a commit that brings the workspace crates' versions in `Cargo.lock` up to date (release-please cannot do that itself). The pull request updates itself after each merge to `main`.
3. To release, merge that pull request. release-please then tags `vX.Y.Z` (`force-tag-creation`) and makes the GitHub Release as a **draft**, with the changelog section as its notes: the tag and the `CHANGELOG.md` section are public at once, and the release page, with its files, is seen only by people who can write to the repository until step 4 has attached every file and published it. The pull request is opened and updated by release-please with the workflow's own token. The runs that its pushes start (the `pull_request` event, by `github-actions[bot]`) are held for approval (`action_required`, with no jobs, so they cost nothing and report no checks). They are **not** approved on each update: release-please rewrites the branch once for each merge into `main`, and approving each of those runs made about 45 full runs a day of code that is `main` plus version strings and a changelog. When you are about to release, start the checks by hand, from `main`: `gh workflow run release-please.yml --ref main` (or Run workflow in the Actions tab). The `checks` job of that run approves the held `pr.yml` run of the newest commit of each open release pull request of this repository (it reads the pull requests from the API, so it works when release-please changed nothing; it uses the workflow's own token, which may approve a run, with no secret and no other scope than `actions: write` and `contents: read`). A run for a push to `main` approves nothing, and a run of this workflow by hand from another branch does nothing. A dispatch waits behind the run of a push in the `release-please` group, so the lock file's commit is on the branch by then; if a push to `main` replaces the waiting dispatch, start it again, and start it again after any later push to `main`, which makes a new head whose runs are held (a run is approved only for the commit the branch has when the job reads it). Running `pr.yml` on the branch by `workflow_dispatch` does not do it: its checks are on the commit but are not the pull request's, and the ruleset's required check counts only the pull request's own, so the pull request stays blocked with its `pr-result` green. The required check is `pr-result`, the result of `pr.yml` (`main.yml` runs on no pull request). The job approves only a run of `pr.yml`, of the `pull_request` event, from this repository, on the branch of a release pull request, for its newest commit (a fork's pull request is never listed). Wait for them, and merge the pull request after a reviewer's go, as any pull request (the reviewer sets the `merge-ready` label). Only `pr.yml` is approved: the other workflows of the pull request (`criteria`, `pr-changes`, `sbom`, the release dry runs) stay held and are not required; to run them as well, approve them (`gh api -X POST repos/<owner>/<repo>/actions/runs/<run id>/approve`).
4. The `release` workflow builds the node for Linux (x86_64 and arm64) and for macOS (Apple silicon, on a hosted runner) from the tag and attaches each tarball and Debian package, with their `.sha256` files, to the release, with the SBOMs and the signed `SHA256SUMS` (see "What a release holds"), and then publishes the release (the `publish` job, `scripts/release/publish.sh`: it publishes only when every file that a release holds is attached, and names the missing ones otherwise; it refuses a release that holds a file a release does not, a half-uploaded one included, and it never takes the Latest mark from a newer node release). A published release is given no file afterwards, which is what lets the owner keep immutable releases on (see "Immutable releases"). Every release workflow (`release.yml`, `release-android.yml`, and the SBOMs of `release-sbom.yml`) first names the commit it builds, once, with `release-resolve-ref.yml` (`scripts/release/resolve-ref.sh`): it checks out `refs/tags/<tag>`, which is the tag and not a branch of the same name, requires that commit to be on `main`, and passes it on, so the jobs that build, start and sign check out that commit and no other. `scripts/ci/check-release-workflow.sh` fails a change that checks out a ref made from the tag again. A checkout of a commit has no tags, and the Debian package of a release takes its version from the tag at `HEAD`, so the Linux job fetches the tag by its full name before it packs, and checks that it names the commit it built; the same script fails a change that packs before the fetch. Before any of this, the job `unattached` stops a run with a tag that is not from `main`, or for a release that is already published: a published release is given no file. Runs for one tag never run at once (the concurrency group is the tag alone, since `github.workflow` is the caller's name in a called workflow), and the `attach` job (`scripts/release/attach.sh`) uploads to the release by its id, reads it again before each file, refuses a tag that has more than one release, and refuses a directory that holds a file a release does not hold. `publish.sh` refuses the same extra files and makes the release the latest only by GitHub's own rule (`make_latest=legacy`), so that publishing an older release again does not take the place of a newer one.
5. The macOS build is made by the same workflow, on a hosted Apple silicon runner (step 4): nothing is built on a Mac, and no file is attached by hand.
6. Check the release as someone who downloads it would, with the commands of "Checking a release" below: the signature of `SHA256SUMS` and the sums of the files. The signature is made by the workflow's identity, `release.yml` at `refs/heads/main` (release-please runs on `main` and calls it), and the expression that names it ends there so that a signature made from any other ref never verifies. The first release is the first time this is run for real: if `cosign verify-blob` refuses the real signature, read the identity in the certificate (`cosign verify-blob` says what it found), correct the expression here, and say so in the release notes.

The macOS binary of a release is signed with the team's Developer ID certificate and notarized by Apple (the `macos-signed` job of `release.yml`, "Signing and notarizing the macOS build" below), and it is in `SHA256SUMS`, which is signed with Sigstore. Until the environment `macos-signing` has its secrets, the job leaves the binary unsigned and says so in its summary, and that release's `agency` is not signed or notarized: a browser download is quarantined by macOS and will not open until `xattr -d com.apple.quarantine agency` (`gh release download` and `curl` do not quarantine), and the keychain asks again after each update (`scripts/sign-macos.sh` signs a binary with the certificate of the machine it runs on, and `scripts/deploy-macos.sh` calls it: docs/install.md, "Run it with launchd" and the root keys in the keychain).

7. Look at the weight of the web client. In `web/`, `npm run build` prints what each chunk weighs. Every limit in `web/budget/` is a ceiling with room in it (the first script's `initialJsGzip`, its style's `initialCssGzip`, each screen's `chunks/<name>.json` and `loadDefaultGzip`, and all the script's `totalJsGzip`): a feature never moves one, so this is where they are reviewed. When the build notes a ceiling (less than 1 kB of room left; for `totalJsGzip`, past 90% of it), raise it in a pull request of its own that says what grew since the ceiling was set, and set the new number as `ceilingOf(size, growth)` in `web/src/perf/budget.ts` does: the size now plus room for as much growth again, at least 2 kB (30 kB for the first script), rounded up to 100 B. A jump larger than the room still fails the build, which is what the ceilings are for. A pull request also adds at most an allowance to the first script and to what each screen loads (`growthInitialJsGzip.json`, `growthLoadGzip.json`, read from the base, so a pull request cannot raise its own), which the `web` area checks against the base of the merge; a feature that needs more says so in a pull request of its own.
8. Keep what the release wrote. The release flow does it: once the tag exists, the `snapshot` job of `release-please.yml` runs `release-snapshot.yml`, which runs `scripts/release/snapshot-data.sh vX.Y.Z` (see "Keeping what the release wrote" below) and opens `test: keep the data of vX.Y.Z` with the `fix-main` label. Until the newest tag has its `testdata/releases/vX.Y.Z/`, the `release-snapshot` job of `repo.yml`, which `main.yml` calls, fails on every push to `main`, so a skipped step shows (it blocks no release), and while `main` is red the merge daemon takes only `fix-main` pull requests, which is why the flow opens it with that label. The `pull_request` run of `pr.yml` that the workflow's own token starts on a pull request it opens is held for approval (`action_required`, no jobs), as for the release pull request in step 3, so a job of its own, `checks`, approves the held run for the branch's head (it has `actions: write` and `contents: read` and no checkout, so the job that writes the branch never approves a run and this one runs none of its code). That run's `pr-result` is the pull request's own, which is the one the ruleset counts; a run of `pr.yml` dispatched on the branch is not, so the flow dispatches none. If no checks appear (the job says so), close the pull request and reopen it (`gh pr close` and `gh pr reopen`). Wait for the checks, and merge it after a reviewer's go. If the job failed, or for a tag it did not run for, run `release-snapshot` by hand from the Actions tab with the tag, or make the pull request yourself as "Keeping what the release wrote" says, with the label.

### Building a release's files again

When the `release` workflow fails for a tag, the release is there as a draft, with no files or some of them, and unpublished. Fix the cause on `main` in a pull request, as any change, and once it has merged, build the files of the same tag again with the `release` workflow run by hand from `main`:

```sh
gh workflow run release.yml --ref main -f tag=vX.Y.Z
```

The run builds the commit of the tag (release-resolve-ref.yml, as for release-please's call, so the tag's commit must be on `main`) with the workflow as it is on `main`, attaches the files and the signed `SHA256SUMS`, and the release keeps its number and its notes. Before it builds, it refuses a tag that is not a node release's (`vX.Y.Z`: the other apps' tags have builds of their own), a run from another branch, since the signature names `release.yml` at `refs/heads/main` and a run from `main`, by hand or called by release-please, carries that same identity, a release that is already published, and a release it cannot look up. Before it attaches, `scripts/release/attach.sh` refuses a tag with no release or more than one (read on every page of the list of releases), a set of files that lacks a file of the release or holds one more, and a release that is no longer a draft, which it reads again before each file: a published release is given no file, so nothing replaces what someone may already have downloaded and checked. The release is a draft that nobody has downloaded from, so a run that attached only part of the files replaces them when it is run again (`scripts/release/attach.sh` deletes a file of the same name and uploads it again), and publishes the release when all of them are there. Then check the release (step 6). The scripts the run uses are the tag's, so a cause in a script is fixed in the workflow, or with a new release.

This is how 0.8.0 kept its number when its Linux builds failed: the checkout of the tag's commit had no tag for the Debian package to read its version from.

### Immutable releases

The repository has GitHub's immutable releases on, from the release after v0.10.0: v0.10.0 and the releases before it were published earlier and are not locked, and a release published from then on is. What a published immutable release locks:

- Its files: none can be changed, replaced or deleted, and none can be added.
- Its tag: it stays on the commit it names, and it cannot be deleted while the release exists. If the release is deleted the tag can be deleted too, but that tag name cannot be used again.
- Its notes and title stay editable; GitHub also makes an attestation for the release (the tag, the commit and the files).

The draft flow of steps 3 and 4 is what makes this safe: every file is attached to the draft, and the `publish` job publishes only when all of them are there, so a release is never locked with a file missing. A release that turns out wrong once it is published (a file that does not build, a wrong signature) is not repaired in place: it is fixed on `main` and released again under a new number, and the notes of the old one say which to use. "Building a release's files again" is for a draft only. Nothing that the release flow does touches a published release, so the flow needs no change for this setting.

## Keeping what the release wrote

Upgrades are forward-only, so every later build must read the data an earlier release wrote ([compatibility.md](compatibility.md), "Checks in CI"). After a release is tagged, on any machine with the repository and Rust, keep its data:

```sh
git fetch --tags
scripts/release/snapshot-data.sh vX.Y.Z
```

The script copies the tag's `testdata/client/` (what its node answered to a client) to `testdata/releases/vX.Y.Z/client/`, and then builds the tag in a temporary worktree and runs two nodes of that build through a fixed sequence: alice makes the org `acme` and the team `app`, adds a device and serves; bob joins and reads alice's team once; alice answers the team's one request. It writes the two data directories to `testdata/releases/vX.Y.Z/data/alice` and `.../bob`, without their logs and without local paths. The keys in them are test keys of an org that exists nowhere else, made by that run: the script runs its own throwaway nodes and never copies the data directory of a node that is really used, and what is checked in must stay so. The org's root key is kept outside a data directory and is not written. Commit the directory in a pull request of its own (`test: keep the data of vX.Y.Z`, with the `fix-main` label; `scripts/release/open-snapshot-pr.sh vX.Y.Z` does the branch, the push and the pull request, as the release flow does).

A skipped snapshot does not go unnoticed: the `release-snapshot` job of `repo.yml`, which `main.yml` calls after each push to `main` (`scripts/ci/check-release-snapshot.sh`) fails on every push to `main` while the newest `vX.Y.Z` tag has no `testdata/releases/vX.Y.Z/data` or `client`. It runs on pushes to `main` only, never on a pull request or in the merge queue, so it fails no pull request's checks, and it passes again when the snapshot's pull request merges. It still holds the queue: while `main` is red, the merge daemon takes only pull requests labelled `fix-main`, which is why the snapshot's pull request carries that label (step 8).

`crates/agency-node/tests/earlier_releases.rs` starts today's node on a copy of every kept data directory and reads everything in it, and the web client's, the Apple apps' and the desktop app's tests decode every kept answer (`web/src/api/earlierReleases.test.ts`, `EarlierReleasesTests` in `apple/AgencyKit`, `earlier_releases.rs` in `desktop/crates/desktop-client/tests`), so the pull request's checks say whether the new release still reads what the old one wrote and answered. A file kept for a release that a test has no reader for fails it: name the file in the test. Each release adds its snapshot and drops the one of the minor release three back, so `testdata/releases/` holds the release just made and the two minor releases before it, which is as far as the 90-day overlaps of the policy reach (for 0.5.0: 0.5, 0.4 and 0.3; the snapshot of 0.2 is removed in the same pull request). The flow does it: `scripts/release/open-snapshot-pr.sh` runs `scripts/release/drop-old-snapshots.sh`, which removes every directory of a minor release older than the newest three that have one (the directories of a kept minor release's patch releases stay), and the pull request that keeps the data of the release holds the removals; a test of the flow (`scripts/test/open-snapshot-pr.sh`) fails when the drop is left out or takes one directory too many. A drop is a removal under `testdata/releases/`, which `scripts/check-vectors-append-only.sh` refuses, with one exception: it takes without a word the removal of every file of the oldest `vX.Y.Z` directory (and of each older one), as long as at least three such directories are left, which is what this paragraph asks of each release. A removal of any other kind (part of a directory, a directory that is not the oldest, a drop that would leave fewer than three) is refused unless each removed file is named in `testdata/vectors-changed.txt` as `<path>: <reason>`.

## Tags: one artifact, one prefix

The repository makes more than one artifact. The node is its main one, and its tags are plain: `vX.Y.Z`. A release is never tagged again once it exists. Every other artifact has a component prefix, so that tags of different artifacts never look alike:

| Artifact | Tag | Where its version is kept | Its changelog |
|---|---|---|---|
| The node, with the protocol and the web client | `vX.Y.Z` | `Cargo.toml`, the web client's `package.json` and `package-lock.json` | `CHANGELOG.md` |
| The Apple apps: iPhone and Mac, one version | `apple-vX.Y.Z` | `MARKETING_VERSION` in `apple/project.yml` | `apple/CHANGELOG.md` |
| The Android app | `android-vX.Y.Z` | `android/version.txt` | `android/CHANGELOG.md` |
| The desktop app for Windows and Linux | `desktop-vX.Y.Z` | `[workspace.package] version` in `desktop/Cargo.toml` (and the workspace crates' entries in `desktop/Cargo.lock`) | `desktop/CHANGELOG.md` |

The `scrum-harness` repository has one artifact, so its tags are plain `vX.Y.Z`.

Each artifact is versioned from the commits that touch its own files. A commit that touches the node and the Apple apps (a change to a type that both use, for example) is in both changelogs. The `apple/`, `android/` and `desktop/` folders are left out of the node's releases, so a change to the apps alone does not call for a node release. So are the folders that describe or check rather than ship: `.github/`, `scripts/ci/`, `scripts/test/`, `spec/` and `docs/` (release-please leaves out folders, not single files). An app's change that also touches those is in the app's notes only; one that also changes the web client is in the node's notes too, since the node serves the web client. A node change always touches its code, so leaving `docs/` out drops no node change from the notes.

## The Apple apps

The iPhone app and the Mac app have the same name and bundle ID (one App Store Connect record) and one version: `MARKETING_VERSION` is shared by the iPhone app, the Mac app, and the widgets in `apple/project.yml`. A fix for one platform alone is the same version with a higher build number of that platform, not a version of its own.

release-please keeps a second pull request open, **chore: release apple X.Y.Z**, that raises `MARKETING_VERSION` in `apple/project.yml` (the version the App Store shows) and adds the section of `apple/CHANGELOG.md`. The numbers move as for the node, from the titles of the commits that touch `apple/`. Merging it tags `apple-vX.Y.Z` and makes a GitHub Release with the changelog as its notes. The apps are delivered through TestFlight, so that release has no files.

The build number stays the UTC time of the upload (`apple/scripts/testflight.sh`), so it rises with each upload of any version. To send a release to TestFlight, check out its tag and run the script:

```sh
git fetch --tags
git checkout apple-vX.Y.Z
apple/scripts/testflight.sh
```

Each build says which source it was made from, in its `Info.plist`: `AgencyBuildCommit` (the commit) and `AgencyBuildDescribe` (`git describe` against the `apple-v` tags, such as `apple-v0.2.0-0-g1a2b3c4d5e6f` for the tag itself, or `apple-v0.2.0-3-g…` for a build three commits after it; `-dirty` when the working tree had uncommitted changes). The script also appends a line to `apple/uploads.log` (not committed) for every upload that succeeded: the time, the build number, the platform (`ios` or `macos`: the two apps have the same version, so this tells their builds apart), the version, the commit, and the describe. A build run from Xcode says `unknown`.

The Apple release is made with Xcode 27, the newest 27.x the machine holds, which builds with the iOS 27 and macOS 27 SDKs: from April 2027 App Store Connect takes only builds made with the iOS 27 SDK or later (agency#248). The deployment targets stay iOS 17.4 and macOS 14.4, so the release reaches the same devices. `testflight.sh` uses the Xcode that is selected, so on a Mac check `xcodebuild -version` before it runs; a built app says what it was made with in its `Info.plist` (`DTXcode`, `DTSDKName`). The nightly jobs `build-xcode-27`, `launch-xcode-27` and `optimized-xcode-27` build, start and test the apps with that Xcode, so a release does not meet their warnings first ([ci-workflows.md](ci-workflows.md)).

## The Android and desktop apps

The Android app and the desktop app have a release pull request each, **chore: release android X.Y.Z** and **chore: release desktop X.Y.Z**, kept open as the Apple one is: the numbers move from the titles of the commits that touch `android/` or `desktop/`, and the pull request raises the version (`android/version.txt`, a file that holds only the version, and `desktop/Cargo.toml`) and adds the section of the app's `CHANGELOG.md`. The `cargo-lock` job of `release-please.yml` also brings the workspace crates' versions in `desktop/Cargo.lock` up to date on the desktop pull request, so that a build with `--locked` works at the tag. Their checks are started by the `checks` job of `release-please.yml` when it is started by hand, as the node's are (step 3 of "How a release is made").

Merging one of them tags `android-vX.Y.Z` or `desktop-vX.Y.Z` and makes the GitHub Release as a **draft**: the tag exists (`force-tag-creation`), and the release page, with the changelog as its notes, is seen only by people who can write to the repository. The tag and the section of `CHANGELOG.md` are public as soon as the release pull request is merged; only the release page, and any file on it, waits until the owner publishes the draft on the Releases page. The Android and desktop builds are described next.

### The Android build

`release-android.yml` builds the Android release from the tag. A tag made with the workflow's own token starts no workflow, so `release-please.yml` calls it (the `android-builds` job) when the Android release pull request is merged. It can also be run by hand from the Actions tab (with a tag, to build that release again and sign it; with none, for the build of the commit it is run on, unsigned), and a pull request that changes the workflow or `android/release/` runs it up to the signing. It has three jobs:

1. **build**: installs the NDK and the Rust targets, builds the release APK and AAB (`:app:assembleRelease :app:bundleRelease`; R8 and resource shrinking on, signed with the debug key until the owner decides on upload and Play signing), and checks that the native libraries are aligned to 16 KB (`android/release/check-alignment.sh`: the ZIP offsets with `zipalign -P 16` and the segments of each library with `readelf`). R8's messages are listed in the run's summary and are not suppressed: read them before trusting a release. The files wait as an `unverified-*` artifact that is kept for one day and is not a release.
2. **gate**: installs the release APK on an emulator with 16 KB pages (the hosted runner's KVM) and starts it cold twice with no pairing and no network (`android/release/emulator-gate.sh`). The gate waits a minute after the boot for the system's own start-up work. Before each start the app is force-stopped and must have no process; after it the app must have a process that is not the last start's and that the log shows being started once, as the pid it runs under (a restart in the middle of a start fails), with its activity in front and its text on the screen after 20 seconds, and the log must hold no crash, no ANR and no native fault of the app (a fault of another process, such as the emulator's launcher, is kept in `logs/other-faults-N.log` and shown, and still fails the gate if it takes the app down). The start must report as started and not as warm or hot (`am` may say `UNKNOWN` when it could not time the launch; the process before and after is the proof of a cold start then). Every log, screen dump and screenshot of a start is collected before any check reads it, and a log or dump that could not be collected fails the gate. The logs and the screens of the starts are kept for 14 days.
3. **sign**: needs the gate. For a tag it writes `SHA256SUMS` over the APK and the AAB and signs it with Sigstore, as the node's is (`SHA256SUMS.sigstore.json`). The result is the workflow artifact `agency-android-<version>` (for a build that is not of a tag, `agency-android-<version>-<short commit>`, with no checksums), kept for 30 days.

Nothing of it is attached to a GitHub Release, and `scripts/ci/check-release-workflow.sh` fails a change that makes the workflow do so, or that lets it sign before the gate has run. To check a download of the artifact, use the commands of "Checking a release" with the identity `release-android.yml@refs/heads/main` (and the two `--certificate-github-workflow-*` flags).

The gate script and the alignment check are tested against stand-ins for `adb` and the ELF tools in the `linux-packaging-scripts` job (`android/release/test/run.sh`): each way a start can fail has a case, so removing the line that looks for it fails there.


### Publishing to the internal test track

`android-play-internal.yml` puts the AAB of an Android release on the internal testing track of Google Play. Whether Play is used, and when, is the owner's decision, so it only runs by hand: from the Actions tab, on `main`, with the id of the `release-android` run of a release tag (the run's artifact is kept for 30 days) and the status of the release (`completed`; `draft` for an app that Play has not released yet, where Play accepts nothing else).

1. **verify** (no secret, no Environment): takes only a run of this repository's `main` of `release-please.yml` or `release-android.yml`, started by a push or by hand (`android/release/check-run.sh`), downloads the run's artifact and checks the Sigstore signature of `SHA256SUMS` against the identity `release-android.yml@refs/heads/main` and this repository and `refs/heads/main` as the run the certificate was made for, then the sums of the files, and passes on only the AAB that the signed `SHA256SUMS` lists (`android/release/pick-aab.sh`; an AAB added to the artifact is refused). A build of a branch or of a pull request has no such signature and stops here.
2. **publish** (the Environment `play-internal`, which waits for the owner's approval): checks that the owner's settings are all there (`android/release/check-play-setup.sh` names the missing ones and stops), signs the AAB with the upload key (`android/release/sign-upload.sh`: the debug signature of the build is taken off, and the SHA-256 fingerprint of the upload certificate goes to the run summary, to compare with the one in Play Console), gets a short-lived token from Google with the workflow's own identity, and publishes (`android/release/play-publish.sh`: the Play Developer API's edit is opened, the bundle uploaded, the `internal` track set to its version code, the edit validated and committed; an edit that fails before the commit is deleted).

No key file is kept: the token comes from workload identity federation (`google-github-actions/auth`, the Play scope only, no credentials file written), and the upload keystore is on the runner only while the signing step runs. The first AAB of a new app is uploaded by hand in Play Console, which is when Play learns the upload certificate; this workflow is for the ones after it.

**How far the identity reaches.** The Google side decides what a run of this workflow may do, so the owner limits it there, to the least that works:

- The workload identity provider's attribute condition names the repository by its id and the workflow by its reference: `assertion.repository_id == '<id of this repository>' && assertion.job_workflow_ref == '<owner>/<repo>/.github/workflows/android-play-internal.yml@refs/heads/main'`. A run of another workflow, or of this one from another branch, gets no token.
- `roles/iam.workloadIdentityUser` on the service account is granted to the one subject of the Environment, `principal://iam.googleapis.com/projects/<number>/locations/global/workloadIdentityPools/<pool>/subject/repo:<owner>/<repo>:environment:play-internal`, and not to the pool or to the repository as a whole. The service account holds only the permission to release to the internal track in Play Console.
- The Environment's **deployment branches** rule (`main` only) is the boundary that keeps a branch out of the Environment and so out of the secrets and the token. The `if: github.ref == 'refs/heads/main'` of the two jobs is not a control: a branch can carry a copy of the workflow without it. Settings, Environments, `play-internal`, **Required reviewers** and **Deployment branches and tags** are therefore part of the setup, not an option.

The owner sets these in Settings, Environments, `play-internal` (with **Required reviewers**, and deployment branches limited to `main`); nothing runs without them:

| Kind | Name | What it holds |
|---|---|---|
| Secret | `ANDROID_UPLOAD_KEYSTORE_BASE64` | the upload keystore, `base64 -w0` |
| Secret | `ANDROID_UPLOAD_KEYSTORE_PASSWORD` | its store password |
| Secret | `ANDROID_UPLOAD_KEY_ALIAS` | the alias of the upload key |
| Secret | `ANDROID_UPLOAD_KEY_PASSWORD` | the key's password |
| Variable | `GCP_WORKLOAD_IDENTITY_PROVIDER` | the provider's resource name (not secret) |
| Variable | `GCP_SERVICE_ACCOUNT` | the service account's email (not secret); it holds only the permission to release to the internal track in Play Console |
| Variable | `ANDROID_APPLICATION_ID` | the application id registered in Play |

The publish script and the signing script are tested against stand-ins for `curl`, `jarsigner` and the others in the `linux-packaging-scripts` job (`android/release/test/play.sh`, `android/release/test/sign.sh`): each step Play can refuse and each way signing can fail has a case. `scripts/ci/check-release-workflow.sh` fails a change that lets the workflow run on anything but a hand-started run, publish before `verify`, keep a key file, attach a file to a GitHub Release, or use a secret before the owner's approval.

### The desktop build

`release-desktop.yml` builds the desktop app for Linux and Windows from the tag. `release-please.yml` calls it (the `desktop-builds` job) when the desktop release pull request is merged; it can be run by hand from the Actions tab (with a tag, to build that release again and sign it; with none, for the commit it is run on, unsigned), and a pull request that changes the workflow, `desktop/release/` or `desktop/packaging/` runs it up to the signing. Its jobs:

1. **resolve** and **crate**: the commit of the tag is named once, as for the other builds. Until the app's crate (`desktop/crates/agency-desktop`) is in the workspace there is nothing to build: a run that is not of a release says so in its summary and ends there, and a release without the crate fails.
2. **build**: `cargo build --release --locked -p agency-desktop` on the hosted Ubuntu 24.04, then `desktop/release/package-deb.sh` (`agency-desktop_<version>_amd64.deb`) and `desktop/release/package-appimage.sh` (`agency-desktop-<version>-x86_64.AppImage`). The AppImage tool and its runtime are downloaded at the version and SHA-256 pinned in `desktop/release/fetch-appimage-tools.sh`, and any other file is refused. The AppImage holds the app, its desktop entry and its icons, and no library: it uses the system's, as the Debian package does. For a release the packages are named with the plain version and `--release` ties them to the tag `desktop-vX.Y.Z`; other builds carry the short commit. The files wait as an `unverified-*` artifact that is kept for one day and is not a release.
3. **smoke**: the packages are started as a person would get them, in a clean `ubuntu:24.04` container (not the runner, which has the build's development libraries): the Debian package is installed with apt, which pulls its `Depends`, every library the installed binary links to is checked to be there (`ldd`, before the test's own packages go in), and `agency-desktop --smoke` is run under a virtual display (Xvfb, Mesa's software Vulkan) and must open its window, draw the first frame and exit 0; for the AppImage the same libraries are put in place by installing and removing the package, and the image is run with `--appimage-extract-and-run --smoke` (a container has no FUSE). A library that the package does not name shows up here as an app that does not start.
4. **build-windows**, **sign-windows** and **smoke-windows**: the Windows installer, described in "The Windows installer" below.
5. **sign**: needs both smoke tests. For a tag it writes `SHA256SUMS` over the files (the Linux packages and the Windows installer) and signs it with Sigstore (`SHA256SUMS.sigstore.json`). The result is the workflow artifact `agency-desktop-<version>` (for a build that is not of a tag, `agency-desktop-<version>-<short commit>`, with no checksums), kept for 30 days. An artifact's download does not keep the executable bit: `chmod +x` the AppImage after downloading it.

What the app gives the packaging is in `desktop/packaging/`: the desktop entry, the icons, and `README.md`, which holds one line of the form `<!-- Depends: libasound2t64, libfontconfig1, ... -->`: the shared libraries the binary needs at run time, which the Debian package names in its `Depends` (with `libc6` at the version the binary was linked against). The package is built on Ubuntu 24.04, so its `libc6` floor is that of Ubuntu 24.04; Debian 12 needs a build in a Debian 12 container, which is a decision for the project when it is wanted.

Nothing of it is attached to a GitHub Release, and `scripts/ci/check-release-workflow.sh` fails a change that makes the workflow do so, that lets it sign before the smoke test has run, or that lets a step fail without failing the job. To check a download of the artifact, use the commands of "Checking a release" with the identity `release-desktop.yml@refs/heads/main` (and the two `--certificate-github-workflow-*` flags).

The packaging scripts are tested in the `linux-packaging-scripts` job (`desktop/release/test/run.sh`) with a stand-in app (a program that exits 0) and stand-ins for the AppImage tool, `curl` and `apt`: each rule has a case that must fail when the line that holds it is removed. The start inside a container is exercised only by the workflow, once the app exists.

### The Windows installer

`build-windows` builds the app on the hosted Windows runner (`cargo build --release --locked -p agency-desktop`; the C runtime is linked in, so the installer carries nothing but the app) and `desktop/release/windows/package-installer.sh` makes `agency-desktop-<version>-x64-setup.exe` with Inno Setup 6, which the runner has (`desktop/release/windows/agency-desktop.iss`). It is made for one person: no administrator, installed under `%LOCALAPPDATA%\Programs\Agency`, one entry in the Start menu, and an upgrade replaces the files in place. The installer never writes, and the uninstaller never removes, what the app keeps of a person's. The identity that upgrades and uninstalls find the app by is the `AppId` in the script: it is never changed. A release is named with the plain version and tied to the tag, as for Linux; other builds carry `+git<short commit>`.

`smoke-windows` installs the file as a person would (silently, for the current user, into a temporary folder), checks the program, the uninstaller and the Start menu entry, starts the app with `--smoke` (it opens its window, draws the first frame, and exits 0; the hosted runner draws in software), installs again over it, and uninstalls. The scripts are tested in the `linux-scripts` job (`desktop/release/windows/test/run.sh`) with stand-ins for the compiler, the installer, the app and PowerShell, and `desktop-windows-installer.yml` runs the real compiler and installer on a Windows runner with a stand-in app, with the app's other Windows checks (`desktop-windows.yml`: after a push to main that changes the desktop, and each night; a pull request that changes the installer or what only the Windows checks build runs them before it merges, and so does a merge train with such a change among its pull requests). A release does not sign its checksums until the app's checks pass on Windows at its commit (`checks-windows`).

**Signing is off** until SignPath Foundation has approved the project. `sign-windows` always runs: with signing off it passes the installer on unchanged; with signing on it sends the installer to SignPath and passes on the signed file. Only the run of a tag reads the setting and the Environment that holds the token: any other run (a pull request, a commit) names the Environment `windows-unsigned`, which holds nothing, and is never signed. `smoke-windows` checks a signed installer first (`desktop/release/windows/verify-signature.sh`): its signature must be valid and time-stamped, its certificate's `O=` must be `SignPath Foundation` (the name is read one attribute to a line and a whole line must match, so a name that merely holds the words does not pass), and its version resource must say the product `Agency` and the version in its file name, which SignPath checks when it signs. The script can also require the certificate's issuer (`--issuer`); it is not asked for until the issuer of the Foundation's certificate is known. The installer is signed, not the files inside it. `scripts/ci/check-release-workflow.sh` fails a change that loosens any of this: the Environment and the setting read only in the run of a tag, the SignPath action pinned by its commit and used once, the token named in no other job, no `id-token` and no self-hosted runner in the signing job, and the signing request made only in the mode `signpath`.

What the owner sets, once SignPath Foundation has approved the project (SignPath's own steps first: the project with the artifact configuration `desktop/release/windows/signpath-artifact-configuration.xml` as its default, a signing policy, an API token for a submitter):

| Where | Name | Kind | What it is |
|---|---|---|---|
| Environment `windows-signing` (deployment branches: `main` only) | `SIGNPATH_API_TOKEN` | secret | The SignPath API token. Never a repository secret: only the Environment of a tag's run may hold it. |
| Environment `windows-signing` | `SIGNPATH_ORGANIZATION_ID` | variable | The SignPath organization ID. |
| Environment `windows-signing` | `SIGNPATH_PROJECT_SLUG` | variable | The SignPath project. |
| Environment `windows-signing` | `SIGNPATH_SIGNING_POLICY_SLUG` | variable | The signing policy (the release-signing one). |
| Repository variable | `DESKTOP_WINDOWS_SIGNING` | variable | Set last. Unset, empty or `off`: not signed. `signpath`: signed, and the run fails, naming what is not set, if a setting above is missing. Anything else fails. |

A signing request waits for an approval in SignPath for up to five hours (`sign-windows` allows 330 minutes), and every job before it runs on a GitHub-hosted runner, which SignPath Foundation requires. If SignPath Foundation later asks for the program files inside the installer to be signed too, that is a second signing request, made before the installer is built.

## What a release holds

For each of macOS (arm64 only) and Linux (x86_64, arm64): `agency-<version>-<os>-<arch>.tar.gz` and `agency-<version>-<os>-<arch>.tar.gz.sha256`. Each Linux build also has `agency_<version>_<amd64|arm64>.deb` and its `.sha256`. The tarball holds the `agency` binary (with the web client inside), the script that runs it as a service (`systemd-unit.sh`, or `launchd-plist.sh`, `deploy-macos.sh` and `sign-macos.sh`), the install guides, and the licenses. The Debian package installs the binary, the guides, licenses, and its user-unit script, but not a system service. [install.md](install.md) says how to install it.

`SHA256SUMS` lists every file above but the per-file `.sha256` files, and its first line names the tag it was made for. The release workflow attaches files only for a node release tag, `v<major>.<minor>.<patch>`: the tags of the desktop, Android and Apple releases (`desktop-v*`, `android-v*`, `apple-v*`) never attach to a node release.

The release workflow also writes the lists of what the node is made of, as CycloneDX (JSON), one for the node's Rust crates (`agency-<version>-sbom-rust.cdx.json`, from `Cargo.lock`, for every platform the node is built for, so it may name a crate that one build does not contain) and one for the npm packages the web client embeds (`agency-<version>-sbom-web.cdx.json`, from `web/package-lock.json`, without the tools that only test and build). Last, it writes `SHA256SUMS`, the SHA-256 of every file above (the builds, the Debian packages and the lists, not the per-file `.sha256` files), and signs it: `SHA256SUMS.sigstore.json` is the signature, made by Sigstore's keyless signing with the workflow's own identity, so no signing key is kept anywhere. The macOS builds are made on a Mac after this and are in neither the list nor the signature.

Builds that are not of a release (a manual run of the `release` workflow with no tag, or a pull request that changes a release workflow) are workflow artifacts, named with the short commit and starting with `pr-unverified-`, and kept one day: nobody signed them, and no check of a release applies to them. Only a run with a tag keeps its files for 30 days, under the names that a release's checks read.

## Checking a release

To check that a download is what the release workflow built, with [cosign](https://docs.sigstore.dev/cosign/) and `sha256sum` (`<owner>/<repo>` is this repository, and `<tag>` the release):

```sh
tag=<tag>
file=agency-<version>-linux-x86_64.tar.gz
gh release download "$tag" --repo <owner>/<repo> --pattern SHA256SUMS --pattern SHA256SUMS.sigstore.json --pattern "$file"
cosign verify-blob SHA256SUMS \
  --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp '^https://github\.com/<owner>/<repo>/\.github/workflows/release\.yml@refs/heads/main$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-github-workflow-repository <owner>/<repo> \
  --certificate-github-workflow-ref refs/heads/main
grep -Fx "# agency release $tag" SHA256SUMS
awk -v file="$file" '$2 == file' SHA256SUMS | sha256sum --check      # on a Mac: shasum -a 256 -c
```

A certificate names the workflow that signed (the identity above) and, in separate fields, the repository and the ref the run was made for. The two `--certificate-github-workflow-*` flags check those fields: a workflow that another repository calls signs under the called workflow's identity, with the caller's repository in the certificate, so a check of the identity alone would accept it. Every check of a release signature, here and in the workflows, carries both flags. The workflows that sign (`release.yml`, `release-android.yml`, `release-desktop.yml`) refuse unless the run is of this repository (by its numeric id, `gh api repos/<owner>/<repo> --jq .id`) on `refs/heads/main`.

The bundle is in Sigstore's bundle format v0.3: cosign 3 reads it as it is, and cosign 2 (2.4 or later) needs `--new-bundle-format` on `verify-blob` (without it, it says the bundle "does not contain cert for verification"). The first command takes the signed list and the file you want, the second checks that the list was signed by this repository's release workflow, run from this repository's `main`, the third prints the line that names the release the list was made for (`checksums.sh` writes it as the first line, `# agency release <tag>`, which `sha256sum` and `shasum` read as a comment), which must be the tag you downloaded, and the fourth checks the one line of your file and prints `<file>: OK`. The line `# agency release <tag>` is in the `SHA256SUMS` of the releases made after v0.9.0; for v0.9.0 and the releases before it, leave the `grep` out and take the version from the names of the files. On a Mac, the last command is run with `shasum -a 256 -c`: the system's `sha256sum` does not read a list from standard input. It takes that one line instead of `--ignore-missing`: macOS's `sha256sum --check --ignore-missing` passes without a word when none of the files is in the list, while the one line, or none, makes `sha256sum` and `shasum` fail. The signature names the workflow and the branch it ran from (`release.yml` at `refs/heads/main`), not the commit that was built: its certificate records the commit of `main` the run started from (besides the repository and the ref checked above), and that the files are built from the tag's commit is held by `resolve-ref.yml`, which names that commit once and requires it to be on `main`. A file that is not in the list, such as a `.sha256` file, tells you nothing about who made it.

The lists of materials are ordinary CycloneDX files, to be read by any tool that reads them; they are in the same list of checksums. Each is the list of what went into the build, as it is in `Cargo.lock` and `web/package-lock.json` at the tag, so a newly reported vulnerability in a dependency can be matched against a release you run.

CI fails a change that takes the lists, the checksums, or the signature out of the release workflow, or that lets a checkout keep the job's token in `.git/config` (`scripts/ci/check-release-workflow.sh`). The release workflow itself runs on a pull request that changes it, up to the signing, which needs a tag. A pull request that changes only a lock file (a dependency update) runs just the `sbom` workflow, which makes the lists and checks them, not the builds.

## Settings it needs

- Settings, Actions, General: **Allow GitHub Actions to create and approve pull requests** is on (release-please opens its pull request with the workflow's own token). The default token permissions stay read-only; the workflows ask for what they need.
- A pull request opened by the workflow's own token, and what that token pushes to it, starts its `pull_request` runs held for approval (`action_required`), so the release pull requests show no checks of their own. It changes only versions and the changelog; the `checks` job of `release-please.yml` approves the held `pr.yml` run of their branches when it is started by hand (step 3 of "How a release is made"), with the workflow's own token and no secret. Settings, Actions, General, "Approval for running fork pull request workflows from contributors" is `first_time_contributors`, and stays so: a person approves the held run of anything else (`gh api -X POST repos/<owner>/<repo>/actions/runs/<run id>/approve`).
- The first release, 0.1.0, counted the pull requests merged from the day releases were set up; the history before it is in `git log`.

### Signing and notarizing the macOS build

The `macos-signed` job of `release.yml` builds the macOS node of a release (a run with a tag), signs it with `scripts/sign-macos.sh` (the hardened runtime and a secure timestamp), has Apple notarize it with `notarytool` (`scripts/release/notarize-macos.sh`) and fails unless Apple's answer is `Accepted`, printing Apple's log of the submission. A bare binary cannot be stapled, so the Mac that runs it asks Apple's service the first time. A build that is not of a release (a pull request, a run by hand with no tag) is the `macos` job's, which signs nothing and needs no secret.

The job runs in the environment `macos-signing`, which the owner makes (Settings, Environments):

- **Required reviewers**: the owner. Each run that uses the certificate waits until the owner approves it by hand in GitHub's web screen; an agent never approves a deployment.
- **Deployment branches and tags**: `main` and the tags `v*` only.
- **Secrets** (the names are exact): `MACOS_CERT_P12_BASE64` (the Developer ID Application certificate with its key, a `.p12` file as one line of base64), `MACOS_CERT_PASSWORD` (its password), `NOTARY_KEY_P8_BASE64` (the App Store Connect API key for notarization, a `.p8` file as one line of base64), `NOTARY_KEY_ID` and `NOTARY_ISSUER_ID`.

With none of the five secrets the script leaves the binary unsigned and exits cleanly (the release goes out as the ones before it); with some of them and not all it fails and names the missing ones, so that a release meant to be signed is not published unsigned by a slip. The certificate goes into a keychain made for the run and deleted at its end, the files made from the secrets are removed, and no secret is printed. This workflow's pull request run builds the unsigned `macos` job only: the signed path runs for the first time on a release, which is why `scripts/test/notarize-macos.sh` tests the script against stand-ins for `security`, `codesign`, `ditto` and `notarytool`.

### Android App Link host

Set the repository Actions variable `AGENCY_ANDROID_APP_LINK_HOST` before building
an Android release for production sign-in. The release build passes it to Gradle;
for a local build put the same key in the untracked `android/local.properties`.
The environment variable takes precedence. Use one lowercase DNS host, for
example `example.test`, without a scheme, port, path or wildcard. Never commit the
production value. An unset value disables the callback activity and production
admission, so the owner can configure it with the Play settings later.

The manifest claims only `https://<host>/app/callback` with `autoVerify`. The node's
`access.androidApp` must name this application's id and its actual signing
certificate fingerprints (the Play app-signing certificate for a Play install).
Before launching sign-in, the app requires Android's verified association and link
handling enabled; a user-selected but unverified association does not qualify.
Changing the configured host requires rebuilding the app. It is not a runtime
allowlist for arbitrary home nodes.
