"""The notices of a closed app, checked with the installed app on a booted emulator (tools/notices-emulator.sh runs this on a disposable runner).

The emulator is rooted, has a screen lock, trusts a certificate authority of this run and reaches this script's node at https://notices.agency.test, the host the
app under check is built to admit. The app is driven from outside; only the first step, which keeps the node's sign-in under the device's keys, runs inside it.

    python3 notices_emulator.py <app.apk> <androidTest.apk> <output directory> <adb command...>
"""
import subprocess
import sys
import time
from pathlib import Path
from typing import Callable

import notices_node
from notices_adb import Failed, StoodStill, expect
from notices_device import NODE_PORT, PACKAGE, PIN, Device, shown_by_app, text

REQUEST_TITLE = "A request is waiting for you"
DEVICE_TITLE = "Device “Spare tablet” is waiting to be added"
REPLY_TITLE = "AI agent “Coder” replied"
STANDING_TITLE = "Always connected"
CHANGE_NODE = "Change home node"


def request_notice(title: str) -> tuple[str, str]:
    return REQUEST_TITLE, f"App: “{title}”"


def permission_prompt(node: dict[str, str]) -> bool:
    return ":id/permission_" in node.get("resource-id", "")


def asks_once(device: Device) -> None:
    device.connect()
    device.press("the permission prompt", lambda node: node.get("resource-id", "").endswith(":id/permission_deny_button"))
    device.connected()
    device.reopen()
    time.sleep(3)
    expect(device.find(permission_prompt) is None, "the permission was asked a second time")
    device.shell(f"pm grant {PACKAGE} android.permission.POST_NOTIFICATIONS")


def run_and_read(device: Device, state: notices_node.State) -> None:
    """Runs the job of the closed app and waits until it has read the node."""
    device.close()
    before = state.count("/api/me")
    device.run_job()
    device.wait("the job to read the node", lambda: state.count("/api/me") > before)
    time.sleep(3)


def tells_once_and_opens_each(device: Device, state: notices_node.State) -> None:
    run_and_read(device, state)
    expect(device.notices() == [], f"the first read told {device.notices()}")
    state.add_request("r-1", "Ship the emulator check?")
    state.add_device("d-1", "Spare tablet")
    state.reply()
    device.close()
    device.run_job()
    device.wait("the three notices", lambda: device.titles() == sorted([REQUEST_TITLE, DEVICE_TITLE, REPLY_TITLE]))
    expect(request_notice("Ship the emulator check?") in device.notices(), f"the request's notice is {device.notices()}")
    device.capture("told")
    for title, place in [(REQUEST_TITLE, notices_node.REQUEST_CONTEXT), (DEVICE_TITLE, "Requests to add"), (REPLY_TITLE, notices_node.REPLY_WORDS)]:
        device.close()
        device.tap_notice(title)
        device.wait_for(f"the place of “{title}”", shown_by_app(place))
    expect(device.notices() == [], f"a tapped notice stayed: {device.notices()}")
    run_and_read(device, state)
    expect(device.notices() == [], f"a second run told again: {device.notices()}")


def reads_nothing_while_locked(device: Device, state: notices_node.State) -> None:
    device.close()
    device.lock()
    state.add_request("r-2", "Told after the unlock?")
    before = state.count("/api/me")
    device.run_job()
    time.sleep(20)
    expect(state.count("/api/me") == before, "the locked device read the node")
    expect(device.notices() == [], f"the locked device told {device.notices()}")
    device.unlock()
    device.close()
    device.run_job()
    # Only the new one: the record of what was told was kept through the locked run.
    device.wait("the notice after the unlock", lambda: device.notices() == [request_notice("Told after the unlock?")])
    device.tap_notice(REQUEST_TITLE)
    device.wait_for("the place of the notice", shown_by_app(notices_node.REQUEST_CONTEXT))


def switch_always_connected(device: Device) -> None:
    device.reopen()
    device.press("the settings tab", text("Settings"))
    device.tap(device.scroll_to("the row of the app's notifications", text("Notifications of this app")))
    device.tap(device.scroll_to("the always-connected switch", text(STANDING_TITLE)))


def tells_while_always_connected(device: Device, state: notices_node.State, restart: Callable[[], None]) -> None:
    switch_always_connected(device)
    device.wait("the standing notification", lambda: STANDING_TITLE in device.titles())
    device.shell("input keyevent KEYCODE_HOME")
    state.add_request("r-3", "Told while closed?")
    # No job is run: only the mode's own reads, every 30 seconds, can tell it.
    device.wait("the notice of the mode", lambda: request_notice("Told while closed?") in device.notices(), 90)
    # The mode holds the sign-in it opened while the device was unlocked, and reads with it while the device is locked.
    device.lock()
    state.add_request("r-4", "Told while locked?")
    device.wait("the notice of the mode on a locked device", lambda: request_notice("Told while locked?") in device.notices(), 90)
    device.unlock()
    device.shell("input keyevent KEYCODE_HOME")
    restart()
    device.wait("the standing notification after the restart", lambda: STANDING_TITLE in device.titles(), 120)
    state.add_request("r-5", "Told after the restart?")
    device.wait("the notice after the restart", lambda: request_notice("Told after the restart?") in device.notices(), 90)


def tells_nothing_after_a_disconnect(device: Device, state: notices_node.State) -> None:
    device.reopen()
    device.press("the settings tab", text("Settings"))
    device.tap(device.scroll_to("the home node's row", text("Home node")))
    device.tap(device.scroll_to("the button that changes the node", text(CHANGE_NODE)))
    # This app keeps nothing it has yet to send, so it leaves without asking.
    device.wait_for("the screen with no node", text("Home node address"))
    device.wait("the job to be cancelled", lambda: not device.jobs())
    device.wait("the standing notification to go", lambda: STANDING_TITLE not in device.titles())
    told = device.notices()
    state.add_request("r-6", "Told to nobody?")
    device.close()
    before = state.count("/api/me")
    device.pass_the_period()
    time.sleep(45)
    expect(state.count("/api/me") == before, "a disconnected app read the node")
    expect(device.notices() == told, f"a disconnected app told {device.notices()}")


def prepare(device: Device, app: Path, tests: Path) -> None:
    device.run("install", "-r", str(app), timeout=300)
    device.run("install", "-r", "-t", str(tests), timeout=300)
    # Approved, not merely verified: the emulator's own verifier looks the test name up after the install, fails, and would otherwise take the state back.
    device.shell(f"pm set-app-links --package {PACKAGE} STATE_APPROVED {notices_node.HOST}")
    links = device.ask(f"pm get-app-links {PACKAGE}")
    (device.output / "app-links.txt").write_text(links)
    expect(f"{notices_node.HOST}: approved" in links, f"the app was not built to admit {notices_node.HOST}: {links}")
    device.shell("settings put global auto_time 0")
    device.shell("settings put system screen_off_timeout 1800000")
    device.shell(f"locksettings set-pin {PIN}")
    device.shell("settings put secure lock_screen_lock_after_timeout 0")
    for scale in ("window_animation_scale", "transition_animation_scale", "animator_duration_scale"):
        device.shell(f"settings put global {scale} 0")
    # Once through the lock, as on a phone that has one, before the keys are made.
    device.lock()
    device.unlock()
    seeded = device.shell(f"am instrument -w -r -e node {notices_node.ADDRESS} -e class agency.android.app.notices.SeedSignInTest "
                          f"{PACKAGE}.test/androidx.test.runner.AndroidJUnitRunner", timeout=180)
    expect("OK (1 test)" in seeded, f"the sign-in was not kept: {seeded}")


def compiles_the_written_patterns(device: Device) -> None:
    # The device's patterns refuse constructs the JVM's take (agency#5323); the test names the file, the line and the pattern of each one refused.
    ran = device.shell(f"am instrument -w -r -e class agency.android.app.patterns.WrittenPatternsTest {PACKAGE}.test/androidx.test.runner.AndroidJUnitRunner",
                       timeout=180)
    expect("OK (1 test)" in ran, f"a written pattern does not compile on the device: {ran}")


def report(device: Device) -> None:
    if device.is_gone:
        # Each question would wait for its whole time, and the check's own would end before the last one.
        print("the device does not answer: no more is asked of it", flush=True)
        if device.last_tree:
            (device.output / "screen.txt").write_text(device.last_tree)
        return
    try:
        device.capture("failed")
    except (OSError, StoodStill) as failure:
        print(f"no screenshot: {failure}", flush=True)
    # Keep the hierarchy, including parent/child relationships, in a file the job uploads.
    # A broken final dump must not wipe the last usable tree or hide the failed step.
    try:
        device.screen()
    except StoodStill as failure:
        print(f"no fresh screen: {failure}", flush=True)
    if device.last_tree:
        (device.output / "screen.txt").write_text(device.last_tree)
    if device.dump_failures:
        (device.output / "screen-error.txt").write_text(f"{device.dump_failures} failed dumps. Last error: {device.last_dump_error}\n")
    for name, command in [("jobs", "dumpsys jobscheduler"), ("notifications", "dumpsys notification --noredact"),
                          # Which window holds the focus, when a screen did not take what was done to it.
                          ("windows", "dumpsys window"), ("input", "dumpsys input"), ("events", "logcat -d -b events")]:
        # A device that is gone is often why the check failed: what it cannot say is left out, and the failure stays the one reported.
        try:
            (device.output / f"{name}.txt").write_text(device.ask(command))
        except (Failed, StoodStill) as failure:
            print(f"no {name}: {failure}", flush=True)


def connect_again_on_purpose(device: Device) -> None:
    """Temporary, for one run: the device is taken for silent once, so that the real adb connects again."""
    real, answers = device.call, device.answers
    asked: list[str] = []

    def first_silent(*arguments: str) -> bool:
        asked.append(" ".join(arguments))
        said = answers(*arguments) if len(asked) > 1 else False
        print(f"trial: {asked[-1]}: {said} ({time.monotonic():.1f} s)", flush=True)
        if arguments == ("reconnect",):
            time.sleep(5)
            print(f"trial: the ways to the node after it: {real('reverse', '--list', timeout=10)!r}", flush=True)
        return said

    print(f"trial: the ways to the node before: {real('reverse', '--list', timeout=10)!r}", flush=True)
    device.answers = first_silent
    print(f"trial: {device.find_what_stood_still(subprocess.TimeoutExpired('a trial', 0))}", flush=True)
    device.answers = answers
    print(f"trial: the ways to the node at the end: {real('reverse', '--list', timeout=10)!r}", flush=True)


def main(app: Path, tests: Path, output: Path, adb: list[str]) -> int:
    output.mkdir(parents=True, exist_ok=True)
    device = Device(adb, output)
    state = notices_node.State()
    ca, certificate, key, name = notices_node.make_certificates(output / "certificates")
    server = notices_node.serve(state, certificate, key, NODE_PORT)

    def restart() -> None:
        device.run("reboot")
        device.run("wait-for-disconnect", timeout=120)
        device.booted()
        # Before the unlock, so that the app, which starts after it, is forked with the authority in its store.
        device.reach_the_node(ca, name)
        device.unlock_after_a_restart()

    try:
        device.reach_the_node(ca, name)
        prepare(device, app, tests)
        connect_again_on_purpose(device)
        for title, step in [("every written pattern compiles on this device", lambda: compiles_the_written_patterns(device)),
                            ("the permission is asked once", lambda: asks_once(device)),
                            ("a closed app tells each thing once, and a tap opens it", lambda: tells_once_and_opens_each(device, state)),
                            ("a locked device reads nothing with the mode off", lambda: reads_nothing_while_locked(device, state)),
                            ("the always-connected mode reads while closed, while locked and after a restart", lambda: tells_while_always_connected(device, state, restart)),
                            ("a disconnected app tells nothing", lambda: tells_nothing_after_a_disconnect(device, state))]:
            print(f"check: {title}", flush=True)
            step()
            print(f"passed: {title}", flush=True)
        return 0
    except Failed as failure:
        print(f"failed: {failure}", flush=True)
        report(device)
        return 1
    except StoodStill as failure:
        print(f"::error::The notices were not checked to the end, and nothing here says that the app is wrong. {failure}", flush=True)
        report(device)
        return 1
    finally:
        (output / "reads.txt").write_text("\n".join(state.reads))
        server.shutdown()


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4:]))
