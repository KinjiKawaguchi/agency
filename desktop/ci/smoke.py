"""Start the built app once with --smoke, as the release builds do with the packaged one.

It must show a frame and exit 0 before its own 30-second deadline. Linux runs it under a virtual display with Mesa's
software Vulkan, and first prints what Vulkan sees; Windows runs it on the runner's desktop, where Direct3D falls back
to its software adapter when there is no GPU. What the app says goes to the log and to artifacts/smoke-<name>.log.

`<seconds>` stops the run sooner, with the status `timeout`: app_mutants.py gives a broken app 10 seconds rather than
the app's 30, since a working one shows its frame in under a second. The whole process group is stopped, so that
the virtual display and the app do not keep the output open.

    python ci/smoke.py [<name> [<seconds>]]
"""
import os
import pathlib
import shutil
import signal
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


def start(within):
    """Runs the app for at most `within` seconds: its status and what it said, or `timeout` and what it said so far."""
    is_windows = sys.platform == "win32"
    process = subprocess.Popen(command(), text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                               start_new_session=not is_windows)
    try:
        said, _ = process.communicate(timeout=within)
        return process.returncode, said
    except subprocess.TimeoutExpired:
        stop(process, is_windows)
        said, _ = process.communicate()
        return "timeout", said


def stop(process, is_windows):
    """Ends the run and everything it started: asked first, so that xvfb-run removes its display, then forced."""
    if is_windows:
        process.kill()
        return
    os.killpg(process.pid, signal.SIGTERM)
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)


def main():
    name = sys.argv[1] if len(sys.argv) > 1 else "start"
    within = float(sys.argv[2]) if len(sys.argv) > 2 else 60
    output = root / "artifacts"
    output.mkdir(exist_ok=True)
    report = vulkan()
    status, said = start(within)
    report += f"agency-desktop --smoke ended with status {status}:\n{said}"
    (output / f"smoke-{name}.log").write_text(report)
    print(report, flush=True)
    if status != 0:
        sys.exit(1)
    print("agency-desktop --smoke showed a frame and exited 0")


if __name__ == "__main__":
    main()
