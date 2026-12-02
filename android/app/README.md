# Android application host

The application requires Android 12 (API 31) or later. On older Android versions,
failed App Link verification can offer another app that declares the same host,
which could receive a sign-in code. The application floor preserves the intended
verified-link boundary for the planned sign-in flow. The inbox library remains
usable from API 26.

The permanent application ID is `io.github.kinjikawaguchi.agency`. The `:app`
module is always included. `versionName` comes from `android/version.txt`, and
`versionCode` is `major * 1000000 + minor * 1000 + patch`. Minor and patch must
fit three decimal digits; a code above the Android upload limit is rejected.

Build `:app:assembleRelease :app:bundleRelease` with an absolute disposable
`ANDROID_OUTPUT_DIR`. Artifacts are under its `gradle/app/outputs` directory.
Release builds enable code and resource shrinking and use the debug signing key
until the upload-key integration is configured. Outputs remain CI artifacts.

Sign-in and device enrollment are separate. The host's admission step is
replaceable; the Android App Links code/verifier exchange is separate protocol
work. Only debug builds can use a disposable development node, explicitly
forwarded to device loopback on ports 4700–4799. Release builds refuse all origins.
The app does not use Apple's handoff, accept a copied token or weaken the node's
admission rules.

The launcher currently declares no App Link intent filter. The admission
integration must use HTTPS on the configured node host, `android:autoVerify="true"`
and the exact `android:path="/app/callback"`. Do not claim a broader path, a path
prefix or a path pattern: `handle_all_urls` opens the app for every URL claimed by
its filter, not just sign-in callbacks.

## Startup and enrollment

Cold start displays the native home-address form without making a request,
loading the protocol library or creating a key. Connecting in a debug build reads
the inbox on the I/O dispatcher. Selection and drafts survive activity recreation; changing
the node clears them and cancels pending work. No admission credential is saved.
The address must be entered again after process death.

Adding the device explicitly creates a P-256 Android Keystore key scoped to the
normalized node origin and account id. Actual key metadata must establish
hardware custody, generated origin, signing-only SHA-256 use, and hardware-enforced
strong biometric authentication for every use. Unsupported hardware leaves the
inbox readable. The Rust facade validates the public point and derives its
identity; the private key never leaves Keystore.

The app stores only a creation reservation and the checked public key in private
preferences, with cloud backup and device transfer excluded. A missing, changed,
untracked or interrupted key cannot silently be replaced. Recovery from an interrupted creation is not
automatic. It needs an explicit device reset/re-enrollment flow before production
sign-in ships. The existing key is reused when a request is retried.

A sent request is still waiting. Only the selected org's device membership makes
it approved, and the node's assigned device id is retained. The host currently
keeps decision sending disabled. The exact `answerWith.target` readiness guard
allows 1–120 ASCII letters, digits, dots, underscores, hashes or hyphens; a future
signer must apply the same guard immediately before preparing a signature.

## App admission by build variant

Only the debug app contains `DevelopmentAdmission` and its cleartext loopback
network exceptions. It opens disposable HTTP nodes on literal IPv4 or IPv6
loopback, ports 4700–4799. The release app refuses admission for every origin
until the reviewed Android App Links exchange is implemented. No runtime setting
can enable the development adapter in release.

The release source set supplies a network security config denying all cleartext
traffic. The release admission test checks the variant's factory, absence of the
development adapter, and the config referenced by the merged manifest. Linux CI
runs it alongside the debug app tests:

```sh
android/gradlew -p android -Pcompose=true :app:testReleaseUnitTest \
  --tests agency.android.app.admission.ReleaseAdmissionTest
```

## Retained decision boundary

`DecisionOutbox` supplies the persistence and submission boundary for host
integration. It has injected signing, authorization and transport callbacks; the
launcher does not invoke it yet. A controller belongs to one admitted home node,
account and connection session. It saves a verified signed document before the
first POST, and retries that exact document with its original time and log notes.
The current write token is obtained separately for each attempt.

`FileDecisionStore` uses the app's private, backup-excluded directory. It writes
one bounded file per canonical home/account through a temporary file, file sync,
atomic replacement and directory sync. A read error is not an empty queue. Records
retain the original request, choice, comment and draft for the recent-decisions
screen after a restart. Rust verifies each retained signature and its exact
canonical document before restoration; account, route, command and response must
also match. Private keys and admission credentials never enter these records.

The node taking a decision removes its record. Final refusals, unexpected answers
and expired decisions remain available for explicit discard. No envelope more
than seven days old is sent, and restoration never renews its time. Both the
provider-key 401 sign-in response and an Access redirect retain the signed
decision until the host verifies a fresh sign-in for the same home/account.
Redirects are never followed. Submission and discard are serialized; discard
completes only after the durable record is removed and late callbacks can no
longer sign or send it. A persistence failure stops that controller from sending.

## Verification

Run `:client:test :inbox:testDebugUnitTest :app:testDebugUnitTest` and the release
tasks through the project's build gate. App tests cover offline startup and
recreation, read-only fallback, account changes and cancellation, custody and
key-loss refusals, selected-org approval, and the actual Rust identity call.
Their Linux JNA runtime is a test-only JAR; APKs use the Android AAR.

`protocol` and `protocol-probe` share the native builder and narrow R8 rules. The
probe's hosted 16 KB runtime tests exercise public-key and envelope calls after
shrinking. The release pipeline separately checks cold startup of the real app.
Software fixtures and emulator checks do not qualify physical Keystore hardware
or a biometric presence prompt; those remain device checks before signing ships.

Review captures from the host interaction tests: [setup](screenshots/setup.png),
[unpaired inbox](screenshots/inbox-unpaired.png) and
[waiting for approval](screenshots/pairing-waiting.png). They use public fixtures;
the generated captures are written to the disposable app output directory.
