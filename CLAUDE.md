# CLAUDE.md

Conventions for everyone (people and agents) working in this repository.

## Language

English is the official language of this repository: code, comments, doc comments, test names, CLI output, error messages, docs, commit messages, issues, and pull requests.

Words follow `docs/glossary.md`, the one place the project's terms are defined: code, comments, docs, issues, pull requests, and the screens' text in every language use its terms and avoid its "Do not use" words. When a change needs a new term or a different meaning, change the glossary first, in the same pull request or before it.

User-facing installation docs come in English and Japanese (`docs/install.md` is the source, `docs/install.ja.md` follows it section by section). A change to one changes the other in the same pull request. Japanese text uses the glossary's Japanese names.

`docs/data.md` says what a node keeps, where, for how long, and how to delete it, its keys, and what leaves the machine. It follows `docs/protocol.md`: a change to what a node stores, keeps, or sends changes it in the same pull request (a test checks that every file the store writes is in it).

## Public repository hygiene

This repository is public. Never write names or details that point at a specific company, customer, person, or internal event: no real organization or product names, customer identifiers, people's names, real issue numbers from other projects, internal tool names, credentials, account IDs, or local paths. Use fictional examples (`acme`, `app`, `alice`, `bob`). Read your diff for this before every push.

## Architecture

- `agency-proto` is the wire protocol: canonical JSON, signatures (Ed25519, and P-256 for device keys), envelopes, org definitions, invites. `docs/protocol.md` is the specification and `testdata/vectors.json` pins its byte-level behavior. A protocol change updates the spec, the types, and the test vectors in the same pull request.
- `agency-core` holds the domain, use cases, and ports (traits). It must not depend on infrastructure crates (tokio, axum, reqwest, filesystem). Time, randomness, storage, keys, peers, and team runtimes go through ports.
- `agency-adapters` implements the ports. `agency-node` wires adapters together and provides the CLI.
- Clients (web, iOS, desktop) talk to their home node's Client API. Clients sign decisions with device keys they hold (non-extractable where the platform allows); nodes never sign envelopes, and team nodes accept only device-signed ones. The account key stays on the node for signed reads, join requests, and adding a person's first device.
- Types shared with TypeScript are generated from the Rust types, never copied by hand.
- Config and definition structs (HostedTeam, TeamPlace, ...) are built through their constructor and its `with_` methods, never as struct literals outside their crate; a test in `agency-core` (`tests/built_through_constructors.rs`) fails if a source does.
- Clients never show a placeholder value for something the node has not answered yet: no `?? 0`, `|| 0`, `?? []` or default state standing in for a node value in a view. Until the answer comes, the region shows a loading state (a skeleton under Suspense on the web, a redacted or progress state in the Apple apps); a failed read shows its failure. A number on screen is always one the node gave, so 0 means 0.

## Workflow

- Branch from `origin/main` (`feat/...`, `fix/...`, `refactor/...`, `docs/...`, `chore/...`) and open a pull request to `main`.
- Commit messages and pull request titles follow Conventional Commits and say why the change is needed.
- Pull request body: **Why**, **What**, **How** only when the implementation needs explaining, and **Property and proof** when the change is in one of the areas of the next section. End with `Closes #N` on its own line when the pull request completes an issue.
- Attach screenshots to pull requests that change what the user sees.
- An agent never approves or rejects a deployment that waits for a required reviewer: the owner does it by hand on GitHub's web screen, and an agent says which run waits, with its link. Claude Code refuses an agent's call to the endpoint that reviews one (`.claude/settings.json`; "Who approves a deployment" in `docs/releasing.md`).
- Before opening a pull request: `cargo test`, `cargo clippy --all-targets`, and, for the web client, `npm test` and `npm run build`.
- Merging goes through the merge daemon's trains, not GitHub's merge queue. When a pull request has its reviewer's go (a comment that names its head) and its checks are green, its author adds the label `merge-ready`. The daemon tests it on top of `main`, alone or with others that are waiting (a train is one CI run on a draft pull request), and squash-merges it when that passes; a push after the go voids the go. A pull request that changes a lead-only path (`LEAD_PATHS` in the merge tools; `.github/` and `scripts/ci/` among them) is the lead's: `merge-ready` alone does not merge it. The lead reads its diff and either gives that head a go of their own, so that it rides a train, or merges it by hand, which is done only on a green train-of-one result for that head on `main`'s current head. No merge queue is turned on, but `main.yml` still listens to `merge_group`: a workflow that writes (a release, a tag, a comment, a branch) must not listen to it, since a group has not merged yet and may be thrown away.
- Security-critical code (signature checks, membership, expiry, replay protection, store-and-forward) needs tests that fail when the deciding line is removed. Check this by mutating the line before you ask for review.
- Mutation testing runs on the lines each pull request changes only for the Python scripts, for the Kotlin of the Android build's JVM modules, and for the protocol crate that has a workspace of its own (`mutation-python.yml`, `mutation-kotlin.yml`, `mutation-client-protocol.yml`): the mutants of the other Rust crates and of the web client take longer than a pull request is checked in, so a run on main takes them over (agency#3083): `mutation-nightly.yml`, once a night, judges the lines `main` changed since its last run within a budget of 600 Rust mutants and 100 web lines, the files that decide keys and signatures first, and keeps one open issue per area (a crate, the web client) that lists the lines a mutant survived and ticks each one a test catches later (agency#4922). A survivor of the Python mutants and one of the protocol crate's stops the merge: `pr-result` judges them (agency#1736, agency#3667). The Kotlin mutants only report: their check stays green and its summary names each survivor. The summary of each run names every mutant no test caught, with its file and line: read it before you ask for review. A survivor is a test to add, or a line that decides nothing: name it in `.cargo/mutants.toml`, write `// Stryker disable next-line all: <why>` above it, or, in Python, `# mutants: skip next line: <why>`, in Kotlin `// mutants: skip next line: <why>`, so that the exclusion is a line in the diff.

## Property and proof

A pull request that changes one of these areas states the property it keeps, in its body under **Property and proof**, and adds or extends a machine check that the change cannot pass without:

| Area | Proof |
| --- | --- |
| Signatures, succession, admission of a key (`agency-proto`, agent keys, claims) | A Kani harness on the production function, in `crates/agency-proto/src/proofs/` or the node's equivalent |
| A lifecycle with states and concurrent steps (claims, pending root changes, the plugin runner's slots, the outbox) | A model in `spec/`, checked by `tla-model`, with its names mapped to the code as `HeldOwnerChange.tla` does: in Quint (`SeatLinks.qnt`) when the property is a safety property, in TLA+ when it needs fairness, liveness or `ENABLED` |
| A rule over all inputs that is not worth a model (no key in any error, every text printable, an order kept) | A property test (proptest or fast-check) that generates the inputs |

The property and its bounds are written next to the proof, as `docs/proto-proofs.md` does: what is proved and what is assumed. The proof is checked by breaking the line it protects: it must fail. Screens, words, and CI scripts keep tests and mutation; a proof there costs more than it finds.
