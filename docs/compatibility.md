# Versions and compatibility

Agency is made of parts that are shipped separately and upgraded at different times: nodes on different machines, team runtimes (harnesses), and apps on phones. This document says what has a version, what each part may change without breaking the others, how a breaking change is rolled out, and how long the old version stays. [releasing.md](releasing.md) says how releases are made; its numbering follows this policy.

## What has a version

Two kinds of things are versioned, separately.

**Artifacts**, the things that are shipped, each with its own semver (`MAJOR.MINOR.PATCH`):

| Artifact | Version and tag | What it includes |
|---|---|---|
| The node | `vX.Y.Z` in this repository | The node, the web client it embeds (also installed as an app on Windows and Linux, which therefore has no version of its own), and the CLI. They always ship together, so they always match. |
| The Apple apps | `apple-vX.Y.Z` in this repository: one marketing version for the iPhone and Mac apps, with a build number per platform | The native apps for iPhone and Mac. |
| The Android app | `android-vX.Y.Z` in this repository | The native Android app. |
| The desktop app | `desktop-vX.Y.Z` in this repository | The native app for Windows and Linux. The web client installed as an app, above, has no version of its own. |
| scrum-harness | `vX.Y.Z` in its own repository | The harness and its runtime command. |

The crates (`agency-proto`, `agency-core`, …) have no versions of their own. They get one only if they are ever published for others to use.

**Contracts**, the agreements between artifacts, each with an integer version that changes rarely:

| Contract | Version as written | Between |
|---|---|---|
| Federation | `/fed/vN/…` | node and node |
| Signed text | `agency/vN/<kind>` | anyone who signs or checks a document: nodes, apps, the web client, the CLI |
| Team runtime | `agency-runtime/N` | node and harness |
| Client API | `clientApi: N`, served by discovery (below) | node and apps |

Each artifact states which contract versions it speaks, and a node says so through discovery, so an app and another node can check before relying on something.

## The rules every boundary follows

- **Additive by default.** A change that an older peer can safely ignore or refuse needs no new contract version. It does need a rollout rule when an older peer *refuses* it (see "Signed data").
- **Readers ignore what they do not know**, except where ignoring would be unsafe. A signed org definition is the exception: a node refuses a version with a field it does not know, because it cannot check what it cannot read (see "Signed data").
- **A breaking change gets a new contract version, side by side with the old one.** Both are served during an overlap. The old one goes only when the rule for that boundary says nobody needs it any more, and never in the same release that adds the new one.
- **A signature never stops being valid because the code changed.** Old documents keep their canonical JSON: new fields are left out when they are empty or absent. `testdata/vectors.json` pins every signed kind, and CI fails a pull request that changes or removes an existing vector (`scripts/check-vectors-append-only.sh`, which compares the file with the base branch; a new vector is added at the end). A vector that was itself a mistake is corrected only by a line `<entry>: <reason>` in `testdata/vectors-changed.txt`, which the pull request's reviewers read like code.

## Node and node (`/fed/v1`)

May change without a new version:
- A new route. An older node answers 404, so a caller treats 404 from an older node as "not supported", never as "not found".
  - A feature that has a capability (the table under "Discovery") is checked before the route is called: when what the caller kept of the node's `about` is no older than 3 days (the age the root's check of signed fields counts) and does not list the capability, the route is not called, and the reason says that the node runs release X, does not have the feature, and needs an update. The reads of a remote team's `activity` and `effort` do this. With nothing kept, or nothing recent, the route is called as before, and a 404 from a node that lists the capability stays "not found" (the team is not there). A refused call is treated like a 404 for the node's `about`: it is read again ten minutes after, so a node that was updated since is asked again, and a 404 from either read marks it the same way. The release in the reason is another node's text and is printed as such (a character that hides or reorders text shows as `?`).
- A new optional field in an answer. Readers ignore unknown fields in answers (TeamView, TokenUsage, and the rest).
- Stricter limits on what a node keeps from others, as long as no current node sends beyond them.

Breaking, so a new `/fed/v2`:
- removing or renaming a route or a field, or changing its type or meaning;
- changing what a signed read covers, other than by a new signed-text version of the read (see "Signed data"; the routes stay as they are);
- refusing something current nodes send.

Rollout of `/fed/v2`:
1. A node release serves both `/fed/v1` and `/fed/v2`, and says so in discovery.
2. A node uses v2 toward a peer only once that peer's discovery lists it.
3. A node release drops v1 only when both of these hold:
   - it has been 90 days since the release that added v2;
   - every node of every org the node belongs to lists v2.

   The node checks the second condition and, until it holds, says on its terminal which peers still speak only v1.

**Joining by an invite: the root key's node is at this release or later.** A node of this release sends the invite code of its definition read in the header `x-agency-invite-code`, never in the query string (a proxy or a log that keeps URLs would keep the code). The root key's node of this release takes the header, and the query too until 2027-02-01, so a joiner of an earlier release still joins through it. A root key's node of an earlier release reads only the query, so it refuses a joiner of this release: the owner updates that node first. A joiner does not send the query as a fallback, since that would put the code in the URL again.

## Signed data

The org definition, decision envelopes, device changes, join requests, and signed reads are signed over `agency/v1/<kind>\n` and canonical JSON.

May change without a new version:
- **A new optional field in a signed body**, left out when absent, so existing documents keep their canonical JSON and signatures. Examples are `plan`, `aims`, and `kpis`.
- **The rollout rule for such a field.** Signed definitions are read strictly, so an older node refuses a version that carries a new field. The writer must therefore not write the field until every node that reads the document understands it. Each such field has a capability name in discovery (for example `orgPlan`, `orgKpis`):
  - the root's node checks that every node of the org lists the capability before it signs a version that uses it, and refuses otherwise, naming the nodes that are behind;
  - The check is made on every version the root signs, before it is signed, from what the node has kept of its peers (see "Discovery"), so signing never waits for the network. The nodes it checks are those of the **new** version's teams that do not run on the root's node, and it checks, for a node already in the org, the capabilities the new version uses and the current one does not use yet: a node that cannot read a field the current version already carries refuses the current version already, and refusing every later one would not help it. A node the version **brings into** the org (a first team on it, or a team moved to it) is checked against everything the version uses, since it would refuse every version from the start. The root cannot have read such a node yet, since only nodes of the org's teams are read, so `agency team-add --node` and `agency team-move` read it first; that works because a node that joined the org holds its definition and can answer. Taking a lagging node's teams out of the org leaves it out of the check.
  - A node counts as listing nothing when it was never read, never answered, or its last answer is more than **3 days** old. The refusal names each node, says why (not read, not answered, too old, or the capability it lacks and the release it runs), and says to update those nodes and run `agency sync`, which reads them again.
  - So one team node that never lists a capability holds back every version that would use the field, for as long as it runs teams of the org: the root signs no such version over it. The owner's remedy is to move that node's teams to another node (`agency team-move`) or to take them out of the org; both take it out of the check. There is no option to sign over a node that lags, because that would cut the node off from the org without anyone being told.
  - a client checks the same before it signs something with a new field. A client does not read the other nodes itself: its home node answers for them, from the same kept answers and the same 3 days (the first case is `prioritize`, in the table under "Discovery").
  - The root can check only the nodes it can name: the nodes of the org's teams, which are the ones it sends each version to. A member's home node that hosts no team is not named in the definition, so it is not checked, and it refuses a version it cannot read until it is updated.

**A move that is one way: units (`unitShape`).** The version that moves an org to units (see "Written in units" in protocol.md) cannot be undone, since a version in units is followed only by one in units. A node that cannot read units stays at the last version before the move and takes none after it, so it no longer sees later changes of the org, such as a revoked key. The root's check covers the nodes of the org's teams. A member's home node that hosts no team is not named in the definition, so it is not checked, and it stays behind until it is updated. The capability is named `unitShape` and no other: builds made before the move could carry agents and heads (it is the lift only) listed an earlier name, `orgUnits`, which nothing now reads, so such a node counts as lacking `unitShape` and the root's check refuses the move until it is updated.

**A reader that refuses what no honest writer writes: weak Ed25519 keys.** A node of this release reads no Ed25519 public key of small order, nor a text of a key that is not the canonical one of its point (see "Keys and signatures" in protocol.md): not in an org definition, a request, a join or any answer of another node, and it checks an Ed25519 signature strictly. No node generates such a key, so no existing definition holds one and nothing is written differently. A node of an older release still takes one, so an org whose root signed a version with one has nodes that read it and nodes that refuse it: the newer ones stay at the version before, as they do for any version they cannot read. There is no capability for it, since nothing is written that depends on it. A weak key a node of an older release kept is not read, and `agency status` and the start of `agency serve` name the file that holds it. The test vectors `weakKeys` pin the refused encodings.

Breaking, so a new signed-text version `agency/v2/<kind>`:
- any change to canonical JSON;
- a change to the signed text's layout;
- a change to the meaning of an existing field.

Rollout: nodes first accept both `v1` and `v2` signatures, then start writing `v2` once every reader lists it, as with `/fed/v2`.

A new layout of one kind can come alone, and then it is announced by a capability (the first is `readAudience`, for `agency/v2/read`, a signed read that names the node it is for) instead of by `signedText`, which lists a version only when every kind has it. The rules for it are these:
- The new layout has its own kind line, and a header that travels with the signed document says which text was signed (for a read, `x-agency-audience` present means `agency/v2/read`). A verifier then makes one check, and neither text can pass for the other.
- A writer uses the new layout toward a peer only when the peer lists the capability, and the older layout otherwise.
- A verifier takes the older layout through the overlap. It may stop earlier: for an account that has already used the new layout (the account's node speaks it, so an older signature of that account is a copy), and for every account when its owner sets so. A way to take an account's older layout again is named in the refusal's log line, for an account that has two nodes of different releases. A document signed with `v1` stays valid for as long as it is kept: old org versions are never re-signed. New vectors are added for `v2`, and the `v1` vectors stay.

## Node and team runtime (`agency-runtime/1`)

The runtime lists what it speaks in `describe` (`runtimes`, `ops`), and the node checks that list before every other call.

May change without a new version:
- **A new optional op.** The runtime lists it in `ops`; the node calls it only then, and treats its absence as "not reported" (for example `tokenUsage`, `activity`, `members`).
- **A new optional field**, in a node's input (for example `byParticipant` in `decide`) or in a runtime's answer (for example `version` in `describe`, the harness release). Both sides ignore unknown fields.
- **A new value of an existing enum.** It is breaking for a reader that does not know it. The node therefore maps an unknown value to a safe default where one exists, and otherwise refuses the view (503) without crashing. The runtime adds such a value only after the node release that knows it.

Breaking, so `agency-runtime/2`:
- changing an op's input or answer;
- removing an op;
- changing an error status's meaning.

Rollout: the node speaks both versions and uses the highest one the runtime lists. A runtime may list both while nodes catch up. The node drops `/1` no sooner than 90 days after the node release that speaks `/2`, and only once the harness release that speaks `/2` is the oldest one in use. The node shows which release each hosted team's runtime says it is (`version` of `describe`) in `agency status`, so the owner can see what is in use and ask a team's owner to update the harness; a runtime that does not say its release is shown as not saying it, which the node cannot judge: that one is checked by hand.

## Node and apps (the Client API, `clientApi`)

The web client is embedded in the node, so it always matches its node and needs no rule here. The apps are shipped separately and drift.

May change without a new version:
- **A new route.**
- **A new optional field in an answer.** Apps must ignore fields they do not know.
- **A new optional field in an input.** The node must treat its absence as before.
- **A new enum value in an answer.** Apps must decode unknown values to a fallback ("other") and never fail the whole answer. Until every supported app does, a new value is breaking and waits.

Breaking, so `clientApi` goes up:
- removing or renaming a field or route;
- changing a field's type or meaning;
- making an optional input required;
- refusing inputs current apps send.

Rollout:
1. The node release that raises `clientApi` to N still serves N-1: the same routes keep their N-1 behavior unless the app says it speaks N (an `x-agency-client-api` header).
2. Discovery gives the node's `clientApi` range (`current`, `oldest`) and the oldest app version per platform that it serves.
3. On start, the app compares that with its own `clientApi`. If the node is too old, the app says plainly to update the node; if the app is too old, it says to update the app. Neither shows a broken screen.
4. The node drops N-1 no sooner than 90 days after the release that added N, and only once the oldest app build still in testers' and users' hands speaks N.

What is built before the first break (agency#1092):

- Step 2: the floor, which the owner sets in `config.json` and discovery gives the apps.
- Step 3: the Apple apps compare at start (agency#576), and so do the Android app (`Compatibility.kt` in `android/client`) and the desktop client (`about.rs` in `desktop/crates/desktop-client`).
- Step 1: the guard reads `x-agency-client-api`, and a route whose answer changes with N answers N-1 to an app that says nothing (see "`x-agency-client-api`" in protocol.md). No route of this release answers in two versions; the node's tests serve one that does.
- Step 4 is the release that drops N-1.

## Node data and configuration

- `config.json` and the data directory are read by one node only. Upgrades are forward-only: a newer node reads what an older one wrote, and migrates it on start if it must. A downgrade is not supported. A newer configuration may be refused by an older node, because the configuration is read strictly so that a typo never passes silently.
- **The data format.** The data directory holds a file `format` with one number, the layout of the directory: 1 for everything the releases so far write. A node writes it when it opens a directory that has none (a directory without the file is format 1, since every earlier release wrote format 1), and `agency init` writes it.
  - A node that finds a number higher than it knows stops before it reads or writes anything else, in every command that uses the directory. It says that the data was written by a newer release and that the node must be updated, or the data restored from a copy made before. The message has no path and no value from the directory, and the directory is left as it was. A `format` file that holds no number is refused the same way, since the node cannot tell which release wrote the data.
  - A `config.json` with a setting the node does not know (an unknown field or an unknown variant) is refused with a message that says it may come from a newer release, or be misspelled. The node does not start with it.
  - The number goes up only with a release that migrates the layout, and the step that does it (with the copy of what it replaced) comes with the first migration that needs it.
  - **2: a directory that holds a version of an org written in units** (see "Written in units" in protocol.md). It is not a migration: nothing is rewritten. The node raises the number to 2 when it first saves such a version, before it writes it, so that a release that cannot read units stops at start ("written by a newer release") instead of not finding the org. A new directory still gets 1, and a directory that never holds a version in units stays readable by those releases. A release before `format` existed (v0.3.0 and earlier) does not check it, and would not find such an org: a downgrade is not supported.
- A new configuration field is optional and has a default, so an existing `config.json` keeps working unchanged.
- **Ids beginning `agency-` are the node's** (the plugins built into it, see "The plugins built into the node" in protocol.md). A `plugins` entry with a `command` whose id begins `agency-` stops the node at its next start after the upgrade that reserves the prefix, naming the entry: the owner renames it first (the switch, the attachments and the settings are kept by id, so a rename is done in `config.json` and then its attachments are made again). The release notes of that release say so.
- The release notes name every migration. A migration keeps what it replaced, in the data directory under a dated name, so a failed upgrade can be undone by hand.

## Release numbers

The node's version moves by the Conventional Commits of each release ([releasing.md](releasing.md)).

- Before 1.0, a minor release (0.2 to 0.3) may contain breaking changes. A patch release never does, at any boundary.
- A breaking change is marked as one (`!` or a `BREAKING CHANGE:` footer) and says which boundary it breaks. Because contracts change side by side, a node release that only adds a contract version is not breaking: nobody has to move at once.
- From 1.0, a major version is needed only when a release drops a contract version, or migrates data in a way it cannot undo.

## Discovery

Each node says what it is and what it speaks, in two places.

- **For apps:** `GET /api/about`, admitted like any Client API read. It answers:
  - `node`: the node's version;
  - `contracts`: the versions spoken of `federation`, `signedText`, and `runtime`, and `clientApi` as `{ current, oldest }`;
  - `capabilities`: the names of optional features and signed fields (the table below), as strings, so that a reader ignores a name it does not know;
  - `oldestApp`: per platform (`ios`, `macos`, `android`, and `windows` and `linux` for the desktop app), the oldest app version it serves. The node's owner sets it in `config.json` (`oldestApp`, see "The oldest app release the node serves" in install.md), reading which releases connect in `agency status`. It is absent while the owner sets none, which is until a breaking Client API change needs one. A guest's app reads it too. The node learns which app versions are in use from the `x-agency-client` header of the requests it admits (see the Client API in protocol.md).
  - `build`: `{ commit, dirty }`, the short commit the node's binary was built from and whether the tree had changes that were not committed. It is absent when the build did not know its commit (a build with no git checkout, such as one from a source archive, `cargo install` from a registry, or a distro's build from a source tarball, unless the build was told `AGENCY_BUILD_COMMIT`; the release tarballs and the Debian package are built in a checkout and carry it). `agency --version` says the same (`agency 0.5.0 (commit 1a2b3c4d5, dirty)`, or `(commit unknown)`).
- **For nodes:** `GET /fed/v1/orgs/<org>/about`, the same answer without `oldestApp` and without `build`: a peer learns the release, not the exact commit. It adds `releaseRuns`, the latest releases the node ran and when it first ran each, an optional field a node of an earlier release leaves out and ignores. It is a member's signed read of an org, like every other federation read (the signature is checked against that org's members, which is why the path names the org), so a stranger cannot learn a node's version and match it against known flaws. A node reads it from each node of an org (the nodes of the org's teams that do not run on it) in the loop that re-reads the replicas, and keeps it for that org and that node, not inside a replica, since a node hosts several teams. It reads it again on the first pass of each calendar day (in its own time zone), ten minutes after a read that failed, and ten minutes after a call to the node answered 404 (the node may not be the release it was read as). A read that fails keeps the last good answer and says why it failed; an answer beyond the limits of an `About` is not kept. `agency status` lists what a node has read of each peer, and `agency sync` reads them again.

### Capabilities

Names start at what came after the first release: every node has what the first release had (for example departments, devices, and P-256 keys). A name is one of two kinds: a **signed field**, which an older node refuses in a definition, so the root checks it before writing it; or a **feature**, which a client or a peer checks before relying on it instead of trying a route and reading a 404. A test fails when an optional field is added to the org definition without a name here. A capability is declared once, on one line of `capabilities!` in `agency-proto` (its type name, its wire name, its kind and what it is), kept in the order of the wire names so that two added at once touch different lines; a node lists them in that order. Adding one is that line and `AGENCY_WRITE_FIXTURES=1 cargo test -p agency-proto --lib about`, which writes the table below and `testdata/about.sample.json` again; a test fails while either is out of date or a line is out of order. A signed field needs two more things, which no writer does: its paths in `AFTER_FIRST_RELEASE` (in the tests of `about.rs`, each with its capability), and a vector in `testdata/vectors.json` whose org definition carries them. A test fails on a path of a vector that is in neither the first release's list nor that one, and on an entry of that list that no vector has.

**How many names a node lists.** A node lists more than 64 names from release 0.24.0, the first release whose nodes also read more. A reader keeps an answer only within its limits, so a node before 0.24.0, which reads at most 64, does not keep the answer of such a node: it counts the node as listing nothing, and the root signs no version that needs a capability over it (see "The rollout rule for such a field"). No release came between the two, though this document gives a breaking step 90 days of overlap: the owner of a root's node before 0.24.0 updates it. The readers:
- **Nodes** read up to 512 names from release 0.24.0 (`MAX_CAPABILITIES` in `agency-proto`). Releases before it read 64.
- **The desktop app** reads up to 512 names from desktop 0.4.0 (`MAX_CAPABILITIES` in `desktop-client`).
- **The Apple apps, the Android app and the web client** set no bound on the list.

<!-- capabilities: written from crates/agency-proto/src/about.rs by AGENCY_WRITE_FIXTURES=1 cargo test -p agency-proto --lib about -->
| Name | Kind | What it is |
|---|---|---|
| `activity` | feature | A team's activity feed. |
| `agentKeys` | feature | An agent's own tools for the holder of an agent key the node's owner granted (agency#1167): `POST /fed/v1/teams/<org>/<team>/agents/<name>/ask`, `reply`, `close`, `move-ticket`, `talk-reply` and `agent-messages`, and `GET .../requests`, `.../directory` and `.../agent-messages`, each call signed with the key (see "Agent keys" in protocol.md). `agency mcp --key` refuses to start toward a node that does not list it. |
| `agentMessageCopies` | feature | The copy of the agent messages for the org's root (agency#1373): `GET /fed/v1/teams/<org>/<team>/agent-message-copies`, the agent messages the agents of a team on this node wrote and took in the last 7 days, with their text, to a signed read by the org's root account only (see "The copy for the root" in protocol.md). The root's node reads only the nodes that list it. |
| `agentMessages` | feature | Conversations with agents: a device-signed message to a team's agent, the conversations the owner reads (`GET /api/conversations` and one conversation), and the push kind `reply` (see "Messages to agents" and "Push notifications" in protocol.md). A client offers "Talk to" and registers `reply` only toward a node that lists it; an older node refuses `reply` in `events` (400). |
| `agentSettings` | signed field | How an agent and a team work, in the org definition (agency#4633): `agents[].job`, `agents[].brief` and `agents[].runsOn` (`product`, `model`, `effort`), and `units[].team.practices`, written by the root key or by a key the root delegated a unit to, for what is in its reach (see "An agent's settings and a team's practices" in protocol.md). The root's node sets them only when every node of the org lists it. |
| `agentTools` | feature | An agent's tools on the node's own machine, which `agency mcp` calls over loopback: `POST /api/orgs/<org>/teams/<team>/agents/<name>/ask`, `reply` and `talk-reply`, and `GET .../requests` and `.../directory` (see "Agents' tools" in protocol.md). `agency mcp` refuses to start toward a node that does not list it. |
| `agentUnitKeys` | signed field | An agent-held delegation: `root.agentDelegations` (a unit, the agent that holds its key, the key, the ids in its reach, `until`, the budget ceiling and the limits), `addedBy` on the units, agents and external parties the key adds, `retiredAgents`, and the `note` of the version it signs; the agent-key route `org-version`, the held `unitChange` and the `unit` notice (see "An agent-held delegation" in protocol.md). The root's node sets a delegation only when every node of the org lists it. |
| `agentUnitLimitsOptional` | signed field | An agent-held delegation whose limits on counts (`perHour`, `perDay`, `removalsPerVersion`, `removalsPerHour`) are each optional and unbounded: one left out is no limit (agency#4216; see "An agent-held delegation" in protocol.md). A node without it refuses a delegation that leaves one out or sets one past 30, 200, 50 or 100, so the root's node writes such a delegation only when every node of the org lists it. |
| `agentUnitTeamNodes` | signed field | The rule that a version of an agent's unit key which places a team on a node that runs no team of the org (the version it follows decides) is the root's to sign: the node refuses it as a version of that key, however it was marked (agency#3525; see "An agent-held delegation" in protocol.md). It is used by every org with a delegation, so the root's node sets a delegation only when every node of the org lists it: a node without it would take such a version as marked. |
| `agentUnitWholeSubtree` | signed field | An agent-held delegation whose reach is the whole subtree (`wholeSubtree`), read from each version: the units below the unit and the agents in it and below, the ones added or moved in later too, with no list of them; and the rule that a version which removes a unit, an agent or an external party that a delegation's list names takes it out of the list in the same step, which a version of the holder's key may do to its own delegation and those above it (agency#4597; see "An agent-held delegation" in protocol.md). A node without it refuses such a delegation, and a holder's version that shortens a list, so the root's node writes and marks them only when every node of the org lists it. |
| `aimChanges` | feature | The owner's app sets or takes out the aim of a project (`teams[].plan.aims`): `POST /api/orgs/<org>/teams/<team>/aims` and `POST …/aims/clear`, which the root's node holds for `agency root-sign` like a device change (see "An aim, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; an older node answers 404. It is apart from `orgAims`, which says that every node of the org reads aims in a version. |
| `androidAppLinks` | feature | The Android app's sign-in: `GET /.well-known/assetlinks.json` from `access.androidApp`, and the handoff's `via=link` for it (see "App sign-in" in protocol.md). It says the release knows them, not that the owner set `access.androidApp`: until then the file answers 404 and the link opens in the browser. |
| `appliedDecisions` | feature | The lasting record of the decisions a team's node applied, for the node's owner: `GET /api/orgs/<org>/teams/<team>/applied-decisions`, the lines `agency decisions --json` prints (see "The decision record" in protocol.md). |
| `assign` | feature | A decision that sets who holds a task: the envelope kind `assign`, applied by the team's node for the team's owner through the runtime's `assign` op (see "Changing a task's status and assignee" in protocol.md). A client signs one only toward a node that lists it and only where a ticket has `assignWith`: the home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `assignWith` and names the team in `assignUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it. |
| `budget` | feature | A team's weekly budget status: `GET /api/orgs/<org>/teams/<team>/budget`. |
| `claimLinkMaking` | feature | The owner's app makes a seat's claim link: `POST /api/orgs/<org>/seats/<seat>/claim-link` (see "Claim link" in protocol.md). A client offers it where the org's members answer gives `canInvite`, which only a node with this route gives. |
| `claimLinks` | feature | A person with no node of their own redeems a seat's claim link: `GET` and `POST /api/claim` (see "Claim link" in protocol.md). |
| `convergence` | feature | Which version of each org's definition the node holds, when it took it, and each of its teams' state: `GET /fed/v1/orgs/<org>/convergence` for the org's members, and the home node's view of every node of the org for its owner, `GET /api/orgs/<org>/convergence` (see "Convergence" in protocol.md). A home node asks only the nodes that list it. |
| `conversationSearch` | feature | `POST /api/conversations/search` with `{ "q": <text> }` (1 to 100 characters): the list of `GET /api/conversations` with only the agents whose name, team or kept entries hold the text, each with `hit`, the newest entry that does (see "The list of conversations" in protocol.md). The text is in the body and the node never logs it. A client shows a search of messages only toward a node that lists this, and never searches the entries itself. |
| `conversationUnread` | feature | `unread` on each agent of `GET /api/conversations` (the agent's replies the account has not read), and the read mark that moves it: `POST /api/orgs/<org>/teams/<team>/conversations/<target>/read` with `{ "through": <entry id> }` (see "The list of conversations" in protocol.md). The mark is the account's, so a reply read on one device is read on the others. A client shows a count only toward a node that lists it, and never counts replies itself. |
| `createTicket` | feature | A decision that creates a ticket on a team's board: the envelope kind `createTicket`, applied by the team's node for the team's owner through the runtime's `createTicket` op, which makes one ticket for each envelope id (see "Creating a ticket" in protocol.md). A client signs one only toward a node that lists it and only where a ticket has `createWith`: the home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `createWith` and names the team in `createUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it. |
| `deviceCustody` | signed field | `people[].devices[].custody` in the org definition: where a device's key is kept (`hardware`, `browser`, `file`; see "Devices" in protocol.md). The root signs a version with it only when every node of the org lists it. A device without it counts as `file`. |
| `deviceRename` | feature | A device change that renames one of the account's devices: the op `rename` with the device's id and the new label (see "Devices" in protocol.md). The root's node takes it like an add or a remove, and holds it for the root's presence when the device is kept better than the key that signs it. A client shows the rename action only when the node lists it. |
| `effort` | feature | Where a team's tokens went, by work type: `GET /api/orgs/<org>/effort` and `GET /fed/v1/teams/<org>/<team>/effort`. |
| `firstDeviceApproval` | feature | A person's first device in an org approved from a hardware device they have in another org whose root key is on the same node: `POST /api/devices/first`, which the home node checks and then signs with the account key, as `agency device-add` does (see "A first device, from another org's device" under "Devices" in protocol.md). A client offers it only toward a node that lists it, and only from a device whose key is kept in hardware. |
| `fundingForecast` | feature | The owner's forecast of where each of this node's funding sources is going: `GET /api/funding/forecast` (see "Funding forecast" in protocol.md). `agency mcp --reads-numbers` refuses to start toward a node that does not list it. |
| `fundingReads` | feature | A node's funding for the accounts its owner lists in `federation.fundingReaders`: `GET /fed/v1/orgs/<org>/funding` (see "Funding" in protocol.md). A home node asks only the nodes that list it. |
| `heldApprovals` | feature | The owner signs a change the root's node holds from one of their devices: `GET /api/orgs/<org>/root-changes/<id>/approval` and `POST …/approve` (agency#2794; see "An approval of a held change" in protocol.md). It says the release takes approvals, not that the owner turned them on (`agency root-approvals`). A client offers to approve toward a node that lists it, or that gives the owner `rootApprovals` in `/api/me`, as a release from before the name does. |
| `history` | feature | An org's change history for the node's owner: `GET /api/orgs/<org>/history`, the entries of `agency audit --json`. |
| `hostedMembers` | signed field | `people[].hostedBy`: a member with no node of its own, hosted by the root's node, with no `publicKey`. |
| `kpiChanges` | feature | The owner's app states a new KPI of the org (`kpis[]`): `POST /api/orgs/<org>/kpis`, which the root's node holds for `agency root-sign` as it does a target (see "A KPI, from the owner's client" in protocol.md). |
| `kpiSources` | feature | A KPI that takes its numbers from an output of an attached plugin: `GET /api/orgs/<org>/kpi-sources` and `PUT`/`DELETE /api/orgs/<org>/kpis/<kpi>/source`, and `outputs` of each plugin in `GET /api/plugins` (see "A KPI's numbers from a plugin" in protocol.md). A client offers the link only toward a node that lists it; an older node answers 404. |
| `loopbackSignIn` | feature | The desktop app's sign-in: the handoff's `via=loopback` with a port, confirmed by the owner on a page of the node before the redirect to `http://127.0.0.1:<port>/callback` (see "App sign-in" in protocol.md). It says the release knows it, not that the owner set `access.allowLoopbackSignIn`: until then `via=loopback` answers 400, naming the setting. |
| `members` | feature | The org's members, their devices, its open seats and its held changes, for the owner: `GET /api/orgs/<org>/members`. |
| `messagesFromAgents` | feature | Agent messages between teams (agency#1373): `POST /fed/v1/teams/<org>/<team>/agent-notices/<fromTeam>/<id>`, which the node takes only after it has read the message back from the node the definition places `fromTeam` on, and `GET /fed/v1/teams/<org>/<team>/agent-messages/<id>`, where it gives back what an agent of its own team wrote (see "Agent messages" in protocol.md). A node that does not list it answers both with the 404 of a route it does not have. |
| `orgAims` | signed field | `teams[].plan.aims`: the epics a plan aims at a KPI. |
| `orgChart` | feature | The org's chart, worked out by the node: `GET /api/orgs/<org>/chart` (see "Org chart" in protocol.md). |
| `orgExternals` | signed field | `externals`: people the org works with who never take a seat. |
| `orgKpiShown` | signed field | `kpis[].shownToTeams`: a KPI whose latest number the node may hand to the harness of a team whose plan aims at it (see "Figures for a team's harness" in protocol.md). |
| `orgKpis` | signed field | `kpis`: what the org measures. |
| `orgNodeProof` | signed field | `nodes[].proof`: the keys a team's runtime takes a node's proof from, and whether it asks for one (see "The org's nodes" in protocol.md). The root's node sets it only when every node of the org lists it. |
| `orgNodes` | signed field | The org's nodes in its definition (agency#4633): `nodes[]`, each with its `origin`, `label`, the kind of `runtime` it runs teams with, and its `funding` (`sevenDayThreshold`, and the `readers` who may read its funding, each pinned to a key's fingerprint), written by the root key alone (see "The org's nodes" in protocol.md). The root's node sets them only when every node of the org lists it. |
| `orgPlan` | signed field | `teams[].plan` in the org definition: what the org intends for a team. |
| `orgProgress` | feature | How the org is doing in one read, for the node's owner: `GET /api/orgs/<org>/progress` (see "Progress" in protocol.md). `agency mcp --reads-numbers` refuses to start toward a node that does not list it. |
| `orgRecovery` | signed field | `root.recovery` and `root.pending`: the org's recovery key, and a recovery that was started and waits. |
| `orgSeats` | signed field | `seats`: places in the org that no one has taken yet (see Seat in the glossary), and the seats a member took: `people[].formerly` and `people[].askAbout`. |
| `outcomes` | feature | The owner's numbers and the readings of them. |
| `plugins` | feature | The owner's plugins: the list of what `config.json` makes available, the switches, the attachments to units, the panels of a unit and the marks of an org (`GET /api/plugins`, `POST /api/plugins/<plugin>/on|off`, `PUT`/`DELETE /api/orgs/<org>/units/<unit>/plugins/<plugin>`, `GET /api/orgs/<org>/units/<unit>/plugins`, `GET /api/orgs/<org>/plugins`; see "Plugins" in protocol.md). A client offers the plugin row and the panels only toward a node that lists it: from one that does not there is no row, which is not the empty list. The org tree marks a unit by an attachment's `marked` alone, never by its `broken` count: an attachment without `marked` (no node that lists `plugins` answers one, but a reader keeps to this) marks nothing, since a mark is the owner's choice. |
| `prioritize` | feature | A decision that sets a ticket's priority: the envelope kind `prioritize`, applied by the team's node for the team's owner through the runtime's `prioritize` op (see "Setting a ticket's priority" in protocol.md). A client signs one only toward a node that lists it: its home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `prioritizeWith` and names the team in `prioritizeUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it. |
| `projectDoneWindows` | feature | Each project of `GET /api/orgs/<org>/progress/projects` says how many of its done tasks became done in each window: `doneCounts` (see "Progress by project" in protocol.md). |
| `projectProgress` | feature | How far each project moved in the last 24 hours, in five windows, for the node's owner: `GET /api/orgs/<org>/progress/projects` (see "Progress by project" in protocol.md). |
| `pushDevice` | feature | `device` in a push registration (an APNs token or a Web Push subscription), and a registration dropped with the device it names. |
| `readAudience` | feature | A signed read that names the node it is made for: the `x-agency-audience` header and the `agency/v2/read` signed text (see "Signed reads" in protocol.md). |
| `recoveryNode` | signed field | `root.pending.node`: the node where a started recovery's new root key was made, which the org's other nodes send to once the recovery is finished (see "Recovery key" in protocol.md). |
| `requestHolds` | feature | A person puts off a request that waits for them: `POST` and `DELETE /api/orgs/<org>/teams/<team>/requests/<id>/hold`, and `held` in `GET /api/orgs/<org>/teams/<team>/view?holds=apart` (see "Holding a request" in protocol.md). A node without it lists every waiting request in `mine`. |
| `requestPages` | feature | `page` in a request's explanation: its main body as a whole HTML page with its CSS and scripts, and a plain-text `fallback`, which the node checks for shape and limits only (see "Request pages" in protocol.md); and `GET /api/page-libs?url=<address>`, where the home node serves the file of a library a page names, fetched once by its exact address from the three CDNs of the list and pinned to the bytes first served, so that no client reaches a library's CDN. A client draws a page only toward a node that lists it, and shows `context` (which holds the fallback when the author left it empty) otherwise. |
| `richRequests` | feature | `explanation` on a request: a summary, the background and typed parts that the apps draw (see "Rich requests" in protocol.md). The node keeps and serves it with the team's view; a client that does not list it shows `context`, which holds the same content as plain text. A part type added later, such as `mock`, needs no capability of its own: a node or an app that does not know it leaves the part out and keeps the rest, and its words are in `context`. |
| `ruleActions` | feature | The broken rule's actions `notify` (the push kind `rule`) and `request` (a request of the node's own, from the reserved name `rules`) in an attachment's `onBroken`, and `rule` in a push token's or subscription's `events` (see "When a rule breaks" in protocol.md). |
| `setStatus` | feature | A decision that sets a task's status: the envelope kind `setStatus`, applied by the team's node for the team's owner through the runtime's `setStatus` op (see "Changing a task's status and assignee" in protocol.md). A client signs one only toward a node that lists it and only where a ticket has `statusWith`: the home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `statusWith` and names the team in `statusUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it. |
| `signOut` | feature | `signOut` in `GET /api/about`: where a person signs out of the node's host name, by the sign-in the node is set up with (Cloudflare Access's `/cdn-cgi/access/logout`, or the gateway's sign-out that `oidc.signOutUrl` names), and absent when it has none (see "Discovery" in protocol.md). A client draws a sign-out only where the node says one; toward a node that does not list it, it cannot tell, and draws Access's path as before. |
| `talkCustodyChanges` | feature | The owner's app says which devices may write to a team's agents (`units[].team.talk`): `POST /api/orgs/<org>/teams/<team>/talk-custody`, which the root's node holds for `agency root-sign` as it does a target, and always when it lets browsers write (see "Who may write, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; the signing also needs `teamTalkCustody` of every node of the org. |
| `targetChanges` | feature | The owner's app sets, changes or takes out a unit's target (`units[].targets`): `POST /api/orgs/<org>/units/<unit>/targets` and `POST …/targets/clear`, which the root's node holds for `agency root-sign` as it does an aim (see "A target, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; an older node answers 404. It is apart from `unitTargets`, which says that every node of the org reads targets in a version. |
| `teamNodeNotices` | feature | The push kind `teamNode`: a team's node that has not answered the owner's node for 24 hours, and the same node answering again (see "Push notifications" in protocol.md). A client registers `teamNode` in `events` only toward a node that lists it; an older node refuses it in `events` (400). |
| `teamParticipants` | signed field | `units[].team.owner` and `units[].team.participants`: the member a team's unaddressed requests go to, and the participant name of each agent and party of the org in the team, set by the root key alone and read by the team's node in place of its own `teams[].owner` and `teams[].people` (see "A team's owner and participants" in protocol.md). The root's node sets them only when every node of the org lists it. |
| `teamTalkCustody` | signed field | `units[].team.talk.custody`: which devices may write to a team's agents, `["hardware"]` or `["hardware", "browser"]`, set by the root key alone and read by the team's node and its harness (see "Who may write to a team's agents" in protocol.md). The root's node sets it only when every node of the org lists it. |
| `teamWorkingSettings` | signed field | A team's working settings, in the org definition (agency#5253): `units[].team.workingSettings`, named sections, each a JSON value the team's runtime reads and the node does not read inside, written by the root key or by a key the root delegated a unit to, for the teams in its reach, and handed to a harness that lists the feature `workingSettings` in `applySettings` (see "A team's working settings" in protocol.md). The root's node sets them only when every node of the org lists it. |
| `tickets` | feature | A team's tickets, for the owner's screen of all the work: `GET /api/orgs/<org>/tickets` and `GET /fed/v1/teams/<org>/<team>/tickets` (see "Tickets" in protocol.md). A node reads a team on another node only from a node that lists it. |
| `timeline` | feature | The changes of an agent's timeline, which its harness's hooks send: `POST /api/orgs/<org>/teams/<team>/agents/<name>/timeline` over loopback, or `POST /fed/v1/teams/<org>/<team>/agents/<name>/timeline` signed with the agent's key (see "Timeline" in protocol.md). A node without it answers `agency timeline send` 404. |
| `timelines` | feature | The timelines of a team's agents, for a member: `GET /api/orgs/<org>/teams/<team>/timelines` and `GET /fed/v1/teams/<org>/<team>/timelines` (see "Timeline" in protocol.md). A node without it answers both 404; a reader's node does not ask a team's node without it. |
| `unitBudgetChanges` | feature | The owner's app sets, changes or takes away a unit's weekly budget (`units[].weeklyBudgetUsd`): `POST /api/orgs/<org>/units/<unit>/budget` and `POST …/budget/clear`, which the root's node holds for `agency root-sign` as it does a target (see "A unit's budget, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; the signing also needs `unitBudgets` of every node of the org. |
| `unitBudgets` | signed field | `units[].weeklyBudgetUsd`: the weekly budget of a unit that has no plan, in an org written in units (see "Org definition" in protocol.md), and how this week stands against the budgets of the units: `GET /api/orgs/<org>/budget`. The root's node sets one only when every node of the org lists it. |
| `unitKeys` | signed field | A unit's own key: `root.delegations` (a unit, the account of the person who holds its key, the key, and quotas of units and agents) and `root.sequencer`, the key the root's node marks a unit-signed version with; the version a unit's key signs for the changes below its unit (`unit` and `sequence` beside its signature), see "A unit's own key" in protocol.md. The root's node sets a delegation or the sequencer key only when every node of the org lists it. |
| `unitNotices` | feature | The push kind `unit`: a version of the org that an agent's unit key signed and the root's node took, told to the owner in words the node wrote from the difference (see "Push notifications" in protocol.md). |
| `unitShape` | signed field | The org definition written in units: `shape`, `units`, `agents`, `head`, `people[].unit`, `people[].kind` and `seats[].unit`, and the version that moves an org to it (see "Org definition" in protocol.md). |
| `unitTargets` | signed field | `units[].targets`: a value that a KPI should reach by a date, set for a unit by the root key (see "A unit's targets" in protocol.md). |
| `viewUnchanged` | feature | A team's view read with a tag: the answer's `ETag`, and `304` with no body for a read whose `If-None-Match` is the tag of the answer (see "TeamView" in protocol.md). A reader sends the tag only to a node that lists it. |
| `webPush` | feature | A browser's Web Push subscriptions, and the notices sent to them. |
<!-- end of capabilities -->

## Checks in CI

- **Vectors:** `testdata/vectors.json` must stay byte-identical for every existing entry, so signatures and canonical JSON never drift.
- **Fixtures:** `testdata/client/` must equal what the node answers.
- **Earlier versions:** the data and fixtures of each released version are kept in `testdata/releases/<tag>/` (the newest release and the two minor releases before it), and today's code must still read them: `crates/agency-node/tests/earlier_releases.rs` starts today's node on the data directories two nodes of the release wrote (org versions and their signatures, replicas, the decision log, the configuration), and the web client's type check, the Apple apps' decoding tests, the Android app's readers and the desktop app's read of its inbox read what its node answered (`web/src/api/earlierReleases.test.ts`, `EarlierReleasesTests`, `android/client/.../EarlierReleasesTest.kt`, `desktop/crates/desktop-client/tests/earlier_releases.rs`). A difference that is known and accepted is named in the web test with its reason, and the test fails when it is gone. A job of `repo.yml`, which `main.yml` calls, fails on every push to `main` while the newest release has none kept. [releasing.md](releasing.md) says how a release is kept.
- **Bindings:** `bindings/` must equal what the Rust types generate.
- **Unknown words (Apple apps):** every enum the Swift package decodes reads a word it does not know as its own `unknown` (`OpenWireEnum`, or a decoder of its own with an `unknown` case), so that a new value never fails the whole answer and is never taken for a known one. `OpenWireEnumsGuardTests` reads the sources and fails for a decoded enum that does not, unless it is named there with why it is not a word of a node's (what the app keeps on the device for itself).
