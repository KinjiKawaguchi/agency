#!/usr/bin/env python3
"""Which checks a change needs (agency#1823).

    pick-checks.py <base> <head>      the areas the change between two commits selects, as `area=true|false` lines
    pick-checks.py --all              every area selected (a push to main)

The lines go to $GITHUB_OUTPUT of the `changes` job. The reasons (the paths that selected each area) go to standard error.

The mapping from paths to areas lives only here. It is a list of rules read from the top: the first rule a path matches decides the areas
that path selects. A path no rule matches selects every area: a file nobody thought about is never skipped. No rule leaves a path without an area: the check of
conflict markers reads every tracked file. The areas then imply each other where one is built on another (IMPLIES).

A deleted file and both names of a renamed one count as changed paths, so that moving a file out of an area still runs that area.

A few checks read files for what is in them, not for where they are: a rule of LINE_RULES selects areas when a changed file of its paths adds or removes a line of
the kind it names, so that the check runs for the changes that can break it and not for every change under the folder.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys

AREAS = ('rust', 'web', 'e2e', 'apple', 'android', 'android-protocol', 'desktop', 'desktop-words', 'desktop-on-windows', 'desktop-mutants', 'repo', 'workflows', 'mutation', 'proofs', 'proofs-rules', 'kani', 'macos', 'macos-daemon', 'apple-build', 'apple-page-tests', 'mutation-python', 'mutation-kotlin', 'apple-mutants', 'mutation-client-protocol')
EVERYTHING = frozenset(AREAS)

# The checks that build on another area's output: the end-to-end runs drive the built web client against the built node, and the desktop's
# generated words are checked against the web's whenever the desktop changes.
IMPLIES = {'web': 'e2e', 'rust': 'e2e', 'desktop': 'desktop-words'}

# What marks a line of code that only Windows compiles or runs: a platform switch, alone or with others that all have to hold (`all(windows, ...)`), or a dependency of
# the Windows target. The sources are held to DESKTOP_WINDOWS below by test_pick_checks_windows.py, which reads them for this.
WINDOWS_MARKER = re.compile(r'cfg\((?:all\([^)]*?\b)?windows\b|target_os\s*=\s*"windows"')

# What the Windows checks of the desktop build or run that the Linux checks do not: the Windows key provider (a crate that is empty on every other system), the key book's file store (its replacement of a file is Windows code), the system's notifications (a toast on Windows), voice input's recognizer (Windows' speech recognition), the sources
# that hold a Windows branch of their own, the installer with its stand-in app and its icon, the Windows-only import check, the lock the Windows build resolves, and the
# workflows that run them. A pull request that changes one of these runs the Windows checks (`desktop-on-windows`: the desktop's checks on windows-2025 and the installer), and so does
# a merge train whose pull requests changed one (a train picks by the files it changes, as a pull request does). A change to anything else of the desktop waits for Linux only, and the
# push to main (desktop-windows.yml) runs the Windows checks of it.
DESKTOP_WINDOWS = (
    'desktop/crates/desktop-cng/**',
    'desktop/crates/desktop-keybook/**',
    'desktop/crates/desktop-notify/**',
    'desktop/crates/desktop-speech/**',
    'desktop/crates/desktop-client/src/identity.rs', 'desktop/crates/desktop-client/tests/compatibility.rs', 'desktop/crates/agency-desktop/src/startup_tests.rs',
    'desktop/crates/agency-desktop/src/pair/wiring.rs',
    'desktop/release/**', 'desktop/packaging/**', 'desktop/ci/check_windows_imports.py',
    'desktop/Cargo.toml', 'desktop/Cargo.lock',
    '.github/workflows/desktop-windows.yml', '.github/workflows/desktop-windows-installer.yml', '.github/workflows/desktop-prototype.yml',
)

# Areas that a path selects besides the areas of the first rule that matches it (RULES): (the paths, the areas, why). The mutants of the Python scripts judge the changed
# lines of any script that a rule above gave to its own areas, so they cannot be one more area of each of those rules.
ALSO_RULES = (
    (DESKTOP_WINDOWS, ('desktop-on-windows',), 'what the Windows checks of the desktop build or run: they run before the merge, not after it'),
    (('scripts/ci/*.py', 'scripts/ci/check-clean-tree.sh'), ('mutation-python',),
     'a Python script of the checks, or the step that looks at the tree the mutants left: the mutants of the changed Python lines run (advisory)'),
    # The scripts the protocol crate's mutants run (mutation-client-protocol.yml): a rule above gave each its own areas.
    (('scripts/ci/mutants-in-diff.sh', 'scripts/ci/mutants_unjudged.py', 'scripts/ci/mutants_open.py', 'scripts/ci/rust-items/**'), ('mutation-client-protocol',),
     "a script the protocol crate's mutants run: they run (a survivor stops the merge)"),
    (('scripts/ci/rust-items/**',), ('rust',), 'a Rust program of the checks: the format check of the Rust files reads it'),
    # The crates of the desktop with Kani harnesses (kani-groups.json, which test_kani_groups.py holds to this rule) and the desktop's dependencies.
    (('desktop/crates/desktop-decide/**', 'desktop/Cargo.toml', 'desktop/Cargo.lock'), ('kani',),
     'a desktop crate with Kani harnesses, or its dependencies: its proofs run'),
    # The main sources of the JVM modules of the Android build (JVM_MODULES of scripts/ci/mutants_kotlin.py, which test_mutants_kotlin.py holds to this rule).
    (('android/client/src/main/kotlin/**',), ('mutation-kotlin',),
     'the Kotlin code of a JVM module of the Android build: the mutants of the changed Kotlin lines run (advisory)'),
    (('scripts/ci/mutants_kotlin.py', 'android/tools/gradle_retry.py'), ('mutation-kotlin',),
     'a script the Kotlin mutants run: their workflow runs (advisory)'),
    (tuple(f'{client}**{word}**' for client in ('web/src/', 'apple/', 'android/', 'desktop/') for word in ('unding', 'orecast', 'ubscription', 'sageWindow', 'sagewindow')),
     ('repo',), "a client's funding code: the check that no client holds the funding cut runs (scripts/ci/check_funding_cut.py reads the same files)"),
    (('apple/AgencyKit/Sources/**/*.swift',), ('apple-mutants',), 'a Swift file of the package: the mutants of the changed files run (advisory)'),
)

# What marks a line of code that only macOS compiles. The sources are held to MACOS_CODE below by test_pick_checks.py, which reads them for this.
MACOS_MARKER = re.compile(r'target_os\s*=\s*"macos"|target_vendor\s*=\s*"apple"')

# The files that hold code only macOS compiles (`cfg(target_os = "macos")`) or that reads the operating system's name: the macOS tests run when one changes.
# The sources are held to this list by test_pick_checks.py, so that a file that gains such code is named here in the pull request that adds it.
MACOS_CODE = (
    'crates/agency-adapters/Cargo.toml',
    'crates/agency-adapters/src/keychain_root_keys.rs', 'crates/agency-adapters/src/keychain_sequencer_keys.rs', 'crates/agency-adapters/src/org_versions.rs',
    'crates/agency-adapters/src/plugin_runner/descriptors.rs',
    'crates/agency-adapters/src/sequencer_keys.rs', 'crates/agency-adapters/src/usage_collector/claude_login.rs',
    'crates/agency-node/src/key_file.rs', 'crates/agency-node/src/lib.rs',
)

# Areas that a change selects by the lines it adds or removes in a file, not by the file: (the paths, a line, the areas, why). The line is searched in each added and each
# removed line of the file's diff, never in the whole file.
LINE_RULES = (
    (('crates/**/*.rs', 'crates/**/*.toml'), MACOS_MARKER, ('macos', 'repo'),
     'a line of macOS code is added or removed: the macOS tests run, and the test of the list of files that hold macOS code runs'),
    (('**/*.rs',), re.compile(r'#\[kani::proof'), ('kani',),
     'a Kani harness is added or removed: the proofs run, and their first step checks that a job runs the crate it is in (scripts/ci/kani_groups.py check)'),
    (('apple/**/*.swift',), re.compile(r'WebWords\.|web/src/i18n'), ('repo',),
     "a Swift file starts or stops reading the web's Japanese words: the test of what the iPhone tests read runs"),
)

# What a change to the protocol crates, the test vectors, the test data or the design assets reaches. The desktop client depends on none of the
# protocol crates; the files outside desktop/ that its tests read are named in rules of their own (DESKTOP_READS).
CLIENTS = ('web', 'apple', 'android')

# The files outside desktop/ that the desktop's own build and tests read: a change to one runs them.
DESKTOP_READS = ('testdata/client/**', 'testdata/about.sample.json', 'testdata/label-hidden-chars.json', 'testdata/conversation-text.json')

# The web's words the desktop generates its own from (desktop/tools/inbox-words.mjs): a change to one runs the desktop's word check, not its build.
DESKTOP_WORDS = tuple(f'web/src/i18n/{locale}/{name}.ts' for locale in ('en', 'ja') for name in ('inbox', 'shell', 'rootChanges', 'desk', 'talk', 'talkNative', 'talkRefusal', 'notices'))

# The files of words the Android tools (android/tools/*-words.mjs) read from the web client, in every language: the tools import them, and the checks of the
# Android inbox compare the generated copies with them. scripts/test/test_pick_checks_reach.py reads the tools and fails when one reads a file that is not here.
ANDROID_WORDS = ('inbox', 'shell', 'desk', 'rootChanges', 'talk', 'talkNative', 'icons', 'orgUnits', 'settingsScreen', 'settingsPlugins', 'notices', 'members', 'history', 'list', 'unitState', 'unitTasks', 'projectProgress', 'durationUnits', 'talkRefusal', 'unitBudget', 'unitGoal', 'unitTargetEditor', 'unitResults', 'outcomes', 'funding', 'costs', 'unitPerson', 'whoCard', 'unitPlugins', 'devicesPage', 'deviceRemoval', 'metrics', 'convergence', 'pagePlaces', 'teamTalk')

# The code each model of spec/ stands for, by the folder of the model: a change to that code checks the models, so that a model counts in pr-result for a
# change to what it models and not only for a change to the model (agency#2013). The rules below that select `proofs` for code read their paths from here, and
# test_pick_checks.py fails when a folder of spec/ that holds a model has no entry, when a path here names no file of the repository, or when a file it names
# does not select `proofs`.
ANDROID_APP = 'android/app/src/main/kotlin/agency/android/app/'
MODEL_CODE: dict[str, tuple[str, ...]] = {
    'owner-changes': ('crates/agency-core/src/owner_changes.rs', 'crates/agency-core/src/pending_root.rs',
                      'crates/agency-core/src/draft_approvals.rs', 'crates/agency-core/src/draft_presence.rs'),
    'claims': ('crates/agency-core/src/claims.rs', 'crates/agency-core/src/pending_root.rs'),
    'plugin-slots': ('crates/agency-adapters/src/plugin_runner/slots.rs', 'crates/agency-adapters/src/plugin_runner/process.rs',
                     'crates/agency-adapters/src/plugin_runner/reaper.rs'),
    'plugin-reads': ('crates/agency-core/src/plugins/mod.rs', 'crates/agency-core/src/plugins/reads.rs', 'crates/agency-core/src/plugins/reads/**',
                     'crates/agency-core/src/plugins/readings.rs'),
    'rule-breakings': ('crates/agency-core/src/plugins/breakings/**',),
    'rule-requests': ('crates/agency-core/src/plugins/breakings/attempt.rs', 'crates/agency-adapters/src/runtime/node_ops.rs'),
    'request-let-go': ('crates/agency-core/src/plugins/rule_requests.rs', 'crates/agency-core/src/plugins/breakings/mod.rs'),
    'seat-links': ('crates/agency-core/src/seat_links.rs',),
    'served-teams': ('crates/agency-core/src/served_teams.rs',),
    'node-outbox': ('crates/agency-core/src/outbox.rs', 'crates/agency-core/src/outbox/order.rs'),
    'decision-hand-over': ('crates/agency-core/src/decisions.rs', 'crates/agency-core/src/decisions/answering.rs',
                           'crates/agency-core/src/in_hand.rs', 'crates/agency-core/src/outbox.rs',
                           'crates/agency-adapters/src/files/applied.rs'),
    'key-move': ('apple/AgencyKit/Sources/AgencyModel/Key/KeyMover.swift',),
    'desktop-deciding': ('desktop/crates/desktop-decide/src/deciding.rs',),
    'desktop-sending': ('desktop/crates/desktop-talk/src/send.rs',),
    'answer-order': ('web/src/entities/outbox/model/entry.ts', 'apple/AgencyKit/Sources/AgencyModel/Desk/Outbox/KeptOutbox.swift', ANDROID_APP + 'decisions/DecisionOutbox.kt'),
    'android-organization-reads': (ANDROID_APP + 'admission/**',),
    'android-talk-admission': (ANDROID_APP + 'admission/**',),
    'android-signing': (ANDROID_APP + 'signing/**', ANDROID_APP + 'talk/signing/**'),
    'android-message-store': (ANDROID_APP + 'talk/outbox/**',),
    'android-message-delivery': (ANDROID_APP + 'talk/outbox/MessageDelivery.kt',),
    'android-drafts': (ANDROID_APP + 'talk/drafts/**',),
    'android-disconnect': (ANDROID_APP + 'desk/DisconnectGuard.kt', ANDROID_APP + 'desk/HostModel.kt', ANDROID_APP + 'talk/storage/**',
                           ANDROID_APP + 'talk/host/**', ANDROID_APP + 'AgencyApplication.kt'),
    'android-voice': (ANDROID_APP + 'talk/voice/**',),
}


def code_of(*models: str) -> tuple[str, ...]:
    """The paths of the code the models stand for, in the order the models name them (a path two models name is there twice, which matches the same)."""
    return tuple(path for model in models for path in MODEL_CODE[model])


# (patterns, areas, why). `*` is a part of one name, `**` any number of folders, `**/` may be none.
RULES: tuple[tuple[tuple[str, ...], tuple[str, ...], str], ...] = (
    # The steps of the Apple build are an action of their own that only apple-build.yml calls: they come before the rule for the shared steps below, which runs everything.
    (('.github/actions/build-apple-app/**',), ('apple-build', 'workflows', 'repo'), 'the steps of the Apple build: it runs, and is linted'),
    # The entry and the check workflows, the shared steps and this script decide what runs: a change to any of them runs everything.
    (('.github/workflows/pr.yml', '.github/workflows/main.yml',
      '.github/workflows/rust.yml', '.github/workflows/web.yml', '.github/workflows/apple.yml',
      '.github/workflows/e2e.yml', '.github/workflows/repo.yml', '.github/workflows/workflows.yml', '.github/actions/**', 'scripts/ci/pick-checks.py', 'scripts/ci/pr_result.py',
      'scripts/ci/pr_areas.py'),
     AREAS, 'it decides what runs'),
    (('.github/workflows/android-client.yml', '.github/workflows/android-inbox.yml'), ('android', 'workflows', 'repo'),
     'an Android check workflow: it runs, and is linted'),
    (('.github/workflows/android-protocol.yml',), ('android-protocol', 'workflows', 'repo'), 'the native protocol workflow: it runs, and is linted'),
    (('.github/workflows/desktop-prototype.yml', '.github/workflows/desktop-windows-installer.yml'), ('desktop', 'workflows', 'repo'),
     'a desktop check workflow: it runs, and is linted'),
    (('.github/workflows/desktop-words.yml',), ('desktop-words', 'workflows', 'repo'), "the desktop's word check workflow: it runs, and is linted"),
    (('.github/workflows/desktop-mutants.yml',), ('desktop-mutants', 'workflows', 'repo'), "the desktop's mutants workflow: it runs, and is linted"),
    (('.github/workflows/mutation-rust.yml',), ('mutation', 'workflows', 'repo'), 'a mutation workflow: it runs, and is linted'),
    (('.github/workflows/mutation-client-protocol.yml',), ('mutation-client-protocol', 'workflows', 'repo'), "the protocol crate's mutants' workflow: it runs, and is linted"),
    (('.github/workflows/mutation-python.yml',), ('mutation-python', 'workflows', 'repo'), "the Python mutants' workflow: it runs, and is linted"),
    (('.github/workflows/mutation-kotlin.yml',), ('mutation-kotlin', 'workflows', 'repo'), "the Kotlin mutants' workflow: it runs, and is linted"),
    (('.github/workflows/proto-kani.yml',), ('kani', 'workflows', 'repo'), "the Kani proofs' workflow: it runs, and is linted"),
    (('.github/workflows/tla-model.yml',), ('proofs', 'proofs-rules', 'workflows', 'repo'), "the TLA+ models' workflow: it runs, and is linted"),
    (('.github/workflows/macos.yml',), ('macos', 'workflows', 'repo'), 'the macOS workflow: it runs, and is linted'),
    (('.github/workflows/macos-daemon.yml',), ('macos-daemon', 'workflows', 'repo'), "the workflow of the guide's steps for the macOS daemon: it runs, and is linted"),
    (('.github/workflows/apple-build.yml',), ('apple-build', 'workflows', 'repo'), "the workflow that builds the Apple apps: it runs, and is linted"),
    (('.github/workflows/apple-mutants.yml',), ('apple-mutants', 'workflows', 'repo'), "the Apple mutants' workflow: it runs, and is linted"),
    (('.github/workflows/apple-page-tests.yml',), ('apple-page-tests', 'workflows', 'repo'), "the workflow that runs the page folder's tests on a Mac: it runs, and is linted"),
    (('.github/workflows/**',), ('workflows', 'repo'), 'a workflow: linted, and read by the release checks of the scripts'),
    (('.github/actionlint.yaml', '.github/zizmor.yml', '.github/actionlint/**'), ('workflows',), 'the settings of the workflow linters'),
    (('.github/**', '.claude/**'), ('repo',), 'repository settings, and the settings of the agents that work in it'),

    # Git attributes change how every check reads the files below them (what `git grep` skips, line endings, filters).
    (('.gitattributes', '**/.gitattributes'), AREAS, 'attributes change how every check reads the files below'),

    # Only the check of conflict markers reads these, and it reads every tracked file.
    (('CHANGELOG.md', 'LICENSE-*', 'SECURITY.md', '.gitignore', '**/.gitignore'), ('repo',), 'only the check of conflict markers reads it'),

    # Scripts.
    (('scripts/check-bindings.sh',), ('rust', 'repo'), 'compares the generated bindings with the Rust types'),
    (('scripts/check-format.sh',), ('rust', 'repo'), 'the format check of the Rust files'),
    (('scripts/ci/nextest-retry.sh', 'scripts/ci/nextest_flaky.py', 'scripts/ci/rust_test_parts.py', '.config/nextest.toml'), ('rust', 'repo'),
     'the test runner of Rust on Linux (nextest), its settings and the parts it runs in'),
    (('scripts/ci/cargo-test-retry.sh', 'scripts/ci/flaky-summary.sh'), ('rust', 'web', 'repo', 'macos'), 'the test runners of Rust (on Linux and on macOS) and web'),
    (('scripts/ci/mutants-in-diff.sh', 'scripts/ci/mutants-shards.sh', 'scripts/ci/mutants_open.py'), ('mutation', 'repo'), 'runs the Rust mutants'),
    (('scripts/ci/check_tla*', 'scripts/ci/check_tla_quint/**', 'scripts/test/test_check_tla*.py'), ('proofs', 'proofs-rules', 'repo'), 'checks the models of the proofs'),
    (('scripts/ci/mutants_unjudged.py', 'scripts/ci/rust-items/**', 'scripts/test/mutants-unjudged/**', 'scripts/test/test_mutants_unjudged_live.py'), ('mutation', 'repo'), 'finds the lines no mutant is made of'),
    (('scripts/test/mutants-second-pass/**', 'scripts/test/test_mutants_open_live.py'), ('mutation', 'repo'), 'the second pass of the Rust mutants, run with the real cargo-mutants'),
    (('scripts/ci/check-zizmor-ignores.sh', 'scripts/test/zizmor-ignores.sh', 'scripts/ci/build-actionlint.sh', 'scripts/ci/check-actionlint-patch.sh',
      'scripts/test/actionlint-patch.sh', 'scripts/test/actionlint-parallel/**'), ('workflows', 'repo'), 'run by the job that lints the workflows'),
    (('scripts/ci/check-clean-tree.sh',), ('rust', 'web', 'e2e', 'repo'), 'the last step of the Rust, web and end-to-end jobs, which looks at the tree their tests left'),
    (('scripts/ci/kani-groups.json', 'scripts/ci/kani_groups.py'), ('kani', 'repo'), 'the groups the Kani proofs run in, and the script that reads them'),
    (('scripts/ci/apple_mutants.py', 'scripts/test/test_apple_mutants.py'), ('apple-mutants', 'repo'), 'the script that picks the Swift files the Apple mutants judge, and runs Muter'),
    (('scripts/ci/page_tests.py', 'scripts/ci/page_process.py', 'scripts/ci/page_process_evidence.py', 'scripts/test/test_page_process.py', 'scripts/test/test_page_process_run.py', 'scripts/test/test_page_process_late.py', 'scripts/test/test_page_process_evidence.py', 'scripts/ci/page-test-suites.txt', 'scripts/ci/page-test-suites-ios.txt', 'scripts/test/test_page_tests.py', 'scripts/test/test_apple_page_tests_workflow.py'), ('apple-page-tests', 'repo'),
     "the lists of suites the page folder's Mac and simulator runs must see passed, and the script that reads the run for them"),
    (('scripts/ci/e2e-shards.py', 'scripts/test/test_e2e_shards.py'), ('e2e', 'repo'), 'cuts the end-to-end browser tests into the parts of equal time'),
    (('scripts/ci/check-e2e-screenshots.sh', 'scripts/test/test_check_e2e_screenshots.py'), ('e2e', 'repo'), 'a step of the end-to-end runs: the check of the screenshots taken outside the switch'),
    (('scripts/ci/install-playwright.sh', 'scripts/test/install-playwright.sh', 'scripts/ci/run-e2e-leg.sh', 'scripts/test/test_run_e2e_leg.py', 'scripts/test/test_e2e_workflow.py'),
     ('e2e', 'repo'), 'installs the browsers of the end-to-end runs and runs the legs of the browser tests'),
    (('scripts/systemd-unit.sh', 'scripts/test/systemd-holds-plugins.sh', 'scripts/test/systemd-fakes/**'), ('e2e', 'repo'),
     'a step of the end-to-end runs: a node in the system unit the script writes, with a plugin that works against it'),
    (('scripts/launchd-plist.sh', 'scripts/test/launchd-plist.sh', 'scripts/test/launchd-daemon.sh'), ('macos-daemon', 'repo'),
     "the launchd script and its tests: they also run on a Mac, with the guide's steps for the daemon"),
    (('scripts/**',), ('repo',), 'a script, tested by its own tests'),

    # The protocol and what every client reads.
    (('crates/agency-client-protocol/Cargo.toml',), ('rust', 'mutation', 'mutation-client-protocol', 'repo', 'android-protocol') + CLIENTS, 'the protocol; a test of the mutation workflow names this manifest'),
    (('crates/agency-proto/**',), ('rust', 'mutation', 'kani', 'desktop', 'android-protocol') + CLIENTS,
     'the protocol crate, which every client reads and the desktop builds (desktop-decide signs through it), and which the Kani proofs prove'),
    (('crates/agency-client-protocol/**',), ('rust', 'mutation', 'mutation-client-protocol', 'android-protocol') + CLIENTS, 'the protocol'),
    (('testdata/releases/**',), ('repo', 'rust', 'web', 'apple', 'android', 'desktop'), 'the data a release keeps: the append-only check and the tests of today against earlier releases'),
    (('testdata/vectors.json',), ('rust', 'repo', 'android-protocol') + CLIENTS, 'the test vectors, which the native protocol library is tested against'),
    (('testdata/vectors-changed.txt',), ('rust', 'repo') + CLIENTS, 'the list of the test vectors that changed'),
    (DESKTOP_READS, ('rust', 'repo', 'desktop') + CLIENTS, 'test data that the tests of every client read, the desktop\'s included'),
    (('testdata/**',), ('rust', 'repo') + CLIENTS, 'test data that the tests of every area but the desktop read'),
    (('bindings/**',), ('rust', 'web'), 'the TypeScript bindings generated from the Rust types'),
    (('design/**',), CLIENTS, 'design assets'),
    (('Cargo.toml',), ('rust', 'mutation', 'kani', 'android', 'android-protocol', 'desktop'),
     'the dependencies of the workspace, whose versions the protocol crate also takes when the desktop builds it'),
    (('Cargo.lock',), ('rust', 'mutation', 'kani', 'android', 'android-protocol'), 'the dependencies of the workspace, which the Kani proofs build'),
    (('.cargo/config.toml', '.cargo/config'), ('rust', 'mutation', 'kani', 'desktop', 'android', 'android-protocol'), 'Cargo settings, which Cargo merges into the desktop workspace, the Android build and the build of the Kani proofs'),
    (('.cargo/**',), ('rust', 'mutation'), 'the mutants settings'),
    # The rule model's own code comes first: a path two models name (breakings/mod.rs is the rule model's and the let-go model's) selects the rule model's two legs too.
    (code_of('rule-breakings'), ('rust', 'mutation', 'proofs', 'proofs-rules'), 'the Rust code of the rule model of spec/ (MODEL_CODE): its two legs run too'),
    (code_of('owner-changes', 'claims', 'plugin-slots', 'plugin-reads', 'rule-requests', 'request-let-go', 'seat-links', 'served-teams', 'node-outbox', 'decision-hand-over'), ('rust', 'mutation', 'proofs'), 'the Rust code a model of spec/ stands for (MODEL_CODE)'),
    (('crates/agency-core/src/conversations/refusal.rs',), ('rust', 'mutation', 'web', 'apple', 'desktop'),
     'the refusals the web page, the Apple apps and the desktop app name word for word: a web test, an Apple test and a desktop test read the file'),
    (MACOS_CODE, ('rust', 'mutation', 'macos'), 'code that only macOS compiles: the macOS tests run too'),
    (('crates/**',), ('rust', 'mutation'), 'the Rust workspace'),

    # Web.
    (('web/src/i18n/ja/inbox.ts', 'web/src/i18n/ja/requestText.ts', 'web/src/i18n/ja/nativeInbox.ts', 'web/src/i18n/ja/shell.ts'), ('web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'),
     "Japanese words that the Android inbox, the desktop's word check, the iPhone tests and the word check read"),
    (('web/src/i18n/*/inbox.ts', 'web/src/i18n/*/requestText.ts', 'web/src/i18n/*/nativeInbox.ts', 'web/src/i18n/*/shell.ts'), ('web', 'mutation', 'android', 'desktop-words', 'repo'),
     "words that the Android inbox, the desktop's word check and the word check read"),
    (('web/src/i18n/ja/rootChanges.ts',), ('web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'),
     "Japanese words that the Android words tools, the desktop's word check, the iPhone tests and the word check read"),
    (('web/src/i18n/*/rootChanges.ts',), ('web', 'mutation', 'android', 'desktop-words', 'repo'),
     "words that the Android words tools, the desktop's word check and the word check read"),
    (('web/src/i18n/ja/desk.ts',), ('web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'),
     "Japanese words that the Android words tools, the desktop's word check, the iPhone tests and the word check read (the desk words)"),
    (('web/src/i18n/*/desk.ts',), ('web', 'mutation', 'android', 'desktop-words', 'repo'),
     "words that the Android words tools, the desktop's word check and the word check read (the desk words)"),
    (('web/src/i18n/ja/talk.ts', 'web/src/i18n/ja/talkNative.ts', 'web/src/i18n/ja/talkRefusal.ts', 'web/src/i18n/ja/notices.ts'), ('web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'),
     "Japanese words that the Android words tools, the desktop's word check, the iPhone tests and the word check read (the talk words)"),
    (('web/src/i18n/*/talk.ts', 'web/src/i18n/*/talkNative.ts', 'web/src/i18n/*/talkRefusal.ts', 'web/src/i18n/*/notices.ts'), ('web', 'mutation', 'android', 'desktop-words', 'repo'),
     "words that the Android words tools, the desktop's word check and the word check read (the talk words)"),
    (('web/src/i18n/format.ts',), ('web', 'mutation', 'desktop-words', 'repo'), "words and their formats that the desktop's word check and the word check read"),
    (tuple(f'web/src/i18n/ja/{name}.ts' for name in ANDROID_WORDS), ('web', 'mutation', 'android', 'repo', 'apple'),
     'Japanese words that the Android words tools, the iPhone tests and the word check read'),
    (tuple(f'web/src/i18n/*/{name}.ts' for name in ANDROID_WORDS), ('web', 'mutation', 'android', 'repo'),
     'words that the Android words tools and the word check read'),
    (('web/src/icons/names.ts',), ('web', 'mutation', 'android'), 'the icon names, which the Android words tools read through the words of the icons'),
    (('web/src/i18n/ja/**',), ('web', 'mutation', 'repo', 'apple'), 'Japanese words that the iPhone tests and the word check read'),
    (('web/src/i18n/**',), ('web', 'mutation', 'repo'), 'words that the word check reads'),
    (tuple(f'web/e2e/{name}.spec.ts' for name in ('claim', 'drawings-again', 'keyKept', 'load', 'org-tree', 'page')), ('e2e', 'repo'),
     'the load test and the files that run with it in a reading, whose names a test of the script that judges the readings reads'),
    (('web/budget/firstDesk*.json',), ('web', 'repo'), 'the limits of the load, which the script that judges its readings reads'),
    (('web/e2e/**', 'web/e2e-browsers/**', 'web/e2e-names/**', 'web/e2e-nodes/**', 'web/playwright*.ts'), ('e2e',), 'the end-to-end runs'),
    (('web/public/icons/seal.svg',), ('web', 'desktop'), "the icon the desktop app's own icon is compared with"),
    (('web/public/frame/**',), ('web', 'apple', 'apple-page-tests', 'android'),
     "the page relays, whose page.html and page.js the Apple app holds a copy of and a test of its package holds to the original, and the Android inbox serves and its tests read"),
    (('web/public/claim.html', 'web/public/landing/**'), ('web', 'e2e', 'rust'), "a claim link's landing page, which the node puts together and its Rust tests read"),
    (('web/public/icons/**',), ('web',), 'icons'),
    (('web/src/theme/tokens.css',), ('web', 'mutation', 'rust'), "the app's colour tokens, which a Rust test holds the request page guide's copy to"),
    (tuple(path for path in code_of('answer-order') if path.startswith('web/')), ('web', 'mutation', 'proofs'), 'the web code a model of spec/ stands for (MODEL_CODE)'),
    (('web/src/**', 'web/mutation/**', 'web/stryker.config.json', 'web/vitest.mutation.config.ts', 'web/scripts/mutate-diff.ts'),
     ('web', 'mutation'), 'the web client and its mutants'),
    (('web/package-lock.json',), ('web', 'mutation', 'e2e'), 'the web dependencies, which the web mutants run on and whose Playwright version the browser cache is keyed by'),
    (('web/package.json', 'web/vitest.config.ts'), ('web', 'mutation'), 'the web dependencies and test settings, which the web mutants run on'),
    (('web/README.md',), ('web', 'repo'), 'a test of the end-to-end workflow reads the names of the artifacts it gives'),
    (('web/**',), ('web',), 'the web client'),

    # The clients.
    (('apple/AgencyKit/Sources/AgencyModel/Wording/JaCompatibility.swift',), ('apple', 'apple-build', 'desktop', 'repo'), 'Swift words that the desktop client and the word check read, and the apps are built with'),
    (('apple/AgencyKit/Sources/AgencyModel/Wording/**',), ('apple', 'apple-build', 'repo'), 'Swift words that the word check reads, and the apps are built with'),
    (('apple/Shared/*.lproj/Localizable.strings',), ('apple', 'apple-build', 'web', 'repo'), "Apple words that the word check reads, the apps are built with, and the web's test of the push alert's words compares"),
    (('apple/AgencyKit/Sources/AgencyWidget/WidgetWording.swift', 'apple/Shared/*.lproj/**'), ('apple', 'apple-build', 'repo'), 'Apple words that the word check reads, and the apps are built with'),
    (('apple/CHANGELOG.md',), ('repo',), 'written by the release; only the check of conflict markers reads it'),
    (('apple/AgencyKit/Sources/AgencyUI/Page/**', 'apple/AgencyKit/Package.swift'), ('apple', 'apple-build', 'apple-page-tests'), "the page folder and the package's manifest, whose WebKit tests run on a Mac"),
    (('apple/AgencyKit/Tests/*/Page*',), ('apple', 'apple-page-tests'), "the page folder's tests, which a Mac runs (those that need WebKit run nowhere else)"),
    (('apple/AgencyKit/Tests/**', 'apple/scripts/**', 'apple/testflight/**', 'apple/**/*.md'), ('apple',), 'the tests, the release scripts and the notes of the Apple apps: nothing the apps are built from'),
    ((*code_of('key-move'), *(path for path in code_of('answer-order') if path.startswith('apple/'))), ('apple', 'apple-build', 'proofs'),
     'the Swift code a model of spec/ stands for (MODEL_CODE)'),
    (('apple/**',), ('apple', 'apple-build'), 'the Apple apps and their scripts; the apps are built from it'),
    (('android/inbox/src/main/resources/agency/**',), ('android', 'web', 'repo'), "Android words that the word check reads and the web's test of the unconfirmed result compares"),
    (('android/*/src/main/res/values*/strings.xml', 'android/*/src/main/resources/agency/**'), ('android', 'repo'), 'Android words that the word check reads'),
    (('android/protocol-probe/**', 'android/protocol/consumer-rules.pro', 'android/tools/native_protocol.py', 'android/tools/native_key.py', 'android/tools/gradle_retry.py'), ('android', 'android-protocol', 'repo'),
     'what the native protocol check builds with: its probe, the rules its library keeps, and the builder and the Gradle runner it shares with the inbox'),
    (('android/tools/**',), ('android', 'repo'), 'the Android words tools, which a test of the picker reads for the web files they load'),
    (('android/release/**',), ('android', 'repo'), 'the release scripts, tested with the scripts'),
    (('android/app/tools/**',), ('android', 'repo'), 'the check of the notices on an emulator, whose tools are tested with the scripts'),
    (code_of('android-organization-reads', 'android-talk-admission'), ('android', 'proofs'), 'the code the TLA+ models of the organization reads and of the admitted conversation calls stand for'),
    (code_of('android-signing'), ('android', 'proofs'), 'the authenticated signing lifecycle'),
    (code_of('android-message-store', 'android-message-delivery'), ('android', 'proofs'), 'the signed message retention model maps to this store'),
    (code_of('android-drafts'), ('android', 'proofs'), 'the draft lifecycle model maps to this store'),
    (code_of('android-disconnect'), ('android', 'proofs'), 'the disconnect confirmation lifecycle'),
    (code_of('android-voice'), ('android', 'proofs'), 'the voice capture lifecycle'),
    (tuple(path for path in code_of('answer-order') if path.startswith('android/')), ('android', 'proofs'), 'the Android code a model of spec/ stands for (MODEL_CODE)'),
    (('android/**',), ('android',), 'the Android apps'),
    (('desktop/release/**', 'desktop/packaging/**'), ('desktop', 'repo'), 'the packaging scripts, tested with the scripts'),
    (('desktop/tools/**',), ('desktop', 'desktop-words', 'repo'), "the desktop's word generator and its check; a test of the picker reads the generator for the web files it loads"),
    (code_of('desktop-deciding', 'desktop-sending'), ('desktop', 'desktop-mutants', 'proofs'), 'the desktop code a model of spec/ stands for (MODEL_CODE)'),
    (('desktop/crates/**', 'desktop/ci/mutants.py', 'desktop/ci/client_mutants.py', 'desktop/ci/inbox_mutants.py', 'desktop/ci/decide_mutants.py',
      'desktop/ci/talk_mutants.py', 'desktop/ci/mutant_legs.py'),
     ('desktop', 'desktop-mutants'),
     "the desktop client's code and its deciding-line mutants (advisory)"),
    (('desktop/**',), ('desktop',), 'the desktop client'),

    # Documents and the model of the protocol.
    (('spec/**',), ('proofs', 'proofs-rules', 'repo'), 'the models checked by the proofs'),
    (('docs/proto-proofs.md',), ('proofs', 'proofs-rules', 'repo'), 'what the proofs cover'),
    (('docs/protocol.md',), ('rust', 'web', 'repo', 'apple'), 'read by Rust tests, by the web test of the age after which a decision is not sent, and by the Apple tests that pin a number of the protocol to its text'),
    (('docs/compatibility.md', 'docs/data.md'), ('rust', 'repo'), 'read by Rust tests (the routes, the stored files, the earlier versions)'),
    (('docs/request-page-guide.md', 'docs/request-page-examples/**'), ('rust', 'repo'), 'given by the page_guide tool and the request-page skill of agency mcp, whose Rust tests read them'),
    (('docs/**', '*.md'), ('repo',), 'documents: their translations and words are checked'),
    (('release-please-config.json', '.release-please-manifest.json', 'renovate.json'), ('repo',), 'release and dependency settings'),

)


def glob_regex(pattern: str) -> re.Pattern[str]:
    out, index = '', 0
    while index < len(pattern):
        if pattern.startswith('**/', index):
            out, index = out + '(?:.*/)?', index + 3
        elif pattern.startswith('**', index):
            out, index = out + '.*', index + 2
        elif pattern[index] == '*':
            out, index = out + '[^/]*', index + 1
        else:
            out, index = out + re.escape(pattern[index]), index + 1
    return re.compile(out + r'\Z', re.DOTALL)


COMPILED = tuple((tuple(glob_regex(p) for p in patterns), areas, why) for patterns, areas, why in RULES)


COMPILED_ALSO = tuple((tuple(glob_regex(p) for p in patterns), areas, why) for patterns, areas, why in ALSO_RULES)


def areas_of(path: str) -> tuple[frozenset[str], str]:
    """The areas one path selects and why (the first rule's, and the areas of ALSO_RULES it matches); a path no rule matches selects everything."""
    for patterns, areas, why in COMPILED:
        if any(pattern.match(path) for pattern in patterns):
            also = {area for patterns, areas, _ in COMPILED_ALSO if any(pattern.match(path) for pattern in patterns) for area in areas}
            return frozenset(areas) | also, why
    return EVERYTHING, 'no rule names it'


def pick(paths: list[str], from_lines: list[tuple[str, frozenset[str], str]] = (), train: bool = False) -> tuple[dict[str, bool], dict[str, list[str]]]:
    """For each area whether the change selects it, and the first paths that selected it. `from_lines` is what lines_selected found: (path, areas, why).
    A merge train (`train`) always selects the Kani proofs: it is the last check before main."""
    chosen: dict[str, list[str]] = {}
    if train:
        chosen['kani'] = ['a merge train (its branch is train/...): the proofs run whatever the paths']
    for path in paths:
        selected, why = areas_of(path)
        for area in selected:
            chosen.setdefault(area, []).append(f'{path} ({why})')
    for path, areas, why in from_lines:
        for area in areas:
            chosen.setdefault(area, []).append(f'{path} ({why})')
    for area, implied in IMPLIES.items():
        if area in chosen:
            chosen.setdefault(implied, []).append(f'{area} is selected ({implied} runs on its output)')
    if train and 'proofs' in chosen:
        chosen.setdefault('proofs-rules', []).append('a merge train (its branch is train/...) that runs the models runs them all: it is the last check before main')
    return {area: area in chosen for area in AREAS}, chosen


CONTROL = re.compile(r'[\x00-\x1f\x7f-\x9f\u2028\u2029]')


def printable(text: str) -> str:
    """The text with each control character written as `\\xNN`: a path that holds a newline must not start a log line of its own, where the runner reads workflow commands."""
    return CONTROL.sub(lambda found: f'\\x{ord(found.group()):02x}', text)


def lines(selected: dict[str, bool]) -> str:
    return ''.join(f'{area}={"true" if selected[area] else "false"}\n' for area in AREAS)


def git(repo: str, *args: str) -> bytes:
    return subprocess.run(
        ['git', '-C', repo, '--no-pager', *args], check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        env={**os.environ, 'GIT_NO_REPLACE_OBJECTS': '1', 'GIT_LITERAL_PATHSPECS': '1'},
    ).stdout


def merge_base(repo: str, base: str, head: str) -> str:
    for ref in (base, head):
        if ref.startswith('-'):
            raise ValueError(f'not a commit: {ref}')
    return git(repo, 'merge-base', base, head).decode().strip()


def changed_paths(repo: str, start: str, head: str) -> list[str]:
    """The paths the pull request changes: from the merge base of the two commits to the head, with renames as a deletion and an addition."""
    raw = git(repo, 'diff', '--no-ext-diff', '--no-renames', '--name-only', '-z', start, head, '--')
    return [name.decode('utf-8', 'surrogateescape') for name in raw.split(b'\0') if name]


def changed_lines_of(diff: str, path: str) -> list[str] | None:
    """The added and the removed lines of `path` in a diff of several files (no context lines), or None when the diff does not hold the file under that name."""
    header = f'diff --git a/{path} b/{path}'
    rows = diff.split('\n')
    if header not in rows:
        return None
    changed: list[str] = []
    in_hunk = False  # the `--- a/..` and `+++ b/..` rows before the first hunk are not lines of the file
    for row in rows[rows.index(header) + 1:]:
        if row.startswith('diff --git '):
            break
        in_hunk = in_hunk or row.startswith('@@')
        if in_hunk and row[:1] in ('+', '-'):
            changed.append(row[1:])
    return changed


def lines_selected(repo: str, start: str, head: str, paths: list[str]) -> list[tuple[str, frozenset[str], str]]:
    """The areas a rule of LINE_RULES selects for the changed paths it covers, by the lines each adds or removes. A file whose diff cannot be read selects its areas: never a skipped check."""
    found: list[tuple[str, frozenset[str], str]] = []
    for patterns, marker, areas, why in LINE_RULES:
        covered = [path for path in paths if any(glob_regex(pattern).match(path) for pattern in patterns)]
        if not covered:
            continue
        diff = git(repo, '-c', 'core.quotepath=false', 'diff', '--no-ext-diff', '--no-renames', '--no-color', '-U0', start, head, '--', *covered).decode('utf-8', 'replace')
        for path in covered:
            changed = changed_lines_of(diff, path)
            if changed is None or any(marker.search(line) for line in changed):
                found.append((path, frozenset(areas), why))
    return found


def is_train(branch: str) -> bool:
    """Whether the pull request's branch is a draft of the merge daemon's train (train/...), as criteria.yml reads it."""
    return branch.startswith('train/')


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description='Select the checks a change needs.')
    parser.add_argument('base', nargs='?')
    parser.add_argument('head', nargs='?')
    parser.add_argument('--all', action='store_true', help='select every area (a push to main)')
    parser.add_argument('--repo', default='.')
    args = parser.parse_args(argv)
    if args.all:
        sys.stdout.write(lines({area: True for area in AREAS}))
        return 0
    if not (args.base and args.head):
        parser.error('base and head are required unless --all is given')
    try:
        start = merge_base(args.repo, args.base, args.head)
        paths = changed_paths(args.repo, start, args.head)
        from_lines = lines_selected(args.repo, start, args.head, paths)
    except (subprocess.CalledProcessError, ValueError) as error:
        detail = error.stderr.decode(errors='replace').strip() if isinstance(error, subprocess.CalledProcessError) else str(error)
        print(f'pick-checks: cannot read the change from {args.base} to {args.head}: {detail}', file=sys.stderr)
        return 2
    selected, chosen = pick(paths, from_lines, train=is_train(os.environ.get('HEAD_REF', '')))
    sys.stdout.write(lines(selected))
    print(f'pick-checks: {len(paths)} changed paths', file=sys.stderr)
    for area in AREAS:
        if area in chosen:
            print(printable(f'  {area}: {"; ".join(chosen[area][:3])}{" ..." if len(chosen[area]) > 3 else ""}'), file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())
