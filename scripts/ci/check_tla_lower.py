"""The models written in Quint (spec/**/*.qnt), as the TLA+ that TLC checks (scripts/ci/check_tla.py).

`quint compile --target tlaplus` starts Apalache as its translator: it parses, types and translates the model, and that is all it is used for. Apalache
never checks a model here, TLC does. Nothing else is fetched while a model is compiled: the Quint compiler comes from the npm lockfile
(scripts/ci/check_tla_quint/package-lock.json), and the Apalache distribution is fetched once, at a pinned release, refused unless its SHA-256 is the pinned
one, and placed where Quint looks for it (`QUINT_HOME`), so that Quint downloads nothing. A run in which Quint says it downloaded anything fails.

The compiled module EXTENDS Apalache and Variants. They are kept in spec/vendor, and must be the ones in the pinned distribution.
"""
import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import tarfile
import tempfile
import urllib.request
import zipfile

APALACHE_VERSION = "0.62.4"
APALACHE_URL = f"https://github.com/apalache-mc/apalache/releases/download/v{APALACHE_VERSION}/apalache.tgz"
APALACHE_SHA256 = "8ac8488422c30d552735bae11b92a2d014d8e02e8608702acc08f9a2d8a9abb2"
ROOT = pathlib.Path(__file__).resolve().parents[2]
QUINT = ROOT / "scripts" / "ci" / "check_tla_quint" / "node_modules" / ".bin" / "quint"
VENDOR = ROOT / "spec" / "vendor"
VENDORED_MODULES = ("Apalache", "Variants")
PINNED_MARK = ".pinned-sha256"
COMPILE_SECONDS = 600


class LoweringError(Exception):
    """A Quint model that could not be made TLA+, or an Apalache distribution that is not the pinned one."""


def fetch_apalache() -> bytes:
    """The pinned Apalache distribution, refused unless its SHA-256 is the pinned one."""
    with urllib.request.urlopen(APALACHE_URL) as answer:
        data = answer.read()
    digest = hashlib.sha256(data).hexdigest()
    if digest != APALACHE_SHA256:
        raise LoweringError(f"{APALACHE_URL} has SHA-256 {digest}, not the pinned {APALACHE_SHA256}")
    return data


def apalache_dist(home: pathlib.Path) -> pathlib.Path:
    """Where Quint looks for the Apalache distribution under `home` (its `QUINT_HOME`), with the pinned one in it: fetched and
    unpacked when the directory is not there, or was not made from the pinned file."""
    dist = home / f"apalache-dist-{APALACHE_VERSION}"
    mark = dist / PINNED_MARK
    if mark.exists() and mark.read_text() == APALACHE_SHA256 and (dist / "apalache" / "bin" / "apalache-mc").exists():
        return dist
    shutil.rmtree(dist, ignore_errors=True)
    data = fetch_apalache()
    dist.mkdir(parents=True)
    with tempfile.NamedTemporaryFile(suffix=".tgz") as archive:
        archive.write(data)
        archive.flush()
        with tarfile.open(archive.name) as tar:
            tar.extractall(dist, filter="data")
    mark.write_text(APALACHE_SHA256)
    return dist


def check_vendored(dist: pathlib.Path) -> list[str]:
    """What is wrong with the copies of Apalache.tla and Variants.tla in spec/vendor: each must be the one in the pinned distribution."""
    jar = dist / "apalache" / "lib" / "apalache.jar"
    problems = []
    with zipfile.ZipFile(jar) as archive:
        for name in VENDORED_MODULES:
            inside = archive.read(f"tla2sany/StandardModules/{name}.tla").decode()
            kept = (VENDOR / f"{name}.tla").read_text()
            if inside != kept:
                problems.append(f"spec/vendor/{name}.tla is not the one in Apalache {APALACHE_VERSION}")
    return problems


def module_of(output: str, name: str) -> str:
    """The TLA+ module `name` in what `quint compile` printed: its banner and Apalache's log come before it, so the module is cut from
    its first line to the line that closes it."""
    lines = output.splitlines()
    starts = [index for index, line in enumerate(lines) if re.fullmatch(rf"-+ MODULE {re.escape(name)} -+", line)]
    if not starts:
        raise LoweringError("quint compile printed no module " + name)
    end = next((index for index in range(starts[0], len(lines)) if re.fullmatch(r"=+", lines[index])), None)
    if end is None:
        raise LoweringError(f"the module {name} that quint compile printed has no end")
    return "\n".join(lines[starts[0]:end + 1]) + "\n"


def lower(source: str, name: str, home: pathlib.Path) -> str:
    """The TLA+ module of the Quint module `name` in `source`, made with the pinned Quint and Apalache, with `home` as `QUINT_HOME`.
    Refused when Quint fails, or says it downloaded anything."""
    if not QUINT.exists():
        raise LoweringError(f"{QUINT} is not there: run `npm ci --ignore-scripts --prefix scripts/ci/check_tla_quint` first")
    apalache_dist(home)
    with tempfile.TemporaryDirectory() as work:
        place = pathlib.Path(work)
        (place / f"{name}.qnt").write_text(source)
        environment = {"PATH": os.environ.get("PATH", ""), "QUINT_HOME": str(home), "HOME": work}
        run = subprocess.run([str(QUINT), "compile", "--target", "tlaplus", "--main", name, f"{name}.qnt"],
                             cwd=place, env=environment, capture_output=True, text=True, check=False, timeout=COMPILE_SECONDS)
    if "Downloading" in run.stdout + run.stderr:
        raise LoweringError("quint downloaded something while it compiled " + name)
    if run.returncode != 0:
        tail = [line for line in (run.stderr + run.stdout).splitlines() if line.strip()][-6:]
        raise LoweringError(f"quint compile failed for {name}: " + " | ".join(tail))
    return module_of(run.stdout, name)
