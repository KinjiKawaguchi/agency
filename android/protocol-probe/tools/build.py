"""Build the client protocol boundary on Linux and compare matched release APKs."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

from fixtures import generate_fixtures

PROJECT = Path(__file__).resolve().parents[1]
REPOSITORY = PROJECT.parents[1]
NDK = "28.2.13676358"
LIBRARY = "libagency_client_protocol.so"


def run(command: list[str], env: dict[str, str], log: Path) -> float:
    started = time.monotonic()
    log.parent.mkdir(parents=True, exist_ok=True)
    with log.open("w") as stream:
        result = subprocess.run(command, cwd=PROJECT, env=env, stdout=stream,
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
    env["PROBE_OUTPUT_DIR"] = str(output)
    env["ANDROID_USER_HOME"] = str(output / "android-state")
    env["ANDROID_HOME"] = str(Path(env.get("ANDROID_HOME") or env["ANDROID_SDK_ROOT"]).resolve())
    return env


def build_native(output: Path, env: dict[str, str]) -> dict:
    target = Path(env["CARGO_TARGET_DIR"])
    manifest = str(REPOSITORY / "crates/agency-client-protocol/Cargo.toml")
    cargo = ["cargo", "build", "--locked", "--manifest-path", manifest, "--release"]
    host_time = run(cargo + ["--lib", "--features", "bindgen", "--bin", "uniffi-bindgen"],
                    env, output / "logs/rust-host.log")
    host = output / "host-libs"
    host.mkdir(exist_ok=True)
    shutil.copy2(target / "release" / LIBRARY, host / LIBRARY)
    run([str(target / "release/uniffi-bindgen"), "generate", "--no-format", "--library",
         str(host / LIBRARY), "--language", "kotlin", "--out-dir", str(output / "generated")],
        env, output / "logs/bindgen.log")
    metrics = {"host_and_generator_seconds": host_time}
    tools = Path(env["ANDROID_HOME"]) / f"ndk/{NDK}/toolchains/llvm/prebuilt/linux-x86_64/bin"
    for triple, abi in [("aarch64-linux-android", "arm64-v8a"), ("x86_64-linux-android", "x86_64")]:
        linker = str(tools / f"{triple}26-clang")
        cross = dict(env, CARGO_PROFILE_RELEASE_STRIP="symbols")
        cross[f"CARGO_TARGET_{triple.upper().replace('-', '_')}_LINKER"] = linker
        cross[f"CC_{triple.replace('-', '_')}"] = linker
        cross[f"AR_{triple.replace('-', '_')}"] = str(tools / "llvm-ar")
        seconds = run(cargo + ["--lib", "--target", triple], cross, output / f"logs/rust-{abi}.log")
        source = target / triple / "release" / LIBRARY
        destination = output / "jniLibs" / abi
        destination.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, destination / LIBRARY)
        metrics[abi] = {"seconds": seconds, "bytes": source.stat().st_size}
    return metrics


def gradle(arguments: list[str], output: Path, env: dict[str, str], label: str) -> float:
    return run([str(PROJECT / "gradlew"), "--console", "plain"] + arguments,
               env, output / f"logs/gradle-{label}.log")


def build_android(output: Path, env: dict[str, str]) -> dict:
    apks = output / "apks"
    apks.mkdir(exist_ok=True)
    metrics = {}
    for flavor in ["Baseline", "Ffi"]:
        app_output = output / "gradle/app"
        if app_output.exists():
            shutil.rmtree(app_output)
        seconds = gradle([f":app:assemble{flavor}Release"], output, env, flavor.lower())
        metrics[flavor.lower()] = {"clean_outputs_seconds": seconds}
        for apk in (output / f"gradle/app/outputs/apk/{flavor.lower()}/release").glob("*.apk"):
            shutil.copy2(apk, apks / apk.name)
    return metrics


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("step", choices=["all", "native", "host", "android"])
    args = parser.parse_args()
    output = Path(os.environ["PROBE_OUTPUT_DIR"]).resolve()
    output.mkdir(parents=True, exist_ok=True)
    env = environment(output)
    metrics = {}
    if args.step in ("all", "native"):
        metrics["rust"] = build_native(output, env)
    generate_fixtures(output, REPOSITORY)
    if args.step in ("all", "host"):
        gradle([":host:test", "--rerun-tasks"], output, env, "host")
    if args.step in ("all", "android"):
        metrics["android"] = build_android(output, env)
    if metrics:
        (output / f"timings-{args.step}.json").write_text(json.dumps(metrics, indent=2) + "\n")
    print(json.dumps(metrics, indent=2), flush=True)


if __name__ == "__main__":
    main()
