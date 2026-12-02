"""Start the built app once with --smoke, as the release builds do with the packaged one.

It must show a frame and exit 0 before its own 30-second deadline. Linux runs it under a virtual display with Mesa's
software Vulkan, and first prints what Vulkan sees; Windows runs it on the runner's desktop, where Direct3D falls back
to its software adapter when there is no GPU. What the app says goes to the log and to artifacts/smoke-<name>.log.

    python ci/smoke.py [<name>]
"""
import os
import pathlib
import shutil
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parents[1]
binary = pathlib.Path(os.environ["CARGO_TARGET_DIR"]) / "debug" / "agency-desktop"


def command():
    if sys.platform == "win32":
        return [str(binary.with_suffix(".exe")), "--smoke"]
    return ["dbus-run-session", "--", "xvfb-run", "-a", "-s", "-screen 0 1280x800x24", str(binary), "--smoke"]


def vulkan():
    if sys.platform == "win32" or shutil.which("vulkaninfo") is None:
        return ""
    found = subprocess.run(["xvfb-run", "-a", "vulkaninfo", "--summary"], text=True,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return f"vulkaninfo --summary (status {found.returncode}):\n{found.stdout}\n"


def main():
    name = sys.argv[1] if len(sys.argv) > 1 else "start"
    output = root / "artifacts"
    output.mkdir(exist_ok=True)
    report = vulkan()
    try:
        run = subprocess.run(command(), text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
        status, said = run.returncode, run.stdout
    except subprocess.TimeoutExpired as expired:
        # What was captured before the timeout is bytes even in text mode.
        captured = expired.stdout or b""
        status, said = "timeout", captured.decode(errors="replace") if isinstance(captured, bytes) else captured
    report += f"agency-desktop --smoke ended with status {status}:\n{said}"
    (output / f"smoke-{name}.log").write_text(report)
    print(report, flush=True)
    if status != 0:
        sys.exit(1)
    print("agency-desktop --smoke showed a frame and exited 0")


if __name__ == "__main__":
    main()
