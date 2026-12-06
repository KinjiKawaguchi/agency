"""The key of the native outputs: what `native_protocol.py` builds from the Rust crates, which a run with the same inputs does not build again.

    python3 android/tools/native_key.py          # prints `key=<digest>`, as a step writes it to $GITHUB_OUTPUT

The digest is of what the build reads: the sources of the two crates, the dependencies and the Cargo settings, the test vectors the crates' tests read, the builder and this
script, the workflow that runs the build (its environment and the arguments of its steps), the NDK the Android libraries are linked with, and the Rust toolchain (`rustc --version --verbose`). The workflows name their cache entries by it:
`android-native-host-<digest>` holds `host-libs/` and `generated/` (the library for this machine and the Kotlin made from it), `android-native-android-<digest>`
holds `jniLibs/`. `android-protocol.yml` builds and saves them on main; `android-inbox.yml` restores the host entry. Every input is a path that
android-protocol.yml starts on main for (scripts/test/test_native_key.py holds that), so a change of the digest always has a run of main that saves it.
"""
import hashlib
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPOSITORY = HERE.parents[1]
sys.path.insert(0, str(HERE))

from native_protocol import NDK  # noqa: E402

# The files and folders the build reads. A folder is every file git tracks under it.
INPUTS = (
    "crates/agency-proto",
    "crates/agency-client-protocol",
    "Cargo.toml",
    "Cargo.lock",
    ".cargo/config.toml",
    "testdata/vectors.json",
    "android/tools/native_protocol.py",
    "android/tools/native_key.py",
    ".github/workflows/android-protocol.yml",
)


# What git ignores in a folder says nothing about what is built.
NOT_READ = (":(exclude,glob)**/.gitignore",)


def tracked_files(repository: Path, inputs: tuple[str, ...] = INPUTS) -> list[str]:
    """The tracked files under the inputs, sorted. A file the inputs name that is not tracked is not there: the digest of a tree without it differs."""
    raw = subprocess.run(["git", "-C", str(repository), "ls-files", "-z", "--", *inputs, *NOT_READ], check=True, stdout=subprocess.PIPE).stdout
    return sorted(name.decode() for name in raw.split(b"\0") if name)


def digest(contents: dict[str, bytes], toolchain: str, ndk: str) -> str:
    """The digest of the files (name and content of each, in the order of their names), the toolchain and the NDK."""
    hasher = hashlib.sha256()
    for part in (toolchain, ndk):
        hasher.update(f"{len(part)}:{part}\n".encode())
    for name in sorted(contents):
        hasher.update(f"{len(name)}:{name}\n{len(contents[name])}\n".encode())
        hasher.update(contents[name])
    return hasher.hexdigest()[:24]


def toolchain_version() -> str:
    return subprocess.run(["rustc", "--version", "--verbose"], check=True, stdout=subprocess.PIPE, text=True).stdout


def key(repository: Path = REPOSITORY) -> str:
    contents = {name: (repository / name).read_bytes() for name in tracked_files(repository)}
    return digest(contents, toolchain_version(), NDK)


def main() -> int:
    print(f"key={key()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
