"""The checks a change selects: the rules, the order they are read in, and the paths git reports for a change (agency#1823)."""

import contextlib
import importlib.util
import io
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[2]

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'pick-checks.py'
SPEC = importlib.util.spec_from_file_location('pick_checks', SCRIPT)
PICK = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PICK
SPEC.loader.exec_module(PICK)

CHECK_TLA_SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'check_tla.py'
CHECK_TLA_SPEC = importlib.util.spec_from_file_location('check_tla_for_picks', CHECK_TLA_SCRIPT)
CHECK_TLA = importlib.util.module_from_spec(CHECK_TLA_SPEC)
CHECK_TLA_SPEC.loader.exec_module(CHECK_TLA)

CLIENTS = {'web', 'apple', 'android'}
ALL = set(PICK.AREAS)
# The files the native protocol outputs are built from (the key of android/tools/native_key.py reads them): a change of one runs the native protocol check.
NATIVE_PROTOCOL_PATHS = (
    '.github/workflows/android-protocol.yml', 'android/protocol-probe/**', 'android/protocol/consumer-rules.pro', 'android/tools/native_protocol.py',
    'android/tools/native_key.py', 'android/tools/gradle_retry.py', 'crates/agency-proto/**', 'crates/agency-client-protocol/**', 'Cargo.toml', 'Cargo.lock',
    '.cargo/config.toml', 'testdata/vectors.json', '.github/actions/**',
)

# One path for each rule, by the reason the rule gives, and the areas it selects before the areas imply each other. Every rule has one, and a
# path is read by the first rule that matches it, so a rule that a rule above it shadows fails here.
EXAMPLES = {
    'it decides what runs': ('.github/workflows/pr.yml', ALL),
    'an Android check workflow: it runs, and is linted': ('.github/workflows/android-inbox.yml', {'android', 'workflows', 'repo'}),
    'the native protocol workflow: it runs, and is linted': ('.github/workflows/android-protocol.yml', {'android-protocol', 'workflows', 'repo'}),
    'a desktop check workflow: it runs, and is linted': ('.github/workflows/desktop-windows-installer.yml', {'desktop', 'desktop-on-windows', 'workflows', 'repo'}),
    "the desktop's word check workflow: it runs, and is linted": ('.github/workflows/desktop-words.yml', {'desktop-words', 'workflows', 'repo'}),
    "the desktop's mutants workflow: it runs, and is linted": ('.github/workflows/desktop-mutants.yml', {'desktop-mutants', 'workflows', 'repo'}),
    'a mutation workflow: it runs, and is linted': ('.github/workflows/mutation-rust.yml', {'mutation', 'workflows', 'repo'}),
    "the protocol crate's mutants' workflow: it runs, and is linted": ('.github/workflows/mutation-client-protocol.yml', {'mutation-client-protocol', 'workflows', 'repo'}),
    "the Python mutants' workflow: it runs, and is linted": ('.github/workflows/mutation-python.yml', {'mutation-python', 'workflows', 'repo'}),
    "the Kotlin mutants' workflow: it runs, and is linted": ('.github/workflows/mutation-kotlin.yml', {'mutation-kotlin', 'workflows', 'repo'}),
    'the macOS workflow: it runs, and is linted': ('.github/workflows/macos.yml', {'macos', 'workflows', 'repo'}),
    "the workflow of the guide's steps for the macOS daemon: it runs, and is linted": ('.github/workflows/macos-daemon.yml', {'macos-daemon', 'workflows', 'repo'}),
    "the launchd script and its tests: they also run on a Mac, with the guide's steps for the daemon": ('scripts/launchd-plist.sh', {'macos-daemon', 'repo'}),
    'the steps of the Apple build: it runs, and is linted': ('.github/actions/build-apple-app/action.yml', {'apple-build', 'workflows', 'repo'}),
    'the workflow that builds the Apple apps: it runs, and is linted': ('.github/workflows/apple-build.yml', {'apple-build', 'workflows', 'repo'}),
    "the Apple mutants' workflow: it runs, and is linted": ('.github/workflows/apple-mutants.yml', {'apple-mutants', 'workflows', 'repo'}),
    "the workflow that runs the page folder's tests on a Mac: it runs, and is linted": ('.github/workflows/apple-page-tests.yml', {'apple-page-tests', 'workflows', 'repo'}),
    "the lists of suites the page folder's Mac and simulator runs must see passed, and the script that reads the run for them": ('scripts/ci/page-test-suites.txt', {'apple-page-tests', 'repo'}),
    "the page folder and the package's manifest, whose WebKit tests run on a Mac": ('apple/AgencyKit/Sources/AgencyUI/Page/PageSession.swift', {'apple', 'apple-build', 'apple-page-tests', 'apple-mutants'}),
    "the page folder's tests, which a Mac runs (those that need WebKit run nowhere else)": ('apple/AgencyKit/Tests/AgencyUITests/PageRelayFilesTests.swift', {'apple', 'apple-page-tests'}),
    'the script that picks the Swift files the Apple mutants judge, and runs Muter': ('scripts/ci/apple_mutants.py', {'apple-mutants', 'repo', 'mutation-python'}),
    "the Kani proofs' workflow: it runs, and is linted": ('.github/workflows/proto-kani.yml', {'kani', 'workflows', 'repo'}),
    "the TLA+ models' workflow: it runs, and is linted": ('.github/workflows/tla-model.yml', {'proofs', 'proofs-rules', 'workflows', 'repo'}),
    'a workflow: linted, and read by the release checks of the scripts': ('.github/workflows/release.yml', {'workflows', 'repo'}),
    'the settings of the workflow linters': ('.github/zizmor.yml', {'workflows'}),
    'repository settings, and the settings of the agents that work in it': ('.github/advisory-checks', {'repo'}),
    'compares the generated bindings with the Rust types': ('scripts/check-bindings.sh', {'rust', 'repo'}),
    'the format check of the Rust files': ('scripts/check-format.sh', {'rust', 'repo'}),
    'the test runner of Rust on Linux (nextest), its settings and the parts it runs in': ('scripts/ci/rust_test_parts.py', {'rust', 'repo', 'mutation-python'}),
    'the test runners of Rust (on Linux and on macOS) and web': ('scripts/ci/flaky-summary.sh', {'rust', 'web', 'repo', 'macos'}),
    'runs the Rust mutants': ('scripts/ci/mutants-in-diff.sh', {'mutation', 'mutation-client-protocol', 'repo'}),
    'cuts the end-to-end browser tests into the parts of equal time': ('scripts/ci/e2e-shards.py', {'e2e', 'repo', 'mutation-python'}),
    'a step of the end-to-end runs: the check of the screenshots taken outside the switch': ('scripts/ci/check-e2e-screenshots.sh', {'e2e', 'repo'}),
    'a step of the end-to-end runs: a node in the system unit the script writes, with a plugin that works against it': ('scripts/test/systemd-fakes/plugin-against-the-node.sh', {'e2e', 'repo'}),
    'installs the browsers of the end-to-end runs and runs the legs of the browser tests': ('scripts/ci/install-playwright.sh', {'e2e', 'repo'}),
    'the groups the Kani proofs run in, and the script that reads them': ('scripts/ci/kani-groups.json', {'kani', 'repo'}),
    'a script, tested by its own tests': ('scripts/release/sbom.sh', {'repo'}),
    'the protocol crate, which every client reads and the desktop builds (desktop-decide signs through it), and which the Kani proofs prove':
        ('crates/agency-proto/src/lib.rs', {'rust', 'mutation', 'kani', 'desktop', 'android-protocol'} | CLIENTS),
    'the protocol': ('crates/agency-client-protocol/src/lib.rs', {'rust', 'mutation', 'mutation-client-protocol', 'android-protocol'} | CLIENTS),
    'the protocol; a test of the mutation workflow names this manifest': ('crates/agency-client-protocol/Cargo.toml', {'rust', 'mutation', 'mutation-client-protocol', 'repo', 'android-protocol'} | CLIENTS),
    'the data a release keeps: the append-only check and the tests of today against earlier releases': ('testdata/releases/v1/vectors.json', {'repo', 'rust', 'web', 'apple', 'android', 'desktop'}),
    'the test vectors, which the native protocol library is tested against': ('testdata/vectors.json', {'rust', 'repo', 'android-protocol'} | CLIENTS),
    'the list of the test vectors that changed': ('testdata/vectors-changed.txt', {'rust', 'repo'} | CLIENTS),
    "test data that the tests of every client read, the desktop's included": ('testdata/client/me.json', {'rust', 'repo', 'desktop'} | CLIENTS),
    'test data that the tests of every area but the desktop read': ('testdata/teamview.sample.json', {'rust', 'repo'} | CLIENTS),
    'the TypeScript bindings generated from the Rust types': ('bindings/Part.ts', {'rust', 'web'}),
    'design assets': ('design/icons/seal.svg', CLIENTS),
    'the dependencies of the workspace, whose versions the protocol crate also takes when the desktop builds it':
        ('Cargo.toml', {'rust', 'mutation', 'kani', 'android', 'android-protocol', 'desktop'}),
    'the dependencies of the workspace, which the Kani proofs build': ('Cargo.lock', {'rust', 'mutation', 'kani', 'android', 'android-protocol'}),
    'Cargo settings, which Cargo merges into the desktop workspace, the Android build and the build of the Kani proofs': ('.cargo/config.toml', {'rust', 'mutation', 'kani', 'desktop', 'android', 'android-protocol'}),
    'the mutants settings': ('.cargo/mutants.toml', {'rust', 'mutation'}),
    'the Rust code a model of spec/ stands for (MODEL_CODE)': ('crates/agency-adapters/src/plugin_runner/slots.rs', {'rust', 'mutation', 'proofs'}),
    'the Rust code of the rule model of spec/ (MODEL_CODE): its two legs run too': ('crates/agency-core/src/plugins/breakings/mod.rs', {'rust', 'mutation', 'proofs', 'proofs-rules'}),
    'the Swift code a model of spec/ stands for (MODEL_CODE)': ('apple/AgencyKit/Sources/AgencyModel/Key/KeyMover.swift', {'apple', 'apple-build', 'apple-mutants', 'proofs'}),
    'the web code a model of spec/ stands for (MODEL_CODE)': ('web/src/entities/outbox/model/entry.ts', {'web', 'mutation', 'proofs'}),
    'the desktop code a model of spec/ stands for (MODEL_CODE)': ('desktop/crates/desktop-decide/src/deciding.rs', {'desktop', 'desktop-mutants', 'proofs', 'kani'}),
    'the code the TLA+ models of the organization reads and of the admitted conversation calls stand for': ('android/app/src/main/kotlin/agency/android/app/admission/browser/AdmittedHomeNode.kt', {'android', 'proofs'}),
    'the refusals the web page, the Apple apps and the desktop app name word for word: a web test, an Apple test and a desktop test read the file': ('crates/agency-core/src/conversations/refusal.rs', {'rust', 'mutation', 'web', 'apple', 'desktop'}),
    'attributes change how every check reads the files below': ('web/.gitattributes', set(PICK.AREAS)),
    'run by the job that lints the workflows': ('scripts/test/zizmor-ignores.sh', {'workflows', 'repo'}),
    'the last step of the Rust, web and end-to-end jobs, which looks at the tree their tests left': ('scripts/ci/check-clean-tree.sh', {'rust', 'web', 'e2e', 'repo', 'mutation-python'}),
    'finds the lines no mutant is made of': ('scripts/ci/rust-items/src/main.rs', {'mutation', 'mutation-client-protocol', 'repo', 'rust'}),
    'the second pass of the Rust mutants, run with the real cargo-mutants': ('scripts/test/mutants-second-pass/a/src/lib.rs.txt', {'mutation', 'repo'}),
    'code that only macOS compiles: the macOS tests run too': ('crates/agency-node/src/key_file.rs', {'rust', 'mutation', 'macos'}),
    'the Rust workspace': ('crates/agency-core/src/lib.rs', {'rust', 'mutation'}),
    "Japanese words that the Android inbox, the desktop's word check, the iPhone tests and the word check read": ('web/src/i18n/ja/shell.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'}),
    "words that the Android inbox, the desktop's word check and the word check read": ('web/src/i18n/en/inbox.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo'}),
    "Japanese words that the Android words tools, the desktop's word check, the iPhone tests and the word check read": ('web/src/i18n/ja/rootChanges.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'}),
    "words that the Android words tools, the desktop's word check and the word check read": ('web/src/i18n/en/rootChanges.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo'}),
    "Japanese words that the Android words tools, the desktop's word check, the iPhone tests and the word check read (the desk words)": ('web/src/i18n/ja/desk.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'}),
    "words that the Android words tools, the desktop's word check and the word check read (the desk words)": ('web/src/i18n/en/desk.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo'}),
    "Japanese words that the Android words tools, the desktop's word check, the iPhone tests and the word check read (the talk words)": ('web/src/i18n/ja/talk.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo', 'apple'}),
    "words that the Android words tools, the desktop's word check and the word check read (the talk words)": ('web/src/i18n/en/talkRefusal.ts', {'web', 'mutation', 'android', 'desktop-words', 'repo'}),
    "words and their formats that the desktop's word check and the word check read": ('web/src/i18n/format.ts', {'web', 'mutation', 'desktop-words', 'repo'}),
    'Japanese words that the Android words tools, the iPhone tests and the word check read': ('web/src/i18n/ja/icons.ts', {'web', 'mutation', 'android', 'repo', 'apple'}),
    'words that the Android words tools and the word check read': ('web/src/i18n/en/icons.ts', {'web', 'mutation', 'android', 'repo'}),
    'the icon names, which the Android words tools read through the words of the icons': ('web/src/icons/names.ts', {'web', 'mutation', 'android'}),
    'Japanese words that the iPhone tests and the word check read': ('web/src/i18n/ja/budget.ts', {'web', 'mutation', 'repo', 'apple'}),
    'words that the word check reads': ('web/src/i18n/en/budget.ts', {'web', 'mutation', 'repo'}),
    'the load test and the files that run with it in a reading, whose names a test of the script that judges the readings reads': ('web/e2e/load.spec.ts', {'e2e', 'repo'}),
    'the limits of the load, which the script that judges its readings reads': ('web/budget/firstDeskWarmMs.json', {'web', 'repo'}),
    'the end-to-end runs': ('web/e2e/screenshots.spec.ts', {'e2e'}),
    'a test of the end-to-end workflow reads the names of the artifacts it gives': ('web/README.md', {'web', 'repo'}),
    "the icon the desktop app's own icon is compared with": ('web/public/icons/seal.svg', {'web', 'desktop'}),
    "the page relays, whose page.html and page.js the Apple app holds a copy of and a test of its package holds to the original, and the Android inbox serves and its tests read": ('web/public/frame/page.js', {'web', 'apple', 'apple-page-tests', 'android'}),
    "a claim link's landing page, which the node puts together and its Rust tests read": ('web/public/landing/claim.js', {'web', 'e2e', 'rust'}),
    'icons': ('web/public/icons/mark.svg', {'web'}),
    "the app's colour tokens, which a Rust test holds the request page guide's copy to": ('web/src/theme/tokens.css', {'web', 'mutation', 'rust'}),
    'the web client and its mutants': ('web/src/app/shell.ts', {'web', 'mutation'}),
    'the web dependencies and test settings, which the web mutants run on': ('web/package.json', {'web', 'mutation'}),
    'the web dependencies, which the web mutants run on and whose Playwright version the browser cache is keyed by': ('web/package-lock.json', {'web', 'mutation', 'e2e'}),
    'the web client': ('web/tsconfig.json', {'web'}),
    'Swift words that the desktop client and the word check read, and the apps are built with': ('apple/AgencyKit/Sources/AgencyModel/Wording/JaCompatibility.swift', {'apple', 'apple-build', 'apple-mutants', 'desktop', 'repo'}),
    'Swift words that the word check reads, and the apps are built with': ('apple/AgencyKit/Sources/AgencyModel/Wording/Ja.swift', {'apple', 'apple-build', 'apple-mutants', 'repo'}),
    'Apple words that the word check reads, and the apps are built with': ('apple/Shared/ja.lproj/InfoPlist.strings', {'apple', 'apple-build', 'repo'}),
    "Apple words that the word check reads, the apps are built with, and the web's test of the push alert's words compares": ('apple/Shared/ja.lproj/Localizable.strings', {'apple', 'apple-build', 'web', 'repo'}),
    'Android words that the word check reads': ('android/app/src/main/res/values-ja/strings.xml', {'android', 'repo'}),
    "Android words that the word check reads and the web's test of the unconfirmed result compares": ('android/inbox/src/main/resources/agency/inbox/ja.json', {'android', 'web', 'repo'}),
    'what the native protocol check builds with: its probe, the rules its library keeps, and the builder and the Gradle runner it shares with the inbox':
        ('android/tools/native_protocol.py', {'android', 'android-protocol', 'repo'}),
    'the Android words tools, which a test of the picker reads for the web files they load': ('android/tools/inbox-words.mjs', {'android', 'repo'}),
    'written by the release; only the check of conflict markers reads it': ('apple/CHANGELOG.md', {'repo'}),
    'the tests, the release scripts and the notes of the Apple apps: nothing the apps are built from': ('apple/scripts/test/run.sh', {'apple'}),
    'the Apple apps and their scripts; the apps are built from it': ('apple/App/Main.swift', {'apple', 'apple-build'}),
    'the release scripts, tested with the scripts': ('android/release/test/run.sh', {'android', 'repo'}),
    'the check of the notices on an emulator, whose tools are tested with the scripts': ('android/app/tools/notices_adb.py', {'android', 'repo'}),
    'the authenticated signing lifecycle': ('android/app/src/main/kotlin/agency/android/app/signing/SigningOperation.kt', {'android', 'proofs'}),
    'the draft lifecycle model maps to this store': ('android/app/src/main/kotlin/agency/android/app/talk/drafts/FileMessageDraftStore.kt', {'android', 'proofs'}),
    'the signed message retention model maps to this store': ('android/app/src/main/kotlin/agency/android/app/talk/outbox/FileMessageStore.kt', {'android', 'proofs'}),
    'the disconnect confirmation lifecycle': ('android/app/src/main/kotlin/agency/android/app/desk/DisconnectGuard.kt', {'android', 'proofs'}),
    'the voice capture lifecycle': ('android/app/src/main/kotlin/agency/android/app/talk/voice/VoiceCapture.kt', {'android', 'proofs'}),
    'the Android code a model of spec/ stands for (MODEL_CODE)': ('android/app/src/main/kotlin/agency/android/app/decisions/DecisionOutbox.kt', {'android', 'proofs'}),
    'the Android apps': ('android/app/src/main/AndroidManifest.xml', {'android'}),
    'the packaging scripts, tested with the scripts': ('desktop/packaging/make.sh', {'desktop', 'desktop-on-windows', 'repo'}),
    "the desktop's word generator and its check; a test of the picker reads the generator for the web files it loads": ('desktop/tools/inbox-words.mjs', {'desktop', 'desktop-words', 'repo'}),
    "the desktop client's code and its deciding-line mutants (advisory)": ('desktop/crates/desktop-client/src/lib.rs', {'desktop', 'desktop-mutants'}),
    'the desktop client': ('desktop/README.md', {'desktop'}),
    'the models checked by the proofs': ('spec/owner-changes/HeldOwnerChange.tla', {'proofs', 'proofs-rules', 'repo'}),
    'what the proofs cover': ('docs/proto-proofs.md', {'proofs', 'proofs-rules', 'repo'}),
    'read by Rust tests, by the web test of the age after which a decision is not sent, and by the Apple tests that pin a number of the protocol to its text': ('docs/protocol.md', {'rust', 'web', 'repo', 'apple'}),
    'read by Rust tests (the routes, the stored files, the earlier versions)': ('docs/data.md', {'rust', 'repo'}),
    'given by the page_guide tool and the request-page skill of agency mcp, whose Rust tests read them': ('docs/request-page-examples/screen-mock.html', {'rust', 'repo'}),
    'checks the models of the proofs': ('scripts/ci/check_tla.py', {'proofs', 'proofs-rules', 'repo', 'mutation-python'}),
    'documents: their translations and words are checked': ('docs/install.ja.md', {'repo'}),
    'release and dependency settings': ('renovate.json', {'repo'}),
    'only the check of conflict markers reads it': ('LICENSE-MIT', {'repo'}),
}


def proofs_areas_of(model):
    """The areas that run the shards of check_tla.py the configurations of a model of spec/ are in: `proofs-rules` for the two legs of the rule model, `proofs` for every other shard."""
    configs = [config for directory, _, config in CHECK_TLA.MODELS if directory.split('/')[0] == model]
    assert configs, f'{model} has no configuration in MODELS of check_tla.py'
    rule_legs = {CHECK_TLA.SEPARATE[shard] for shard in ('rule-breakings', 'rule-breakings-node')}
    return {'proofs-rules' if config in rule_legs else 'proofs' for config in configs}


def selected(*paths):
    flags, _ = PICK.pick(list(paths))
    return {area for area, on in flags.items() if on}


class RulesTest(unittest.TestCase):
    def test_every_rule_has_an_example_and_every_example_is_read_by_its_rule(self):
        reasons = [why for _, _, why in PICK.RULES]
        self.assertEqual(sorted(reasons), sorted(EXAMPLES), 'a rule without an example, or an example of no rule')
        for why, (path, areas) in EXAMPLES.items():
            with self.subTest(why):
                got, reason = PICK.areas_of(path)
                self.assertEqual((set(got), reason), (areas, why), f'{path} is read by another rule')

    def test_every_file_of_the_relay_folder_selects_the_apple_and_android_checks_that_use_it(self):
        # The Apple app holds a copy of page.html and page.js; the Android inbox packs the web's own two files as its assets (android/inbox/build.gradle.kts).
        for path in ('web/public/frame/page.html', 'web/public/frame/page.js', 'web/public/frame/mock.html', 'web/public/frame/mock.js'):
            with self.subTest(path):
                self.assertEqual(selected(path), {'web', 'apple', 'apple-page-tests', 'android', 'e2e'})

    def test_both_android_signing_paths_select_their_lifecycle_proof(self):
        for path in ('android/app/src/main/kotlin/agency/android/app/signing/SigningOperation.kt',
                     'android/app/src/main/kotlin/agency/android/app/talk/signing/MessageSigner.kt'):
            with self.subTest(path):
                self.assertEqual(selected(path), {'android', 'proofs'})

    def test_talk_retirement_host_and_storage_select_the_lifecycle_proof(self):
        for path in ('android/app/src/main/kotlin/agency/android/app/desk/HostModel.kt',
                     'android/app/src/main/kotlin/agency/android/app/talk/storage/HostTalkStorage.kt',
                     'android/app/src/main/kotlin/agency/android/app/talk/host/HostMessages.kt',
                     'android/app/src/main/kotlin/agency/android/app/AgencyApplication.kt'):
            with self.subTest(path):
                self.assertEqual(selected(path), {'android', 'proofs'})

    def test_voice_capture_sources_select_the_lifecycle_proof(self):
        for name in ('VoiceCapture.kt', 'AndroidVoiceFactory.kt', 'TextRecognitionListener.kt'):
            with self.subTest(name):
                self.assertEqual(selected('android/app/src/main/kotlin/agency/android/app/talk/voice/' + name),
                                 {'android', 'proofs'})

    def test_a_rule_names_only_known_areas(self):
        for patterns, areas, why in PICK.RULES:
            with self.subTest(why):
                self.assertTrue(set(areas) <= ALL)
                self.assertTrue(patterns)

    def test_every_area_can_be_selected_alone_by_some_path_except_those_that_build_on_another(self):
        for area in PICK.AREAS:
            if area in PICK.IMPLIES.values():
                continue
            with self.subTest(area):
                self.assertTrue(any(area in areas for _, areas, _ in PICK.RULES))

    def test_one_area_per_kind_of_change(self):
        self.assertEqual(selected('web/src/app/shell.ts'), {'web', 'e2e', 'mutation'})
        self.assertEqual(selected('crates/agency-core/src/lib.rs'), {'rust', 'e2e', 'mutation'})
        self.assertEqual(selected('apple/App/Main.swift'), {'apple', 'apple-build'})
        self.assertEqual(selected('android/app/build.gradle.kts'), {'android'})
        self.assertEqual(selected('desktop/Cargo.toml'), {'desktop', 'desktop-words', 'desktop-on-windows', 'kani'})
        self.assertEqual(selected('docs/security.md'), {'repo'})
        self.assertEqual(selected('web/e2e/a.spec.ts'), {'e2e'})
        self.assertEqual(selected('web/e2e-names/a.spec.ts'), {'e2e'})
        self.assertEqual(selected('.github/workflows/release.yml'), {'workflows', 'repo'})

    def test_the_scripts_of_the_rust_mutation_run_select_the_mutation_area(self):
        self.assertEqual(selected('scripts/ci/mutants-shards.sh'), {'mutation', 'repo'})
        self.assertEqual(selected('scripts/ci/mutants-in-diff.sh'), {'mutation', 'mutation-client-protocol', 'repo'})

    def test_the_scripts_the_protocol_crates_mutants_run_select_them_besides_the_areas_their_own_rule_gives(self):
        for path in ('scripts/ci/mutants-in-diff.sh', 'scripts/ci/mutants_unjudged.py', 'scripts/ci/mutants_open.py', 'scripts/ci/rust-items/src/main.rs'):
            with self.subTest(path):
                self.assertIn('mutation-client-protocol', selected(path))
        self.assertEqual(selected('scripts/ci/mutants-in-diff.sh'), {'mutation', 'mutation-client-protocol', 'repo'})

    def test_what_the_protocol_crates_mutants_do_not_run_does_not_select_them(self):
        for path in ('scripts/ci/mutants-shards.sh', 'crates/agency-core/src/lib.rs', 'crates/agency-proto/src/lib.rs', '.cargo/mutants.toml', '.github/workflows/mutation-rust.yml',
                     'scripts/ci/mutants_python.py', 'web/src/app/shell.ts', 'docs/security.md'):
            with self.subTest(path):
                self.assertNotIn('mutation-client-protocol', selected(path))

    def test_a_python_script_of_the_checks_selects_its_mutants_besides_the_areas_its_own_rule_gives(self):
        self.assertEqual(selected('scripts/ci/mutants_python.py'), {'repo', 'mutation-python'})
        self.assertEqual(selected('scripts/ci/rust_test_parts.py'), {'rust', 'e2e', 'repo', 'mutation-python'})
        self.assertEqual(selected('scripts/ci/check-clean-tree.sh'), {'rust', 'web', 'e2e', 'repo', 'mutation-python'})

    def test_a_swift_file_of_the_package_selects_the_apple_mutants_besides_the_areas_its_own_rule_gives(self):
        for path in ('apple/AgencyKit/Sources/AgencyModel/Funding/WindowForecast.swift', 'apple/AgencyKit/Sources/Foo.swift',
                     'apple/AgencyKit/Sources/AgencyUI/Settings/PluginsSettingsPage.swift'):
            with self.subTest(path):
                self.assertIn('apple-mutants', selected(path))

    def test_what_is_not_a_swift_file_of_the_packages_sources_selects_no_apple_mutants(self):
        for path in ('apple/AgencyKit/Tests/AgencyModelTests/Funding/WindowForecastTests.swift', 'apple/App/Mac/MacApp.swift', 'apple/AgencyKit/Package.swift',
                     'apple/AgencyKit/Sources/AgencyModel/notes.md', 'docs/apple.md', 'web/src/main.tsx'):
            with self.subTest(path):
                self.assertNotIn('apple-mutants', selected(path))

    def test_the_apple_mutants_script_and_its_tests_select_the_apple_mutants(self):
        self.assertEqual(selected('scripts/ci/apple_mutants.py'), {'apple-mutants', 'repo', 'mutation-python'})
        self.assertEqual(selected('scripts/test/test_apple_mutants.py'), {'apple-mutants', 'repo'})

    def test_the_kotlin_of_a_jvm_module_selects_its_mutants_and_an_android_module_or_a_test_does_not(self):
        self.assertEqual(selected('android/client/src/main/kotlin/agency/android/client/Api.kt'), {'android', 'mutation-kotlin'})
        for path in ('android/client/src/test/kotlin/agency/android/client/ApiTest.kt', 'android/inbox/src/main/kotlin/agency/android/Inbox.kt',
                     'android/client/build.gradle.kts', 'android/app/src/main/kotlin/agency/android/Main.kt'):
            with self.subTest(path):
                self.assertNotIn('mutation-kotlin', selected(path))
        self.assertEqual(selected('scripts/ci/mutants_kotlin.py'), {'repo', 'mutation-python', 'mutation-kotlin'})
        self.assertIn('mutation-kotlin', selected('android/tools/gradle_retry.py'))

    def test_a_clients_funding_code_runs_the_check_that_no_client_holds_the_funding_cut(self):
        for path in ('web/src/funding/projection.ts', 'web/src/pages/org-chart/ui/tabs/budget/Subscriptions.tsx', 'apple/AgencyKit/Sources/AgencyModel/Funding/WindowForecast.swift',
                     'android/inbox/src/main/kotlin/agency/android/organization/budget/FundingModel.kt', 'desktop/crates/app/src/usagewindow.rs',
                     'web/src/pages/org-chart/ui/Forecast.tsx'):
            with self.subTest(path):
                self.assertIn('repo', selected(path))
        self.assertEqual(selected('web/src/funding/forecast.ts'), {'web', 'e2e', 'mutation', 'repo'})

    def test_every_file_the_funding_check_reads_selects_it(self):
        spec = importlib.util.spec_from_file_location('check_funding_cut', ROOT / 'scripts' / 'ci' / 'check_funding_cut.py')
        guard = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(guard)
        tracked = subprocess.run(['git', 'ls-files', *guard.CLIENTS], cwd=ROOT, capture_output=True, text=True, check=True).stdout.splitlines()
        read = [path for path in tracked if guard.is_checked(path)]
        self.assertTrue(read, 'the check reads no file')
        for path in read:
            with self.subTest(path):
                self.assertIn('repo', selected(path))

    def test_the_python_mutants_run_for_no_test_no_shell_script_and_no_script_outside_the_checks(self):
        for path in ('scripts/test/test_pr_result.py', 'scripts/test/ci-scripts.sh', 'scripts/ci/pick-checks.sh', 'scripts/check-bindings.sh', 'scripts/ci/rust-items/src/main.rs',
                     'scripts/ci/sub/other.py', 'web/scripts/mutate-diff.ts', 'desktop/ci/mutants.py'):
            with self.subTest(path):
                self.assertNotIn('mutation-python', selected(path))

    def test_the_apps_are_built_for_a_file_they_are_built_from_and_not_for_a_test_a_script_or_a_note(self):
        for path in ('apple/App/Main.swift', 'apple/Mac/AgencyMacApp.swift', 'apple/NotificationService/NotificationService.swift', 'apple/Widgets/DeskWidget.swift',
                     'apple/AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift', 'apple/AgencyKit/Package.swift',
                     'apple/AgencyKit/Package.resolved', 'apple/project.yml', 'apple/Config/Shared.xcconfig', 'apple/Shared/ja.lproj/Localizable.strings'):
            with self.subTest(path=path):
                self.assertIn('apple-build', selected(path))
        for path in ('apple/AgencyKit/Tests/AgencyUITests/DeskScreenTests.swift', 'apple/scripts/testflight.sh', 'apple/scripts/test/run.sh',
                     'apple/testflight/what-to-test.ja.txt', 'apple/CHANGELOG.md', 'apple/NOTES.md', 'crates/agency-proto/src/lib.rs', 'web/src/i18n/ja/inbox.ts', 'docs/apple.md'):
            with self.subTest(path=path):
                self.assertNotIn('apple-build', selected(path))

    def test_a_web_only_change_runs_no_rust_apple_android_or_desktop(self):
        picked = selected('web/src/app/shell.ts', 'web/src/components/Row.tsx')
        self.assertFalse(picked & {'rust', 'apple', 'android', 'desktop', 'proofs'})

    def test_a_protocol_change_runs_every_client_that_reads_the_protocol_and_the_proofs(self):
        picked = selected('crates/agency-proto/src/envelope.rs')
        self.assertEqual(picked, ALL - {'workflows', 'repo', 'macos', 'macos-daemon', 'desktop-mutants', 'desktop-on-windows', 'apple-build', 'apple-page-tests', 'apple-mutants', 'mutation-python', 'mutation-kotlin', 'mutation-client-protocol', 'proofs', 'proofs-rules'}, 'the desktop builds agency-proto (desktop-decide); the TLA+ models do not read it')
        self.assertNotIn('desktop', selected('crates/agency-client-protocol/src/lib.rs'), 'the desktop builds no other crate of the repository')

    def test_the_kani_proofs_run_for_what_they_read_and_for_nothing_else(self):
        for path in ('crates/agency-proto/src/proofs/succession.rs', 'crates/agency-proto/Cargo.toml', 'Cargo.lock', 'Cargo.toml', '.cargo/config.toml',
                     'scripts/ci/kani-groups.json', 'scripts/ci/kani_groups.py', '.github/workflows/proto-kani.yml', '.github/actions/setup-rust/action.yml'):
            with self.subTest(path=path):
                self.assertIn('kani', selected(path))
        for path in ('spec/owner-changes/HeldOwnerChange.tla', '.github/workflows/tla-model.yml', 'scripts/ci/check_tla.py', 'docs/proto-proofs.md',
                     'crates/agency-core/src/claims.rs', 'crates/agency-client-protocol/src/lib.rs', 'web/src/app/shell.ts', 'docs/install.md',
                     'android/app/src/main/kotlin/agency/android/app/talk/outbox/FileMessageStore.kt', 'scripts/test/test_kani_groups.py'):
            with self.subTest(path=path):
                self.assertNotIn('kani', selected(path))

    def test_the_tla_models_run_for_their_own_inputs_and_not_for_the_protocol_crate(self):
        self.assertIn('proofs', selected('spec/owner-changes/HeldOwnerChange.tla'))
        self.assertIn('proofs', selected('android/app/src/main/kotlin/agency/android/app/talk/outbox/FileMessageStore.kt'))
        self.assertNotIn('proofs', selected('crates/agency-proto/src/envelope.rs'))

    def test_the_protocol_crate_reads_no_other_crate_of_the_workspace_so_that_the_proofs_need_no_other_path(self):
        manifest = (ROOT / 'crates' / 'agency-proto' / 'Cargo.toml').read_text()
        dependencies = manifest.split('[dependencies]')[1].split('\n[')[0]
        self.assertEqual(re.findall(r'^agency[-\w]*', dependencies, re.MULTILINE), [], 'a crate that agency-proto reads is an input of the Kani proofs: select kani for its files')

    def test_a_merge_train_runs_the_kani_proofs_whatever_it_changes(self):
        flags, chosen = PICK.pick(['docs/install.md'], train=True)
        self.assertTrue(flags['kani'])
        self.assertIn('a merge train', chosen['kani'][0])
        flags, _ = PICK.pick(['docs/install.md'])
        self.assertFalse(flags['kani'])
        self.assertTrue(PICK.is_train('train/2026-12-07-0500'))
        for branch in ('', 'feat/train/x', 'trains/x', 'Train/x', 'docs/train'):
            with self.subTest(branch=branch):
                self.assertFalse(PICK.is_train(branch))

    def test_every_crate_the_desktop_builds_from_outside_desktop_runs_the_desktop_checks(self):
        # Read from the manifests, so that a new path dependency cannot leave the desktop out of the checks of the code it builds.
        outside = set()
        for manifest in (ROOT / 'desktop' / 'crates').glob('*/Cargo.toml'):
            for target in re.findall(r'path\s*=\s*"([^"]+)"', manifest.read_text()):
                crate = (manifest.parent / target).resolve()
                if not crate.is_relative_to(ROOT / 'desktop'):
                    outside.add(crate)
        self.assertIn(ROOT / 'crates' / 'agency-proto', outside, 'the manifests are read')
        for crate in sorted(outside):
            relative = crate.relative_to(ROOT).as_posix()
            with self.subTest(relative):
                self.assertIn('desktop', selected(f'{relative}/src/lib.rs'))
                self.assertIn('desktop', selected(f'{relative}/Cargo.toml'))
                if '.workspace = true' in (crate / 'Cargo.toml').read_text():
                    self.assertIn('desktop', selected('Cargo.toml'), 'it takes versions from the root workspace')

    def test_the_vectors_reach_every_client_but_the_desktop_one(self):
        self.assertTrue(CLIENTS <= selected('testdata/vectors.json'))
        self.assertNotIn('desktop', selected('testdata/vectors.json'))

    # What the desktop client reads (a Cargo workspace of its own below desktop/, whose one crate of the repository is agency-proto), and what it does not.
    # The web's words it generates its own from run its word check instead (test_the_web_words_the_desktop_generates_from_run_only_its_word_check).
    DESKTOP_READS = (
        'desktop/crates/desktop-client/src/lib.rs', 'testdata/client/me.json', 'testdata/about.sample.json', 'testdata/label-hidden-chars.json',
        'web/public/icons/seal.svg', 'apple/AgencyKit/Sources/AgencyModel/Wording/JaCompatibility.swift', '.cargo/config.toml',
        'crates/agency-proto/src/lib.rs', 'Cargo.toml',
    )
    DESKTOP_DOES_NOT_READ = (
        'crates/agency-client-protocol/src/lib.rs', 'Cargo.lock', 'testdata/vectors.json', 'testdata/secret-texts.json', 'design/icons/seal.svg',
        'web/src/i18n/en/desk.ts', 'web/src/i18n/ja/budget.ts', 'web/src/i18n/unreachableSentence.test.ts', 'web/public/icons/mark.svg',
        'apple/AgencyKit/Sources/AgencyModel/Wording/JaFailure.swift', 'web/src/app/shell.ts',
    )

    def test_the_desktop_client_runs_for_what_it_reads_and_for_nothing_else(self):
        for path in self.DESKTOP_READS:
            with self.subTest(path):
                self.assertIn('desktop', selected(path))
        for path in self.DESKTOP_DOES_NOT_READ:
            with self.subTest(path):
                self.assertNotIn('desktop', selected(path))

    def test_the_desktop_builds_only_for_its_own_files_and_the_files_its_tests_read(self):
        for path in ('desktop/crates/desktop-client/src/lib.rs', '.github/workflows/desktop-prototype.yml', 'testdata/client/me.json',
                     'testdata/about.sample.json', 'testdata/label-hidden-chars.json', 'web/public/icons/seal.svg', 'apple/AgencyKit/Sources/AgencyModel/Wording/JaCompatibility.swift',
                     'crates/agency-proto/src/lib.rs'):
            with self.subTest(path):
                self.assertIn('desktop', selected(path))
        for path in ('crates/agency-client-protocol/src/lib.rs', 'testdata/vectors.json', 'testdata/teamview.sample.json', 'design/icons/seal.svg',
                     'web/public/icons/inbox.svg', 'web/src/i18n/en/inbox.ts', 'web/src/i18n/ja/budget.ts', 'apple/AgencyKit/Sources/AgencyModel/Wording/Ja.swift'):
            with self.subTest(path):
                self.assertNotIn('desktop', selected(path))

    def test_the_deciding_line_mutants_run_only_for_the_desktops_code_and_their_scripts(self):
        for path in ('desktop/crates/agency-desktop/src/main.rs', 'desktop/crates/desktop-inbox/tests/explanation.rs', 'desktop/ci/mutants.py',
                     'desktop/ci/client_mutants.py', 'desktop/ci/inbox_mutants.py', 'desktop/ci/decide_mutants.py', 'desktop/ci/talk_mutants.py', 'desktop/ci/mutant_legs.py',
                     '.github/workflows/desktop-mutants.yml'):
            with self.subTest(path):
                self.assertIn('desktop-mutants', selected(path))
        for path in ('desktop/README.md', 'desktop/ci/smoke.py', 'desktop/ci/screenshots.sh', 'desktop/packaging/make.sh', 'desktop/tools/inbox-words.mjs',
                     'testdata/client/me.json', 'web/src/i18n/en/inbox.ts', '.github/workflows/desktop-prototype.yml', '.github/workflows/desktop-captures.yml'):
            with self.subTest(path):
                self.assertNotIn('desktop-mutants', selected(path))

    def test_the_device_removal_words_check_the_android_settings_in_both_languages(self):
        for locale in ('en', 'ja'):
            with self.subTest(locale=locale):
                self.assertIn('android', selected(f'web/src/i18n/{locale}/deviceRemoval.ts'))

    def test_the_member_page_reads_role_words_from_the_participant_card(self):
        for locale in ('en', 'ja'):
            with self.subTest(locale=locale):
                self.assertEqual(selected(f'web/src/i18n/{locale}/whoCard.ts'),
                                 selected(f'web/src/i18n/{locale}/unitPerson.ts'))

    def test_the_inbox_exports_its_word_files_to_the_same_clients(self):
        for locale in ('en', 'ja'):
            for name in ('requestText', 'nativeInbox'):
                with self.subTest(locale=locale, name=name):
                    self.assertEqual(selected(f'web/src/i18n/{locale}/{name}.ts'),
                                     selected(f'web/src/i18n/{locale}/inbox.ts'))

    def test_the_web_words_the_desktop_generates_from_run_only_its_word_check(self):
        for path in PICK.DESKTOP_WORDS + ('web/src/i18n/format.ts',):
            with self.subTest(path):
                self.assertIn('desktop-words', selected(path))
                self.assertNotIn('desktop', selected(path))
        self.assertIn('desktop-words', selected('desktop/tools/inbox-words.mjs'))
        self.assertIn('desktop-words', selected('desktop/crates/desktop-words/src/labels.rs'), 'a change to the desktop checks its words too')
        self.assertNotIn('desktop-words', selected('web/src/i18n/en/budget.ts', 'web/src/i18n/en/teamTalk.ts'))

    def test_the_web_words_named_for_the_desktop_are_the_ones_its_generator_reads(self):
        root = Path(__file__).resolve().parents[2]
        source = (root / 'desktop' / 'tools' / 'inbox-words.mjs').read_text()
        read = {f'web/src/i18n/{locale}/{name}.ts' for name in re.findall(r'src/i18n/\$\{locale\}/(\w+)\.ts', source) for locale in ('en', 'ja')}
        self.assertEqual(len(read), 16, 'the generator reads eight files of each language')
        self.assertEqual(read, set(PICK.DESKTOP_WORDS))

    def test_the_end_to_end_runs_follow_the_web_client_and_the_node_they_drive(self):
        self.assertIn('e2e', selected('web/src/a.ts'))
        self.assertIn('e2e', selected('crates/agency-node/src/lib.rs'))
        self.assertNotIn('e2e', selected('apple/App/Main.swift', 'android/app/a.kt', 'desktop/a.rs', 'docs/a.md'))

    def test_the_entry_and_the_check_workflows_the_shared_steps_and_the_picker_select_everything(self):
        names = ['pr', 'main', 'rust', 'web', 'apple', 'e2e', 'repo', 'workflows']
        for path in [f'.github/workflows/{name}.yml' for name in names] + ['.github/actions/rust/action.yml', 'scripts/ci/pick-checks.py', 'scripts/ci/pr_result.py']:
            with self.subTest(path):
                self.assertEqual(selected(path), ALL)

    def test_any_other_workflow_selects_only_the_linters_and_the_script_checks(self):
        self.assertEqual(selected('.github/workflows/release.yml', '.github/workflows/weekly-flaky.yml'), {'workflows', 'repo'})

    def test_a_path_no_rule_names_selects_everything(self):
        self.assertEqual(selected('tools/new-thing/run.sh'), ALL)
        self.assertEqual(selected('web/src/a.ts', 'Makefile'), ALL)

    def test_a_path_only_the_conflict_marker_check_reads_selects_it(self):
        self.assertEqual(selected('LICENSE-APACHE', 'SECURITY.md', 'CHANGELOG.md', 'web/.gitignore'), {'repo'})
        self.assertEqual(selected('SECURITY.md', 'docs/install.md'), {'repo'})

    def test_no_rule_leaves_a_path_without_an_area(self):
        self.assertEqual([rule[2] for rule in PICK.RULES if not rule[1]], [])

    def test_no_changed_path_selects_nothing(self):
        self.assertEqual(selected(), set())

    def test_only_the_rule_models_own_code_and_spec_run_its_two_legs(self):
        for path in ('crates/agency-core/src/plugins/breakings/attempt.rs', 'crates/agency-core/src/plugins/breakings/mod.rs', 'crates/agency-core/src/plugins/breakings/rules.rs'):
            with self.subTest(path):
                self.assertTrue({'proofs', 'proofs-rules'} <= selected(path))
        for path in ('crates/agency-core/src/owner_changes.rs', 'crates/agency-core/src/plugins/rule_requests.rs', 'crates/agency-core/src/seat_links.rs',
                     'android/app/src/main/kotlin/agency/android/app/signing/SigningOperation.kt', 'desktop/crates/desktop-decide/src/deciding.rs',
                     'apple/AgencyKit/Sources/AgencyModel/Key/KeyMover.swift'):
            with self.subTest(path):
                picked = selected(path)
                self.assertIn('proofs', picked)
                self.assertNotIn('proofs-rules', picked, 'the legs of the rule model check spec/rule-breakings only')
        self.assertTrue({'proofs', 'proofs-rules'} <= selected('spec/rule-breakings/RuleBreakings.tla'))

    def test_what_selects_everything_selects_every_shard_of_the_models(self):
        for path in ('.github/workflows/pr.yml', '.github/workflows/main.yml', '.github/actions/setup-rust/action.yml', 'scripts/ci/pick-checks.py',
                     'scripts/ci/pr_areas.py', 'a/file/no/rule/names.xyz'):
            with self.subTest(path):
                self.assertEqual(selected(path), ALL)
        for path in ('scripts/ci/check_tla.py', '.github/workflows/tla-model.yml', 'spec/vendor/Anything.tla', 'docs/proto-proofs.md'):
            with self.subTest(path):
                self.assertTrue({'proofs', 'proofs-rules'} <= selected(path), 'the checker, its workflow and the shared modules run the models as a whole')

    def test_a_merge_train_that_runs_the_models_runs_every_shard(self):
        flags, why = PICK.pick(['crates/agency-core/src/owner_changes.rs'], train=True)
        self.assertTrue(flags['proofs'] and flags['proofs-rules'])
        self.assertIn('proofs-rules', why)
        flags, _ = PICK.pick(['web/src/app/shell.ts'], train=True)
        self.assertFalse(flags['proofs'] or flags['proofs-rules'], 'a train that picks no model runs none')
        flags, _ = PICK.pick(['crates/agency-core/src/owner_changes.rs'])
        self.assertFalse(flags['proofs-rules'], 'a pull request does not run the rule model for another model\'s code')

    def test_the_first_rule_a_path_matches_decides(self):
        self.assertEqual(selected('testdata/releases/v1/a.json'), {'repo', 'rust', 'web', 'e2e', 'apple', 'android', 'desktop', 'desktop-words'})  # the desktop, which testdata/** does not pick
        self.assertEqual(selected('apple/CHANGELOG.md'), {'repo'})
        self.assertEqual(selected('web/src/i18n/ja/budget.ts'), {'web', 'e2e', 'mutation', 'repo', 'apple'})
        self.assertEqual(selected('docs/proto-proofs.md'), {'proofs', 'proofs-rules', 'repo'})

    def test_the_iphone_tests_read_the_japanese_words_of_the_web_client(self):
        for name in ('tickets', 'desk', 'icons', 'evaluation', 'inbox'):
            with self.subTest(name):
                self.assertIn('apple', selected(f'web/src/i18n/{name}.ts'.replace('i18n/', 'i18n/ja/')))
        self.assertNotIn('apple', selected('web/src/i18n/en/tickets.ts'))

    def test_the_rust_tests_read_the_protocol_and_data_documents(self):
        self.assertIn('rust', selected('docs/protocol.md'))
        self.assertIn('rust', selected('docs/data.md'))
        self.assertIn('rust', selected('docs/compatibility.md'))

    def test_the_tests_of_today_against_earlier_releases_run_on_the_data_a_release_adds(self):
        self.assertTrue({'rust', 'web', 'apple', 'android', 'desktop'} <= selected('testdata/releases/v0.9.0/client/teams.json'))

    def test_the_web_mutants_run_on_a_dependency_or_a_test_setting(self):
        for path in ('web/package.json', 'web/package-lock.json', 'web/vitest.config.ts'):
            with self.subTest(path):
                self.assertIn('mutation', selected(path))

    def test_the_end_to_end_runs_run_when_the_lock_file_of_the_web_client_changes_since_the_browser_cache_is_keyed_by_it(self):
        self.assertIn('e2e', selected('web/package-lock.json'))

    def test_the_code_the_models_stand_for_runs_the_models(self):
        for path in ('crates/agency-core/src/owner_changes.rs', 'crates/agency-core/src/pending_root.rs', 'crates/agency-core/src/claims.rs',
                     'crates/agency-adapters/src/plugin_runner/slots.rs', 'crates/agency-adapters/src/plugin_runner/process.rs',
                     'crates/agency-core/src/plugins/reads.rs', 'crates/agency-core/src/plugins/reads/due.rs', 'crates/agency-core/src/seat_links.rs'):
            with self.subTest(path):
                self.assertEqual(selected(path), {'rust', 'mutation', 'proofs', 'e2e'})
        self.assertEqual(selected('scripts/test/test_check_tla.py'), {'proofs', 'proofs-rules', 'repo'})
        self.assertEqual(selected('crates/agency-core/src/units.rs'), {'rust', 'mutation', 'e2e'}, 'the rest of the crate does not run the model')

    def test_each_workflow_the_entry_calls_for_an_area_selects_that_area_when_it_changes(self):
        for area, workflows in {
            'android': ('android-client', 'android-inbox'),
            'android-protocol': ('android-protocol',),
            'desktop': ('desktop-prototype', 'desktop-windows-installer'),
            'desktop-words': ('desktop-words',),
            'mutation': ('mutation-rust',),
            'kani': ('proto-kani',),
            'proofs': ('tla-model',),
        }.items():
            for workflow in workflows:
                with self.subTest(workflow=workflow):
                    also = {'proofs-rules'} if area == 'proofs' else {'desktop-on-windows'} if area == 'desktop' else set()
                    self.assertEqual(selected(f'.github/workflows/{workflow}.yml') - {PICK.IMPLIES.get(area)}, {area, 'workflows', 'repo'} | also)

    def test_the_native_protocol_check_is_picked_by_the_files_that_build_its_outputs_and_by_no_other_android_change(self):
        for path in NATIVE_PROTOCOL_PATHS:
            with self.subTest(path):
                sample = path.replace('**', 'x/y.z') if '**' in path else path
                self.assertIn('android-protocol', selected(sample))
        for path in ('android/app/A.kt', 'android/inbox/src/main/kotlin/A.kt', 'android/build.gradle.kts', 'android/tools/inbox-words.mjs', 'web/src/i18n/en/inbox.ts',
                     'web/src/i18n/ja/desk.ts', 'web/src/icons/names.ts', 'testdata/vectors-changed.txt', 'android/release/test/run.sh', 'apple/App/Main.swift'):
            with self.subTest(path):
                self.assertNotIn('android-protocol', selected(path))

    def test_a_file_that_holds_macos_code_runs_the_macos_tests_and_the_rest_of_the_crates_do_not(self):
        for path in PICK.MACOS_CODE:
            with self.subTest(path):
                self.assertEqual(selected(path), {'rust', 'e2e', 'mutation', 'macos'})
        for path in ('crates/agency-node/src/main.rs', 'crates/agency-adapters/src/lib.rs', 'crates/agency-core/src/lib.rs', 'crates/agency-node/tests/about.rs'):
            with self.subTest(path):
                self.assertNotIn('macos', selected(path))
        self.assertEqual(selected('web/src/app/shell.ts', 'docs/install.md'), {'web', 'e2e', 'mutation', 'repo'})

    def test_a_change_to_what_decides_the_picks_runs_the_macos_tests_too(self):
        self.assertIn('macos', selected('.github/workflows/pr.yml'))
        self.assertIn('macos', selected('scripts/ci/pick-checks.py'))

    def test_every_source_with_macos_code_is_named_in_the_list_that_selects_the_macos_tests(self):
        root = Path(__file__).resolve().parents[2]
        marker = PICK.MACOS_MARKER
        found = [path for path in (root / 'crates').rglob('*') if path.suffix in ('.rs', '.toml') and 'target' not in path.relative_to(root).parts]
        holding = sorted(str(path.relative_to(root)) for path in found if marker.search(path.read_text(errors='replace')))
        self.assertTrue(holding, 'no source holds macOS code: this check reads nothing')
        self.assertEqual([path for path in holding if 'macos' not in PICK.areas_of(path)[0]], [], 'it holds macOS code, and a change to it does not run the macOS tests')

    def test_the_proofs_script_selects_the_proofs(self):
        self.assertEqual(selected('scripts/ci/check_tla.py', 'scripts/ci/check_tla_test.py'), {'proofs', 'proofs-rules', 'repo', 'mutation-python'})

    def test_a_control_character_in_what_is_printed_is_written_out(self):
        self.assertEqual(PICK.printable('web/src/x\n::set-output name=rust::false'), 'web/src/x\\x0a::set-output name=rust::false')
        self.assertEqual(PICK.printable('a\r\x1b[0m\x85b'), 'a\\x0d\\x1b[0m\\x85b')
        self.assertEqual(PICK.printable('plain/path.ts'), 'plain/path.ts')

    def test_a_reason_names_the_path_that_selected_an_area(self):
        _, why = PICK.pick(['web/src/a.ts', 'docs/a.md'])
        self.assertEqual(why['repo'], ['docs/a.md (documents: their translations and words are checked)'])
        self.assertEqual(why['e2e'], ['web is selected (e2e runs on its output)'])
        self.assertNotIn('rust', why)

    def test_the_output_is_one_line_for_each_area_in_a_fixed_order(self):
        flags, _ = PICK.pick(['docs/a.md'])
        text = PICK.lines(flags)
        self.assertEqual(text.splitlines(), [f'{area}={"true" if area == "repo" else "false"}' for area in PICK.AREAS])
        self.assertTrue(text.endswith('\n'))


class GlobTest(unittest.TestCase):
    def test_a_star_is_a_part_of_one_name(self):
        pattern = PICK.glob_regex('web/*.ts')
        self.assertTrue(pattern.match('web/a.ts'))
        self.assertFalse(pattern.match('web/src/a.ts'))
        self.assertFalse(pattern.match('web/a.tsx'))

    def test_two_stars_are_any_number_of_folders(self):
        pattern = PICK.glob_regex('web/**')
        self.assertTrue(pattern.match('web/a'))
        self.assertTrue(pattern.match('web/src/deep/a.ts'))
        self.assertFalse(pattern.match('webx/a'))

    def test_two_stars_and_a_slash_may_be_no_folder(self):
        pattern = PICK.glob_regex('**/.gitignore')
        self.assertTrue(pattern.match('.gitignore'))
        self.assertTrue(pattern.match('a/b/.gitignore'))
        self.assertFalse(pattern.match('a/.gitignore.bak'))

    def test_a_dot_is_a_dot_and_the_pattern_must_match_the_whole_path(self):
        self.assertFalse(PICK.glob_regex('Cargo.toml').match('Cargoxtoml'))
        self.assertFalse(PICK.glob_regex('Cargo.toml').match('crates/Cargo.toml'))
        self.assertFalse(PICK.glob_regex('Cargo.toml').match('Cargo.toml.bak'))

        self.assertEqual(selected('crates/agency-adapters/src/plugin_runner/limits.rs'), {'rust', 'mutation', 'e2e'}, 'the rest of the runner does not run the models')
        self.assertEqual(selected('apple/AgencyKit/Sources/AgencyModel/Key/KeyMover.swift'), {'apple', 'apple-build', 'apple-mutants', 'proofs'})
        self.assertEqual(selected('apple/AgencyKit/Sources/AgencyModel/Desk/Outbox/KeptOutbox.swift'), {'apple', 'apple-build', 'apple-mutants', 'proofs'})
        self.assertEqual(selected('desktop/crates/desktop-decide/src/deciding.rs'), {'desktop', 'desktop-words', 'desktop-mutants', 'proofs', 'kani'})


class RepositoryTest(unittest.TestCase):
    def test_every_file_of_this_repository_is_read_by_a_rule(self):
        root = Path(__file__).resolve().parents[2]
        try:
            names = subprocess.run(['git', '-C', str(root), 'ls-files', '-z'], check=True, capture_output=True).stdout.split(b'\0')
        except (subprocess.CalledProcessError, FileNotFoundError):
            self.skipTest('not a git checkout')
        unread = [name.decode() for name in names if name and PICK.areas_of(name.decode())[1] == 'no rule names it']
        self.assertEqual(unread[:10], [], 'add a rule for a new kind of file, so that it selects what it needs and not everything')

    def test_every_model_of_spec_names_the_code_it_stands_for_and_that_code_runs_the_models(self):
        try:
            raw = subprocess.run(['git', '-C', str(ROOT), 'ls-files', '-z'], check=True, capture_output=True).stdout.split(b'\0')
        except (subprocess.CalledProcessError, FileNotFoundError):
            self.skipTest('not a git checkout')
        names = [name.decode() for name in raw if name]
        folders = {Path(name).parts[1] for name in names if name.startswith('spec/') and name.endswith(('.tla', '.qnt')) and not name.startswith('spec/vendor/')}
        self.assertEqual(sorted(folders - set(PICK.MODEL_CODE)), [], 'name the code a new model stands for in MODEL_CODE of pick-checks.py')
        self.assertEqual(sorted(set(PICK.MODEL_CODE) - folders), [], 'a folder of MODEL_CODE holds no model')
        for model, patterns in PICK.MODEL_CODE.items():
            for pattern in patterns:
                with self.subTest(model=model, pattern=pattern):
                    matched = [name for name in names if PICK.glob_regex(pattern).fullmatch(name)]
                    self.assertTrue(matched, f'{pattern} names no file of the repository')
                    required = proofs_areas_of(model)
                    self.assertEqual([name for name in matched if not required <= PICK.areas_of(name)[0]], [],
                                     f'a rule above shadows the one that runs the models, or the code does not pick {sorted(required)}, the shards of its configurations')


TESTS = re.compile(r'(^|/)(tests?|[A-Za-z]*Tests?)/|\.test\.tsx?$|_tests?\.rs$|/tests\.rs$|Tests?\.(swift|kt)$|/(Fixtures?|WebWords)\.swift$')
CHECKED_BY = {'crates': 'rust', 'web': 'web', 'apple': 'apple', 'android': 'android', 'desktop': 'desktop'}
PATH_IN_CODE = re.compile(r"""["'`]((?:\.\./)+[A-Za-z0-9_./-]+|(?:docs|testdata|web|crates|bindings|design|apple|android|desktop|spec)/[A-Za-z0-9_./-]+)["'`]""")


class ReadsAcrossAreasTest(unittest.TestCase):
    """A rule table written by hand cannot see what a test reads from another area, so this reads the tests."""

    def test_a_test_that_reads_a_file_of_another_area_runs_when_that_file_changes(self):
        root = Path(__file__).resolve().parents[2]
        try:
            raw = subprocess.run(['git', '-C', str(root), 'ls-files', '-z'], check=True, capture_output=True).stdout.split(b'\0')
        except (subprocess.CalledProcessError, FileNotFoundError):
            self.skipTest('not a git checkout')
        names = [name.decode() for name in raw if name]
        tracked = set(names)
        folders = {name.rsplit('/', 1)[0] for name in names if '/' in name} | {'/'.join(name.split('/')[:depth]) for name in names for depth in range(1, 4)}
        reads, missed = 0, set()
        for name in names:
            area = CHECKED_BY.get(name.split('/')[0])
            if area is None or not TESTS.search(name) or not name.endswith(('.rs', '.ts', '.tsx', '.swift', '.kt')):
                continue
            for line in (root / name).read_text(errors='ignore').splitlines():
                if line.strip().startswith(('//', '*', '/*', '#')):
                    continue
                for found in PATH_IN_CODE.finditer(line):
                    path = os.path.normpath(os.path.join(os.path.dirname(name), found.group(1))) if found.group(1).startswith('../') else found.group(1)
                    path = path.rstrip('/')
                    if (path not in tracked and path not in folders) or path.split('/')[0] == name.split('/')[0]:
                        continue
                    reads += 1
                    picked = selected(path if path in tracked else path + '/x')
                    if area not in picked:
                        missed.add(f'{name} (checked by {area}) reads {path}, which selects {sorted(picked)}')
        self.assertGreater(reads, 20, 'the scan found no reads, so it proves nothing')
        self.assertEqual(sorted(missed)[:10], [], 'a check that reads a file of another area must be selected when it changes: add the area to that file\'s rule')


class SymlinkTest(unittest.TestCase):
    def test_no_tracked_path_is_a_symbolic_link(self):
        """Changing what a link points at changes a file under another name, which the rules would read by the link's own path."""
        root = Path(__file__).resolve().parents[2]
        try:
            listing = subprocess.run(['git', '-C', str(root), 'ls-files', '-s', '-z'], check=True, capture_output=True).stdout
        except (subprocess.CalledProcessError, FileNotFoundError):
            self.skipTest('not a git checkout')
        links = [entry.split(b'\t', 1)[1].decode() for entry in listing.split(b'\0') if entry.startswith(b'120000')]
        self.assertEqual(links, [], 'a symbolic link is tracked: decide what its path and its target select, then allow it here')


class ChangeTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.repo = Path(self.directory.name)
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.name', 'Test')
        self.git('config', 'user.email', 'test@example.test')
        self.git('config', 'commit.gpgsign', 'false')

    def git(self, *args):
        return subprocess.run(['git', '-C', str(self.repo), *args], check=True, capture_output=True, text=True).stdout.strip()

    def write(self, name, text='x\n'):
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def commit(self, message):
        self.git('add', '-A')
        self.git('commit', '-q', '-m', message)
        return self.git('rev-parse', 'HEAD')

    def run_main(self, *args):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = PICK.main(['--repo', str(self.repo), *args])
        return code, out.getvalue(), err.getvalue()

    def picked(self, base, head):
        code, out, _ = self.run_main(base, head)
        self.assertEqual(code, 0)
        return {line.split('=')[0] for line in out.splitlines() if line.endswith('=true')}

    def test_an_added_and_a_changed_file_select_their_areas(self):
        self.write('web/src/a.ts')
        self.write('docs/a.md')
        base = self.commit('base')
        self.write('web/src/a.ts', 'y\n')
        self.write('apple/App/Main.swift')
        head = self.commit('change')
        self.assertEqual(self.picked(base, head), {'web', 'e2e', 'mutation', 'apple', 'apple-build'})

    def test_a_deleted_file_still_selects_its_area(self):
        self.write('android/app/A.kt')
        self.write('docs/a.md')
        base = self.commit('base')
        (self.repo / 'android/app/A.kt').unlink()
        head = self.commit('delete')
        self.assertEqual(self.picked(base, head), {'android'})

    def test_a_rename_selects_the_area_it_left_and_the_one_it_entered(self):
        self.write('crates/agency-core/src/a.rs', 'fn a() {}\n' * 20)
        base = self.commit('base')
        (self.repo / 'docs').mkdir()
        self.git('mv', 'crates/agency-core/src/a.rs', 'docs/a.md')
        head = self.commit('rename')
        self.assertEqual(self.picked(base, head), {'rust', 'e2e', 'mutation', 'repo'})

    def test_only_what_the_branch_changed_counts_not_what_the_base_gained_since(self):
        self.write('docs/a.md')
        fork = self.commit('fork')
        self.git('switch', '-q', '-c', 'topic')
        self.write('web/src/a.ts')
        head = self.commit('topic')
        self.git('switch', '-q', 'main')
        self.write('android/app/A.kt')
        base = self.commit('main moved')
        self.assertEqual(self.picked(base, head), {'web', 'e2e', 'mutation'})
        self.assertNotEqual(base, fork)

    def test_a_path_with_a_space_or_a_newline_is_read_whole(self):
        self.write('docs/a.md')
        base = self.commit('base')
        self.write('web/src/with space.ts')
        self.write('web/src/two\nlines.ts')
        head = self.commit('odd names')
        code, out, err = self.run_main(base, head)
        self.assertEqual(code, 0)
        self.assertIn('2 changed paths', err)
        self.assertIn('web=true', out)
        self.assertNotIn('repo=true', out)

    def test_a_path_with_a_newline_cannot_start_a_log_line_of_its_own(self):
        self.write('docs/a.md')
        base = self.commit('base')
        self.write('web/src/x\n::set-output name=rust::false')
        head = self.commit('hostile name')
        code, out, err = self.run_main(base, head)
        self.assertEqual(code, 0)
        self.assertEqual([line for line in err.splitlines() if line.startswith('::')], [])
        self.assertIn('web/src/x\\x0a::set-output name=rust::false', err)
        self.assertEqual(out.splitlines()[0], 'rust=false')

    def test_an_unchanged_head_selects_nothing(self):
        self.write('docs/a.md')
        base = self.commit('base')
        code, out, _ = self.run_main(base, base)
        self.assertEqual(code, 0)
        self.assertNotIn('true', out)

    def test_a_commit_git_cannot_find_is_an_error_not_a_quiet_pass(self):
        self.write('docs/a.md')
        base = self.commit('base')
        code, out, err = self.run_main(base, '0' * 40)
        self.assertEqual((code, out), (2, ''))
        self.assertIn('cannot read the change', err)

    def test_an_argument_that_looks_like_an_option_is_refused(self):
        self.write('docs/a.md')
        base = self.commit('base')
        code, out, err = self.run_main('--', '-oops', base)
        self.assertEqual((code, out), (2, ''))
        self.assertIn('not a commit', err)

    def test_the_reasons_go_to_standard_error_and_the_areas_to_standard_output(self):
        self.write('docs/a.md')
        base = self.commit('base')
        self.write('docs/b.md')
        head = self.commit('docs')
        code, out, err = self.run_main(base, head)
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines()[:3], ['rust=false', 'web=false', 'e2e=false'])
        self.assertIn('repo: docs/b.md (documents: their translations and words are checked)', err)

    def test_the_branch_of_a_train_in_the_environment_selects_the_kani_proofs_of_a_change_that_would_not(self):
        self.write('README.md')
        base = self.commit('base')
        self.write('docs/b.md')
        head = self.commit('docs')
        for branch, wanted in (('train/2026-12-07-0500', 'true'), ('docs/b', 'false'), ('', 'false')):
            with self.subTest(branch=branch):
                with unittest.mock.patch.dict(os.environ, {'HEAD_REF': branch}):
                    code, out, _ = self.run_main(base, head)
                self.assertEqual(code, 0)
                self.assertIn(f'kani={wanted}', out.splitlines())

    def test_all_selects_every_area_without_reading_a_repository(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(PICK.main(['--all']), 0)
        self.assertEqual(out.getvalue().splitlines(), [f'{area}=true' for area in PICK.AREAS])

    def test_a_missing_base_or_head_is_a_usage_error(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as stop:
            PICK.main(['only-one'])
        self.assertEqual(stop.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
