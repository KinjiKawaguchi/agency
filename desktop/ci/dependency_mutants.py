"""Each removed source/publication check must be caught by refusal tests."""
import os
import pathlib
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent
path = root / "check-dependencies.py"
original = path.read_text()
mutants = {
    "resolved GPUI source": '        assert matches[0].get("source") == source, f"unapproved {name} source"',
    "single GPUI package": '        assert len(matches) == 1, f"duplicate or missing {name}"',
    "substitute backend": '        assert not package["name"].startswith(FORBIDDEN), "substitute GPUI backend"',
    "component GPUI patch": '    assert manifest["patch"]["crates-io"]["gpui"] == dependencies["gpui"], "GPUI patch differs"',
    "publication": '    assert manifest["workspace"]["package"]["publish"] is False',
}
environment = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
subprocess.run([sys.executable, str(root / "test_dependencies.py")], env=environment, check=True)
try:
    for name, line in mutants.items():
        assert original.count(line) == 1, name
        path.write_text(original.replace(line, line[:len(line) - len(line.lstrip())] + "pass"))
        result = subprocess.run(
            [sys.executable, str(root / "test_dependencies.py")],
            env=environment, capture_output=True, text=True,
        )
        if result.returncode == 0 or "FAIL:" not in result.stderr:
            raise RuntimeError(f"mutant survived or failed outside assertions: {name}\n{result.stderr}")
        print(f"Caught: {name}")
finally:
    path.write_text(original)
