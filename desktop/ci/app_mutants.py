"""Break the app's start test and its packaging checks in turn, and require each check to fail. Run after a debug build.

    python ci/app_mutants.py
"""
import contextlib
import os
import pathlib
import re
import subprocess
import sys
import tempfile

assert os.environ.get("CI") == "true", "The app's start test runs in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
output = root / "artifacts"
output.mkdir(exist_ok=True)
binary = pathlib.Path(os.environ["CARGO_TARGET_DIR"]) / "debug" / "agency-desktop"


def run(name, command, expected):
    result = subprocess.run(command, cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (output / f"app-mutant-{name}.txt").write_text(result.stdout)
    assert result.returncode != 0 and expected in result.stdout, (name, result.stdout)
    print(f"KILLED {name}: {expected}", flush=True)


@contextlib.contextmanager
def changed(path, deciding, replacement):
    original = path.read_text()
    assert original.count(deciding) == 1, (path, "the deciding line changed")
    try:
        path.write_text(original.replace(deciding, replacement))
        yield
    finally:
        path.write_text(original)


def build():
    subprocess.run(["cargo", "build", "--locked", "-p", "agency-desktop"], cwd=root, check=True)


def smoke_without(name, file, deciding, replacement):
    """With the line changed, --smoke must still be running 10 seconds after its start: a working app shows its frame
    and exits in under one, and smoke.py stops the run there rather than at the app's own 30-second deadline."""
    try:
        with changed(root / "crates" / "agency-desktop" / "src" / file, deciding, replacement):
            build()
            run(name, [sys.executable, "ci/smoke.py", name, "10"], "ended with status timeout")
    finally:
        build()


def linked_package():
    """A package the binary links, other than libc6, as the Depends check reports it."""
    report = subprocess.run([sys.executable, "ci/check_depends.py", str(binary)], cwd=root, check=True,
                            text=True, stdout=subprocess.PIPE).stdout
    packages = [line.split(": ")[1] for line in report.splitlines() if ".so" in line.split(": ")[0]]
    return next(package for package in packages if package != "libc6")


def depends_without(package):
    """A Depends line without a package the binary links must fail the check."""
    readme = (root / "packaging" / "README.md").read_text()
    line = re.search(r"^<!-- Depends: (.*) -->$", readme, re.M)
    names = [name.strip() for name in line.group(1).split(",")]
    assert package in names, f"{package} is not in the Depends line"
    kept = ", ".join(name for name in names if name != package)
    with tempfile.TemporaryDirectory() as directory:
        edited = pathlib.Path(directory) / "README.md"
        edited.write_text(readme.replace(line.group(0), f"<!-- Depends: {kept} -->"))
        run(f"depends-{package}", [sys.executable, "ci/check_depends.py", str(binary), str(edited)],
            f"does not name: {package}")


def import_check_mutants():
    """The Windows import check, broken line by line, must fail its synthetic-executable test."""
    check = root / "ci" / "check_windows_imports.py"
    for name, deciding, replacement in [
        ("imports-runtime", 'RUNTIME = re.compile(r"^(vcruntime|msvcp|api-ms-win-crt-)", re.I)',
         'RUNTIME = re.compile(r"^(vcruntime)", re.I)'),
        ("imports-delayed", "TABLES = {IMPORTS: (20, 12), DELAY_IMPORTS: (32, 4)}", "TABLES = {IMPORTS: (20, 12)}"),
        ("imports-walk", "while entry is not None and any(data[entry:entry + entry_size]):",
         "while entry is not None and False:"),
    ]:
        with changed(check, deciding, replacement):
            run(name, [sys.executable, "ci/test_windows_imports.py"], "AssertionError")


smoke_without("smoke-quit", "shell.rs", "            cx.quit();\n", "            let _ = cx;\n")
if sys.platform == "linux":
    # Without the activation no event wakes GPUI's X11 loop after the window is mapped, so no frame is requested.
    smoke_without("smoke-activate", "main.rs", "window.activate_window()", "{ let _ = window; }")
    depends_without(linked_package())
    import_check_mutants()
