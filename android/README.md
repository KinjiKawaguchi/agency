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
