# Android application host

The application requires Android 12 (API 31) or later. On older Android versions,
failed App Link verification can offer another app that declares the same host,
which could receive a sign-in code. The application floor preserves the intended
verified-link boundary for sign-in. The inbox library remains
usable from API 26.

The permanent application ID is `io.github.kinjikawaguchi.agency`. The `:app`
module is always included. `versionName` comes from `android/version.txt`, and
`versionCode` is `major * 1000000 + minor * 1000 + patch`. Minor and patch must
fit three decimal digits; a code above the Android upload limit is rejected.

Build `:app:assembleRelease :app:bundleRelease` with an absolute disposable
`ANDROID_OUTPUT_DIR`. Artifacts are under its `gradle/app/outputs` directory.
Release builds enable code and resource shrinking and use the debug signing key
until the upload-key integration is configured. Outputs remain CI artifacts.

Sign-in and device enrollment are separate. Production admission uses the
Android App Links code/verifier exchange and a protected credential store. Only
debug builds can use a disposable development node, explicitly forwarded to
loopback on ports 4700–4799. The app does not use Apple's handoff, accept a copied
token or weaken the node's admission rules.

The build-time `AGENCY_ANDROID_APP_LINK_HOST` setting selects one exact HTTPS
host. It comes from the environment or untracked `android/local.properties`;
see [release settings](../../docs/releasing.md#android-app-link-host). When unset,
the callback activity and production admission are disabled. The manifest claims
only `https://<host>/app/callback`, with `autoVerify`, never a wildcard, path prefix
or custom scheme. Android must report the host verified and link handling enabled
before sign-in starts or a callback is accepted.

The host opens the system browser with a browser selector and keeps the random
state and verifier only in memory. The callback activity accepts ACTION_VIEW
only, then checks the exact callback and active state before starting redemption.
These checks do not prove browser delivery: another app can construct an Intent,
and a referrer or explicit component is not caller authentication. Unrelated,
expired, duplicate and post-process-death callbacks cannot redeem a code. A valid
callback returns to the existing app task without replacing its host session.

## Startup and enrollment

Cold start displays the native home-address form without making a request,
loading the protocol library or creating a key. Connecting reads the inbox on the I/O dispatcher after admission. Selection and drafts survive activity recreation; changing
the node clears them and cancels pending work. The address must be entered again after process death; a protected credential
can then be reused. Back from the waiting connection form cancels the pending
sign-in. The browser attempt also ends after ten minutes.

Adding the device explicitly creates a P-256 Android Keystore key scoped to the
normalized node origin and account id. Actual key metadata must establish
hardware custody, generated origin, signing-only SHA-256 use, and hardware-enforced
strong biometric authentication for every use. Unsupported hardware leaves the
inbox readable. The Rust facade validates the public point and derives its
identity; the private key never leaves Keystore.

For enrollment the app stores a creation reservation and the checked public key in private
preferences, with cloud backup and device transfer excluded. A missing, changed,
untracked or interrupted key cannot silently be replaced. Recovery from an interrupted creation is not
automatic. It needs an explicit device reset/re-enrollment flow before production
sign-in ships. The existing key is reused when a request is retried.

A sent request is still waiting. Only the selected org's device membership makes
it approved, and the node's assigned device id is retained. The host enables
signing only for approved orgs. The exact `answerWith.target` readiness guard
allows 1–120 ASCII letters, digits, dots, underscores, hashes or hyphens and is
checked again against a fresh request before signing.

## App admission by build variant

Only the debug app contains `DevelopmentAdmission` and its cleartext loopback
network exceptions. It opens disposable HTTP nodes on literal IPv4 or IPv6
loopback, ports 4700–4799. The release app requires verified HTTPS admission to
its configured host. No runtime setting can enable the development adapter in
release, and an unconfigured release refuses every origin.

The release source set supplies a network security config denying all cleartext
traffic. The release admission test checks the variant's factory, absence of the
development adapter, and the config referenced by the merged manifest. Linux CI
runs it alongside the debug app tests:

```sh
android/gradlew -p android -Pcompose=true :app:testReleaseUnitTest \
  --tests agency.android.app.admission.ReleaseAdmissionTest
```

## Retained decision boundary

`HostDecisions` connects the reusable inbox flow to the existing biometric signer
and `DecisionOutbox`. It injects signing, authorization and transport callbacks.
A controller belongs to one admitted home node,
account and connection session. It keeps a verified signed document before the
first POST, and retries that exact document with its original time and log notes.
The current write token is obtained separately for each attempt.

`FileDecisionStore` uses the app's private, backup-excluded directory. It writes
one bounded file per canonical home/account through a temporary file, file sync,
atomic replacement and directory sync. A read error is not an empty queue. Records
retain the signed document, public key, full original request (including its
context and document), choice, comment, draft and log notes for the recent-decisions
screen after a restart. These files contain readable request and response text;
app-private storage and backup exclusion do not encrypt that text separately.
Rust verifies each retained signature and its exact canonical document before restoration; account, route, command and response must
also match. Private keys and admission credentials never enter these records.

The node taking a decision removes its record. Reads and writes prune expired
entries and every entry whose original signature time is more than seven days
old, including final refusals and unexpected answers. Empty files are deleted;
pruning never renews a timestamp. Recent rows can remain in memory for explicit
discard after their durable record expires. No envelope more than seven days old
is sent, and restoration never renews its time. Both the
provider-key 401 sign-in response and an Access redirect retain the signed
decision until the host verifies a fresh sign-in for the same home/account.
Redirects are never followed. Submission and discard are serialized; discard
completes only after the durable record is removed and late callbacks can no
longer sign or send it. A persistence failure stops that controller from sending.

The host keeps its decision session across activity recreation and cancels its
jobs when the home node or account changes. Explicit disconnect and an observed
account change wait for those jobs to finish, then delete the old home/account's
file and sync the directory. Cleanup failure blocks a new connection until cleanup
succeeds. A fresh admitted pairing read also removes decisions whose exact signer
is no longer approved for their org (or for which no local signing identity remains); a failed read
never counts as removal. A fresh admitted read resumes sign-in holds after a
process restart; explicit disconnect instead removes the records. Every attempt
rechecks the account, org and exact approved signer. An unreachable node keeps
the decision for explicit retry; final refusal shows the node's reader text and
has no retry. There is no background sender.

Changing the home node first counts unconfirmed decisions in that home/account:
waiting to send, waiting for sign-in, or with an unexpected answer. Refused and
expired records do not count. Zero proceeds directly; a failed read shows an
explicit unknown-count warning. Cancel preserves the connection and records.
Confirmation warns that this app discards the kept decisions and will not send
them again; decisions already taken by the node cannot be recalled. Before
leaving, the host checks the identities again under the delivery lock. A changed
set requires another confirmation, even at the same count. In-flight submission
finishes before that check; the old session is invalidated before releasing the
lock. Automatic account-change cleanup still invalidates the old session at once.

The biometric prompt receives the frozen request title, option and complete
trimmed comment from the same response that is signed, including when optional
inbox confirmation is disabled. Cancelling that prompt sends nothing and restores
the original draft. Its rendering and scrolling on actual hardware still need a
device check. The injected host tests verify the full comment, including its end,
reaches the platform builder. Durable discard finishes before the request returns
to the list. Storage failures retain the row and stop that controller. Only failure
to keep the initial signed document says it was not sent; a read, deletion or later update
failure makes no delivery claim.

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

Decision host captures use the reusable screens: [phone confirmation](screenshots/decision-confirm-phone-light.png),
[phone sign-in hold](screenshots/decision-sign-in-phone-light.png),
[phone refusal](screenshots/decision-refused-phone-light.png), and
[wide refusal](screenshots/decision-refused-wide-light.png), with matching dark captures.
Confirmation captures show the dialog content; the others show the host window.

Disconnect warning captures show native dialog content: [phone](screenshots/disconnect-phone-light.png),
[phone dark](screenshots/disconnect-phone-dark.png), [wide](screenshots/disconnect-wide-light.png),
[wide dark](screenshots/disconnect-wide-dark.png),
[unreadable count](screenshots/disconnect-unreadable-phone-light.png), and
[English plural](screenshots/disconnect-phone-en.png).

## Protected admission credentials

The admission store keeps only an authenticated home node's origin, account id
and Access token, encrypted with a separate non-exportable Android Keystore AES-256
key using GCM and a fresh random nonce. These are encryption keys, not the device
keys that sign decisions. Each origin has its own key and atomic file under
`noBackupFilesDir`; the origin and format version are authenticated as associated
data. Neither the account nor token appears as plaintext in that file. Cloud
backup and device transfer remain disabled.

New credential keys require an unlocked device (`setUnlockedDeviceRequired(true)`)
for encryption and decryption, without a separate biometric prompt on each use.
Temporary key unavailability refuses reads and writes without deleting the file
or replacing the key; the credential store can reuse them after unlock. Explicit
disconnect still removes both. This protects Keystore operations, not credentials
already decrypted in process memory or requests already in flight. Existing keys
retain their creation policy; disconnect and sign in again to replace one.

Android 12–14 have [platform caveats for this key policy](https://developer.android.com/reference/android/security/keystore/KeyGenParameterSpec.Builder#setUnlockedDeviceRequired(boolean)):
creation can fail without a secure screen lock, removing that lock can delete the
key, and some biometric unlocks do not make it usable again. Use the screen-lock
credential to unlock in that case. The app refuses unavailable or lost keys; it
does not downgrade the policy or silently replace a key for an encrypted file.
These platform bugs are fixed in Android 15. Device checks must cover locking,
credential unlock, biometric unlock and screen-lock removal on supported versions.
JVM tests check the builder policy and simulate unavailable keys through the key
port while exercising the real encrypted store and admission lifecycle; they do
not establish Android Keystore enforcement on hardware.

A missing key, altered ciphertext, unsupported format or failed durable write
refuses the credential. Reading never creates a key. Disconnect removes both the
file and key, preserving other origins. A cancellation or replacement invalidates
its in-memory lease before any late completion can keep a credential. A fresh
sign-in after expiry must have the same home node and account; the account comes
from an admitted node read, never from treating JWT claims as locally verified.
The host serializes disconnect with pending work and deletes credentials before
admitting another connection. An Access redirect or SIGN_IN_AGAIN response clears
the expired credential; refreshing starts browser sign-in and retains the same
node handle for the decision outbox. Only a fresh admitted read of the same
account resumes waiting decisions. A different account disconnects and removes
the old account's retained decisions. Credential objects, callback URLs and token
values must never be logged.

JVM tests exercise callback dispatch, Android verification state, cancellation,
account checks, encrypted storage and outbox continuity through injected ports.
Real browser delivery, domain association and Android Keystore encryption need a
device check with a configured host and its signing certificate.

## Recovering an unreadable kept sign-in

An unavailable credential has its own recovery message on setup and in the inbox.
Read again retries the same home without deleting the credential, replacing its
key, or discarding waiting decisions. Unlocking can make the same key usable;
a missing or permanently unusable key still refuses the read. The message does
not claim which condition occurred.

Disconnect remains explicit and uses the pending-decision confirmation. Before
an admitted account can be read, the count is unknown, so the app warns that it
cannot count the retained decisions. Confirming cancels and joins pending work,
removes the credential and the home's retained outboxes, and shows Disconnecting
until cleanup finishes. When the account is already admitted, cleanup stays
scoped to that account, as does the displayed count. A failed cleanup blocks a
new sign-in; canceling the confirmation preserves the credential and outboxes.
Outbox names include a hash of the home origin. Confirmed home-level removal
records retirement before deleting every outbox in that home's namespace, even
when its contents are unreadable, invalid or oversized. Other homes' files remain
untouched. Deletion or sync failures still refuse completion and leave recovery
to finish the persisted retirement.

The flat home/account-hash files are migrated to the home namespace when their
known account is read or written. Home recovery also removes identifiable,
validated flat files of that home. Before removal, the app durably writes an
empty per-home `retiring` marker.
It deletes the home's named outboxes and attributable flat files, syncing the
removals, then atomically renames the marker to `retired` and syncs the directory.
Reads, writes, removals and home recovery finish any pending retirement before
using the store, including after process loss. The completed marker disables
all flat-file restoration for that home. A damaged flat file whose home cannot
be identified, or whose entries fail validation, is left untouched; it cannot
block recovery or revive a discarded decision, even after restart.
When its account is known, that home's retired flat file is deleted. Other homes
retain their own migration and recovery state. Markers contain no request text,
account, credential or signed document.

Recovery captures: [phone](screenshots/credential-recovery-phone-light.png),
[phone dark](screenshots/credential-recovery-phone-dark.png),
[wide](screenshots/credential-recovery-wide-light.png),
[wide dark](screenshots/credential-recovery-wide-dark.png), and
[connected phone](screenshots/credential-recovery-connected-phone-light.png).
The encrypted-file tests simulate unavailable and missing keys; they do not
claim to test a physical device's lock enforcement.
