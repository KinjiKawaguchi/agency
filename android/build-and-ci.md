# Android build and CI

## Checks

Use JDK 17. The wrapper pins Gradle 8.14.8 and verifies its distribution hash;
Kotlin is 2.4.21. Build outputs must go to an absolute disposable directory:

```sh
export ANDROID_OUTPUT_DIR="$(mktemp -d)"
android/gradlew -p android :client:build --console=plain
rm -rf "$ANDROID_OUTPUT_DIR"
```

The tests read [shared Client API fixtures](../testdata/client), including a
loopback HTTP server bound only in ports 4700–4799. They cover compatibility,
origin and redirect boundaries, complete reads, owner turns, unknown fields and
kinds, guest restrictions, enrollment identity and one-time token refresh. They also read the answers
that earlier releases kept ([`testdata/releases/`](../testdata/releases)) with today's readers.
No live node is contacted. CI runs on Ubuntu with a Gradle dependency cache.

Android CI calls `tools/gradle_retry.py` around each Gradle invocation. A dependency
or plugin resolution failure is retried once after ten seconds; the first output
stays in the log and the retry outcome goes into the Actions job summary. The retry
uses `--refresh-dependencies` to recheck cached misses. A repository that answers
429 (Too Many Requests) is waited for instead (its `Retry-After` for the refused
address, at most three minutes, up to three times) and the same command runs
again, so that the retry does not ask for everything the cache holds. A second
failure keeps its exit status. Compilation and test failures are not retried.
Client, Compose, WebView and protocol jobs cache dependencies; protocol and WebView
caches fall back to earlier build-file keys. Release builds keep their uncached
inputs and use the same bounded retry.

`python3 android/tools/test_gradle_retry.py` checks classification, argument
preservation, exit status and summaries. `python3 android/tools/test_gradle_fetch.py`
runs real Gradle against a disposable Maven repository on loopback ports 4700–4799:
every request in the first invocation gets HTTP 503, then the retry fetches the
artifact and completes the build. It uses a temporary project/cache and reuses only
the wrapper distribution. Both tests run in `android-client` CI.
