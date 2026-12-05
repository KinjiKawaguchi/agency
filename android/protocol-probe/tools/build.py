"""Build the client protocol boundary on Linux and compare matched release APKs."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from fixtures import generate_fixtures
from check_jni import check as check_jni

PROJECT = Path(__file__).resolve().parents[1]
REPOSITORY = PROJECT.parents[1]
sys.path.insert(0, str(REPOSITORY / "android/tools"))
from native_protocol import build_native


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


def gradle(arguments: list[str], output: Path, env: dict[str, str], label: str) -> float:
    return run([sys.executable, str(REPOSITORY / "android/tools/gradle_retry.py"),
                str(PROJECT / "gradlew"), "--console", "plain"] + arguments,
               env, output / f"logs/gradle-{label}.log")


def build_android(output: Path, env: dict[str, str]) -> dict:
    apks = output / "apks"
    apks.mkdir(exist_ok=True)
    metrics = {}
    generated = output / "generated"
    native = output / "jniLibs"

    def build_flavor(flavor: str) -> tuple[str, dict]:
        flavor_output = output / f"{flavor.lower()}-build"
        flavor_output.mkdir(parents=True, exist_ok=True)
        shutil.copytree(generated, flavor_output / "generated", dirs_exist_ok=True)
        shutil.copytree(native, flavor_output / "jniLibs", dirs_exist_ok=True)
        flavor_env = dict(env, PROBE_OUTPUT_DIR=str(flavor_output))
        seconds = gradle([f":app:assemble{flavor}Release"], flavor_output, flavor_env,
                         flavor.lower())
        apk_dir = flavor_output / f"gradle/app/outputs/apk/{flavor.lower()}/release"
        for apk in apk_dir.glob("*.apk"):
            shutil.copy2(apk, apks / apk.name)
        return flavor.lower(), {"clean_outputs_seconds": seconds}

    with ThreadPoolExecutor(max_workers=2) as pool:
        for flavor, result in pool.map(build_flavor, ["Baseline", "Ffi"]):
            metrics[flavor] = result
    check_jni(apks / "app-ffi-universal-release.apk", output / "generated", Path(env["ANDROID_HOME"]))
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
