# Android client

The debug [application host](app/README.md) connects to a development home node,
reads the native Compose inbox and enrolls a hardware device key. Release builds
refuse connections until production sign-in is available. Production Android
sign-in and decision sending follow separately. The Kotlin Client API module
provides the HTTP boundary; signing is described in
[the Android signing note](../docs/android-signing.md).

`client` is a JVM module so its API and pairing tests run on Linux without an
emulator. `protocol` packages the generated Rust bindings for the app.
`protocol-probe` is a separate build that measures Rust/JNA packaging
and exercises it on a hosted 16 KB Android runtime.

## Module notes

The root README stays a stable index; feature-specific contracts live with their module notes.

- [Client API, conversations, sign-in and signing](client.md)
- [Build and CI checks](build-and-ci.md)
- [Compose inbox and decision screens](inbox.md)
- [Organization tree](organization.md)
- [Application host](app/README.md)
- [16 KB protocol probe](protocol-probe/README.md)

## The notices on an emulator

CI's `notices-emulator` job installs the app on an emulator, stands up a test node
and drives the notices of a closed app from outside
([`app/tools/notices_emulator.py`](app/tools/notices_emulator.py)): the permission
prompt, one notification for each new thing, what a tap opens, a locked screen, the
always-connected mode (also on a locked screen) and a restart, and a disconnect.

Before those, it compiles every pattern written in the main sources with the
device's own `Pattern`
([`WrittenPatternsTest`](app/src/androidTest/kotlin/agency/android/app/patterns/WrittenPatternsTest.kt)):
Android refuses constructs the JVM's unit tests take, and such a pattern closes
the app. A value only the running app puts into a pattern stands as `1`.

An emulator does not show these, which need a real device:

- what a device maker's battery saving does to the periodic job or to the
  always-connected mode;
- how late a device that has been idle for hours runs them;
- how a notification looks and sounds on a given device.
