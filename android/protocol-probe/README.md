# Android protocol feasibility probe

This isolated workspace measures the initial public-key boundary in the
[signing design](../../docs/android-signing.md). It is a test application, with
one activity that reports success after calling the generated Kotlin bindings.
The Compose application and enrollment flow remain separate work.

The Rust facade delegates key parsing, fingerprints, pairing codes and device
identities to `agency-proto`. It exports no private-key or signing operation.
Both the Linux JVM tests and the Android release APK check the public portions
of [`testdata/vectors.json`](../../testdata/vectors.json): Ed25519 and P-256
identities, malformed encodings, weak points and noncanonical points. Test seeds
are not copied into the generated Kotlin inputs or APK.

## Reproduce the build

Use Linux, JDK 17, Rust stable with the `aarch64-linux-android` and
`x86_64-linux-android` targets, and an Android SDK with API 36, Build Tools 36.0.0
and NDK 28.2.13676358. The Gradle wrapper pins 8.13 and its distribution checksum.
AGP 8.13.2, Kotlin 2.3.21, UniFFI 0.33.0 and JNA 5.19.1 are pinned.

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

## Initial measurements

The probe used the versions above. All APK libraries passed ELF LOAD, RELRO
and ZIP alignment checks. The Linux JNA call
passed two accepted-key cases and 16 rejection cases.

| APK | Baseline bytes | FFI bytes | Added bytes |
| --- | ---: | ---: | ---: |
| ARM64 | 20,488 | 787,778 | 767,290 |
| x86_64 | 20,488 | 787,836 | 767,348 |
| Universal | 20,488 | 1,459,744 | 1,439,256 |

Clean-output Android builds with warm dependency caches took 17.51 seconds for
the baseline and 25.04 seconds for FFI. The Rust libraries contain 482,128 bytes
for ARM64 and 526,088 bytes for x86_64. `build.py` records native compilation and
Android build times separately in the workflow evidence; toolchain downloads
are excluded.

The hosted runtime result is required before the feasibility gate is complete.
These measurements cover public-key pairing operations; adding signature
preparation or verification exports requires measuring the resulting APK again.

References: [Android 16 KB guidance](https://developer.android.com/guide/practices/page-sizes),
[AGP compatibility](https://developer.android.com/build/releases/agp-8-13-0-release-notes),
[UniFFI Kotlin packaging](https://mozilla.github.io/uniffi-rs/latest/kotlin/gradle.html),
[JNA changes](https://github.com/java-native-access/jna/blob/5.19.1/CHANGES.md).
