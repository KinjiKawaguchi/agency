# Android protocol feasibility probe

This isolated workspace measures the native client boundary in the
[signing design](../../docs/android-signing.md). It is a test application, with
one activity that reports success after calling the generated Kotlin bindings.
The Compose application and enrollment flow remain separate work.

The [Rust facade](../../crates/agency-client-protocol/README.md) delegates key
parsing, fingerprints, pairing codes, device identities and two-phase envelope
signing to `agency-proto`. Private keys remain in the platform's store.
Both the Linux JVM tests and the Android release APK check the public portions
of [`testdata/vectors.json`](../../testdata/vectors.json): Ed25519 and P-256
identities, malformed encodings, weak points, noncanonical points, and P-256
compressed, off-curve and wrong-prefix points. They also prepare and complete
four envelopes with public pinned signatures and reject invalid signed bodies
and signatures for another kind. Test seeds are not copied into the generated
Kotlin inputs or APK.

## Reproduce the build

Use Linux, JDK 17, Rust stable with the `aarch64-linux-android` and
`x86_64-linux-android` targets, and an Android SDK with API 36, Build Tools 36.0.0
and NDK 28.2.13676358. The Gradle wrapper pins 8.14.8 and its distribution checksum.
AGP 8.13.2, Kotlin 2.4.21, UniFFI 0.33.0 and JNA 5.19.1 are pinned.
The probe and application share `android/tools/native_protocol.py` and the
JNI/reflection retention rules in `android/protocol/consumer-rules.pro`.
The build checks the optimized DEX for JNA's native class/member descriptors,
generated function names and runtime structure field-order annotations before
the hosted Android runtime probe. The rules follow JNA 5.19.1 `native/dispatch.c`,
`native/callback.c` and `Structure.getFieldOrder()`. A JNA upgrade must review
those references together with the DEX check. Full-mode R8 must retain annotated
structure classes as well as their fields and the annotation type.

From this directory, set `ANDROID_HOME`, `JAVA_HOME` and `PROBE_OUTPUT_DIR` to
the SDK, JDK and a disposable output directory. Then run:

```sh
python3 tools/build.py all
python3 tools/measure.py
python3 tools/test_measure.py
```

Use the build wrapper required by your development environment. All generated
bindings, native libraries, APKs, signing material and reports go under the
output directory; `CARGO_TARGET_DIR` can select a separate disposable Cargo
cache. Gradle's dependency cache follows `GRADLE_USER_HOME`. Remove the output
directories after retaining the small JSON and test reports.

The generator reads an unstripped host library. Distribution libraries are
stripped separately. `CARGO_HOME`, `RUSTUP_HOME`, the manifest and output paths
are resolved before building so a home-directory alias cannot break template
or dependency lookup.

## What the gate checks

The baseline and FFI flavors have the same activity, SDK levels, release
shrinking, signing and ABI settings. Only the FFI flavor adds the native
boundary, JNA and fixture checks. The probe records separate clean-output build
times; the second flavor can reuse downloaded dependencies and tool caches.
Those times are not a cold-download benchmark or an end-user startup measure.

For each ABI and the universal APK, the check requires:

- At most 5,000,000 added bytes compared with the baseline.
- Exactly the Rust facade and JNA libraries for the declared ABIs.
- Uncompressed libraries, 16 KB ELF LOAD alignment and matching offsets, safe
  RELRO boundaries, and successful `zipalign -c -P 16 4` verification.

The rejection tests alter a real ELF to use 4 KB LOAD alignment or overlapping
RELRO protection, put a real library into an unaligned ZIP, and exceed the size
budget. They must fail if the corresponding deciding check is removed.

The [Linux workflow](../../.github/workflows/android-protocol.yml) additionally
uses the API 35 `google_apis_ps16k` x86_64 image with KVM. It requires
`getconf PAGE_SIZE` to return `16384`, installs the shrunk release APK and waits
for its native fixture checks to report success. An aligned APK alone does not
prove runtime compatibility. `tools/runtime.sh` deliberately refuses to run
outside a GitHub-hosted Linux runner, or without KVM.

## Measurements

With public-key and two-phase envelope and message exports, the versions above pass all
ELF LOAD, RELRO and ZIP alignment checks. Linux JNA accepts two public keys,
rejects 21 encodings, and prepares and completes four pinned envelopes with
Ed25519 and P-256 signatures, plus three pinned messages (including a reply).
Invalid bodies and wrong-kind signatures are
rejected through the generated Kotlin API too.

| APK | Baseline bytes | FFI bytes | Added bytes |
| --- | ---: | ---: | ---: |
| ARM64 | 20,568 | 1,033,615 | 1,013,047 |
| x86_64 | 20,568 | 1,099,209 | 1,078,641 |
| Universal | 20,568 | 2,033,262 | 2,012,694 |

Clean-output Android builds with warm dependency caches took
15.17 seconds for the baseline and
21.45 seconds for FFI. Native compilation took
156.77 seconds for the Linux library and generator,
39.44 seconds for ARM64 and
33.05 seconds for x86_64. Toolchain downloads are excluded.

The shrunk DEX retains all 16 JNI classes, 71 native function names and 17
Structure field-order annotations. The success marker requires a nonzero
message count as well as the key and envelope checks.

The hosted runtime result is required for each measured set of exports. The
workflow evidence records the current APK sizes, build times, and the fixture
success marker on 16 KB pages.

References: [Android 16 KB guidance](https://developer.android.com/guide/practices/page-sizes),
[AGP compatibility](https://developer.android.com/build/releases/agp-8-13-0-release-notes),
[UniFFI Kotlin packaging](https://mozilla.github.io/uniffi-rs/latest/kotlin/gradle.html),
[JNA changes](https://github.com/java-native-access/jna/blob/5.19.1/CHANGES.md).
