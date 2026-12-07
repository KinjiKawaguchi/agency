"""Build generated Kotlin bindings and the two supported Android Rust libraries.

Run inside the project's heavy-build gate. All generated files belong to the
provided disposable output directory; Cargo respects CARGO_TARGET_DIR.
"""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

REPOSITORY = Path(__file__).resolve().parents[2]
NDK = "28.2.13676358"
LIBRARY = "libagency_client_protocol.so"


def run(command: list[str], env: dict[str, str], log: Path) -> float:
    started = time.monotonic()
    log.parent.mkdir(parents=True, exist_ok=True)
    with log.open("w") as stream:
        result = subprocess.run(command, cwd=REPOSITORY, env=env, stdout=stream,
                                stderr=subprocess.STDOUT)
    if result.returncode:
        print("\n".join(log.read_text().splitlines()[-35:]), flush=True)
        raise subprocess.CalledProcessError(result.returncode, command)
    return round(time.monotonic() - started, 2)


def environment(output: Path) -> dict[str, str]:
    env = dict(os.environ)
    for name, fallback in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")]:
        env[name] = str(Path(env.get(name, Path.home() / fallback)).resolve())
    env["CARGO_TARGET_DIR"] = str(Path(env.get("CARGO_TARGET_DIR", output / "cargo")).resolve())
    env["CARGO_BUILD_JOBS"] = "4"
    env["ANDROID_HOME"] = str(Path(env.get("ANDROID_HOME") or env["ANDROID_SDK_ROOT"]).resolve())
    return env


MANIFEST = str(REPOSITORY / "crates/agency-client-protocol/Cargo.toml")
RELEASE = ["cargo", "build", "--locked", "--manifest-path", MANIFEST, "--release"]


def build_host(output: Path, env: dict[str, str]) -> dict:
    """The library for this machine, which JVM tests load through JNA, and the Kotlin generated from it: what compiling needs."""
    target = Path(env["CARGO_TARGET_DIR"])
    manifest = MANIFEST
    # The manifest's `host` profile: the release one without whole-program optimization, for a library that is not shipped. The Android
    # libraries keep the release profile as it is.
    cargo = ["cargo", "build", "--locked", "--manifest-path", MANIFEST, "--profile", "host"]
    host_time = run(cargo + ["--lib", "--features", "bindgen"], env, output / "logs/rust-host.log")
    # The generator is a tool of the build and is not shipped: what it writes is read from the library's metadata, so the
    # release profile's whole-program optimization (a minute of linking) buys nothing for it, and the development profile
    # reuses what `cargo test --all-features` built.
    generator_time = run(["cargo", "build", "--locked", "--manifest-path", manifest, "--features", "bindgen",
                          "--bin", "uniffi-bindgen"], env, output / "logs/rust-generator.log")
    host = output / "host-libs"
    host.mkdir(exist_ok=True)
    shutil.copy2(target / "host" / LIBRARY, host / LIBRARY)
    run([str(target / "debug/uniffi-bindgen"), "generate", "--no-format", "--library",
         str(host / LIBRARY), "--language", "kotlin", "--out-dir", str(output / "generated")],
        env, output / "logs/bindgen.log")
    return {"host_and_generator_seconds": round(host_time + generator_time, 2)}


def build_android_libraries(output: Path, env: dict[str, str]) -> dict:
    """The two Android libraries an APK packs: only packaging needs them, and only they need the NDK."""
    target, cargo, metrics = Path(env["CARGO_TARGET_DIR"]), RELEASE, {}
    tools = Path(env["ANDROID_HOME"]) / f"ndk/{NDK}/toolchains/llvm/prebuilt/linux-x86_64/bin"
    targets = [("aarch64-linux-android", "arm64-v8a"), ("x86_64-linux-android", "x86_64")]
    cross = dict(env, CARGO_PROFILE_RELEASE_STRIP="symbols")
    for triple, _ in targets:
        linker = str(tools / f"{triple}26-clang")
        cross[f"CARGO_TARGET_{triple.upper().replace('-', '_')}_LINKER"] = linker
        cross[f"CC_{triple.replace('-', '_')}"] = linker
        cross[f"AR_{triple.replace('-', '_')}"] = str(tools / "llvm-ar")
    # One call builds both targets at once: each ends in a link optimized as a whole on one core, and the two run side by side.
    targets_flags = [flag for triple, _ in targets for flag in ("--target", triple)]
    metrics["android_targets_seconds"] = run(cargo + ["--lib"] + targets_flags, cross, output / "logs/rust-android.log")
    for triple, abi in targets:
        source = target / triple / "release" / LIBRARY
        destination = output / "jniLibs" / abi
        destination.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, destination / LIBRARY)
        metrics[abi] = {"bytes": source.stat().st_size}
    return metrics


def build_native(output: Path, env: dict[str, str]) -> dict:
    """The library for this machine (and the Kotlin made from it) and the Android libraries read nothing of each other's: each writes its own logs and builds in its
    own profile directory of the target directory, so they build side by side. A failure of either is raised once both have ended."""
    with ThreadPoolExecutor(max_workers=2) as pool:
        host, android = pool.submit(build_host, output, env), pool.submit(build_android_libraries, output, env)
        return {**host.result(), **android.result()}


PARTS = {"all": ("native", build_native), "host": ("host", build_host), "android": ("android-libraries", build_android_libraries)}


def main() -> None:
    output = Path(sys.argv[1])
    if not output.is_absolute():
        raise ValueError("native output must be an absolute disposable directory")
    part = sys.argv[2] if len(sys.argv) > 2 else "all"
    if part not in PARTS:
        raise ValueError(f"the part is one of {', '.join(PARTS)}, not {part!r}")
    output.mkdir(parents=True, exist_ok=True)
    name, build = PARTS[part]
    metrics = build(output, environment(output))
    (output / f"timings-{name}.json").write_text(json.dumps(metrics, indent=2) + "\n")
    print(json.dumps(metrics, indent=2), flush=True)


if __name__ == "__main__":
    main()
