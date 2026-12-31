"""The booted emulator of the check of the notices, driven from outside the app: adb, uiautomator, the notification shade, the job scheduler and the screen lock."""
import re
import subprocess
import time
import xml.etree.ElementTree as ElementTree
from pathlib import Path
from typing import Callable

import notices_node

PACKAGE = "io.github.kinjikawaguchi.agency"
ACTIVITY = f"{PACKAGE}/agency.android.app.MainActivity"
# The node listens here on the machine that runs the check; the device reaches it at port 443 of its own loopback.
NODE_PORT = 4443
PIN = "1234"
# The ids of the keys of the lock screen's PIN pad start so: `key1`, `key2`, ..., `key_enter`.
PIN_PAD = "com.android.systemui:id/key"
JOB_SERVICE = "androidx.work.impl.background.systemjob.SystemJobService"
JOB_WORKER = "agency.android.app.notices.NoticeWorker"
JOB_TRIES = 3
SCREEN_TREE = "/data/local/tmp/ui.xml"
DUMP_TIMED_OUT = "Screen dump reached its device timeout"
# Past the 15 minutes of the periodic job: WorkManager does not run one before its time, whoever asks it to.
PERIOD_SECONDS = 16 * 60

Node = dict[str, str]


class Failed(Exception):
    pass


def expect(condition: bool, what: str) -> None:
    if not condition:
        raise Failed(what)


def wait(what: str, read: Callable[[], object], seconds: int = 60) -> None:
    end = time.monotonic() + seconds
    while not read():
        expect(time.monotonic() < end, f"{what}: not within {seconds} s")
        time.sleep(1)


def text(value: str) -> Callable[[Node], bool]:
    return lambda node: node.get("text") == value


def top(node: Node) -> int:
    return int(re.findall(r"\d+", node["bounds"])[1])


def shown_by_app(value: str) -> Callable[[Node], bool]:
    """Text on a screen of the app itself, not of a notification in the shade."""
    return lambda node: node.get("package") == PACKAGE and value in node.get("text", "")


def focused_window(windows: str) -> str:
    """The window receiving input. The focused activity can be drawn behind the lock screen."""
    return next((line for line in windows.splitlines() if "mCurrentFocus=" in line), "")


def unlocked(windows: str) -> bool:
    focus = focused_window(windows)
    return "isKeyguardShowing=false" in windows and "Window{" in focus and "NotificationShade" not in focus


def is_lock_clock(node: Node) -> bool:
    return node.get("package") == "com.android.systemui" and node.get("resource-id") == "com.android.systemui:id/lockscreen_clock_view_large"


class Device:
    def __init__(self, adb: list[str], output: Path) -> None:
        self.adb = adb
        self.output = output
        self.last_tree = ""
        self.dump_failures = 0
        self.dump_timeouts = 0
        self.last_dump_error = ""

    def run(self, *arguments: str, timeout: int = 90) -> str:
        done = subprocess.run([*self.adb, *arguments], capture_output=True, text=True, timeout=timeout)
        expect(done.returncode == 0, f"adb {' '.join(arguments)} failed: {done.stdout}{done.stderr}")
        return done.stdout

    def shell(self, command: str, timeout: int = 90) -> str:
        return self.run("shell", command, timeout=timeout)

    def screen(self) -> list[Node]:
        """The nodes on the screen; none while the screen changes too fast to be dumped."""
        try:
            # Not on the shared storage, which is closed until the first unlock after a restart, when the lock screen has to be read.
            # Some uiautomator failures only write to stderr and still exit successfully.
            # The dump may finish writing before the timeout sends TERM or KILL.
            result = self.shell(
                f"rm -f {SCREEN_TREE} && "
                f"{{ timeout -k 2s 15s uiautomator dump {SCREEN_TREE} 2>&1; dump_status=$?; "
                f"case $dump_status in 124|137) printf '\\n%s\\n' '{DUMP_TIMED_OUT}' ;; "
                '*) exit "$dump_status" ;; esac; }'
            )
            if DUMP_TIMED_OUT in result.splitlines():
                self.dump_timeouts += 1
                print(f"{DUMP_TIMED_OUT} ({self.dump_timeouts} so far)", flush=True)
            else:
                expect("error:" not in result.lower(), result.strip())
            tree = self.run("exec-out", "cat", SCREEN_TREE)
            root = ElementTree.fromstring(tree)
            self.last_tree = tree
            return [node.attrib for node in root.iter("node")]
        except (Failed, ElementTree.ParseError, subprocess.TimeoutExpired) as failure:
            self.dump_failures += 1
            self.last_dump_error = str(failure)
            if isinstance(failure, subprocess.TimeoutExpired):
                raise
            return []

    def find(self, wanted: Callable[[Node], bool]) -> Node | None:
        return next((node for node in self.screen() if wanted(node)), None)

    def wait_for(self, what: str, wanted: Callable[[Node], bool], seconds: int = 60) -> Node:
        found: list[Node] = []

        def look() -> bool:
            node = self.find(wanted)
            found[:] = [] if node is None else [node]
            return node is not None

        wait(what, look, seconds)
        return found[0]

    def tap(self, node: Node) -> None:
        left, top, right, bottom = (int(value) for value in re.findall(r"\d+", node["bounds"]))
        self.shell(f"input tap {(left + right) // 2} {(top + bottom) // 2}")

    def press(self, what: str, wanted: Callable[[Node], bool]) -> None:
        self.tap(self.wait_for(what, wanted))

    def scroll_to(self, what: str, wanted: Callable[[Node], bool]) -> Node:
        for _ in range(6):
            node = self.find(wanted)
            if node is not None:
                return node
            self.shell("input swipe 540 1700 540 900 300")
            time.sleep(1)
        return self.wait_for(what, wanted, 10)

    def capture(self, name: str) -> None:
        with (self.output / f"{name}.png").open("wb") as file:
            subprocess.run([*self.adb, "exec-out", "screencap", "-p"], stdout=file, timeout=60, check=False)

    # The app and its job.

    def open_app(self) -> None:
        self.shell(f"am start -W -n {ACTIVITY}")

    def connect(self) -> None:
        """Starts an app that keeps no home and gives it the node's address; it signs in with what it has kept."""
        self.start_afresh()
        self.focus_address()
        self.shell(f"input text '{notices_node.ADDRESS}'")
        self.press("the connect button", text("Connect"))

    def focus_address(self) -> None:
        tapped = False

        def ready() -> bool:
            nonlocal tapped
            nodes = [node for node in self.screen() if node.get("package") == PACKAGE and node.get("enabled") == "true"]
            windows = self.shell("dumpsys window")
            if not unlocked(windows) or f" {PACKAGE}/" not in focused_window(windows):
                return False
            # The setup screen has one editor. Its label may be a separate node.
            if tapped:
                return any(node.get("class") == "android.widget.EditText" and node.get("focused") == "true" for node in nodes)
            label = next((node for node in nodes if node.get("text") == "Home node address"), None)
            if label is not None:
                self.tap(label)
                tapped = True
            return False

        wait("the address field to take input in the app", ready)

    def start_afresh(self) -> None:
        self.shell(f"am force-stop {PACKAGE}")
        self.open_app()

    def reopen(self) -> None:
        """Starts an app that keeps a home: it connects to it by itself."""
        self.start_afresh()
        self.connected()

    def connected(self) -> None:
        # The menu's last entry: it stands on every screen of a connected app and on none before.
        self.wait_for("the connected screen", text("Settings"))

    def close(self) -> None:
        """Ends the app's process as the system does for memory, which keeps its scheduled job."""
        self.shell("input keyevent KEYCODE_HOME")

        def gone() -> bool:
            return self.shell(f"am kill {PACKAGE}; pidof {PACKAGE} || true").strip() == ""

        wait("the app's process to end", gone)

    def jobs(self) -> list[tuple[str, str]]:
        """The (namespace, id) of each job of the app that is scheduled."""
        pattern = rf"JOB (?:@?(?P<space>[A-Za-z][\w.]*)[:@])?#?u\d+a\d+/(?P<id>\d+): .*{re.escape(PACKAGE)}/{re.escape(JOB_SERVICE)}"
        found = re.finditer(pattern, self.shell("dumpsys jobscheduler"))
        return sorted({(job["space"] or "", job["id"]) for job in found})

    def pass_the_period(self) -> None:
        self.shell(f"date @$(($(date +%s) + {PERIOD_SECONDS}))")

    def job_ran_since(self, time_of_device: str) -> bool:
        """Whether a run of the notices' job has ended since, as WorkManager logs it."""
        log = self.shell(f"logcat -d -T '{time_of_device}' -s WM-WorkerWrapper:I")
        return any("Worker result" in line and JOB_WORKER in line for line in log.splitlines())

    def run_job(self) -> None:
        """Moves the clock past the job's period and has the system run it, until a run has ended.

        A forced run can be lost: a process the job starts may find that the app was stopped, and only schedule the job anew. A check that nothing was told needs a run too.
        """
        for _ in range(JOB_TRIES):
            self.pass_the_period()
            since = self.shell("date '+%m-%d %H:%M:%S.000'").strip()
            wait("the scheduled job", lambda: self.jobs())
            for space, identifier in self.jobs():
                named = f"-n {space} " if space else ""
                self.shell(f"cmd jobscheduler run -f {named}{PACKAGE} {identifier}")
            end = time.monotonic() + 30
            while time.monotonic() < end:
                if self.job_ran_since(since):
                    return
                time.sleep(1)
        raise Failed(f"no run of the job ended in {JOB_TRIES} tries")

    # The notifications.

    def notices(self) -> list[tuple[str, str]]:
        """The (title, text) of each notification of the app that is in the bar now."""
        dump = self.shell("dumpsys notification --noredact")
        expect(notices_node.REPLY_WORDS not in dump, "a notification holds the words of a reply")
        posted = dump.split("Notification List:", 1)
        if len(posted) == 1:
            return []
        section = re.split(r"\n  \S", posted[1], maxsplit=1)[0]
        found = []
        for record in section.split("NotificationRecord(")[1:]:
            # The summary the system adds over several notifications of one app tells nothing of its own.
            if f"pkg={PACKAGE} " not in record or "GROUP_SUMMARY" in record.split("\n", 1)[0]:
                continue
            title = re.search(r"android\.title=\S+ \((.*)\)\n", record)
            body = re.search(r"android\.text=\S+ \((.*)\)\n", record)
            found.append((title.group(1) if title else "", body.group(1) if body else ""))
        return found

    def titles(self) -> list[str]:
        return sorted(title for title, _ in self.notices())

    def tap_notice(self, title: str) -> None:
        bundled = len(self.notices()) > 1
        self.shell("cmd statusbar expand-notifications")
        in_shade = lambda node: node.get("package") == "com.android.systemui" and node.get("text") == title
        node = self.wait_for(f"the notification “{title}” in the shade", in_shade)
        if bundled:
            # The system folds several notifications of one app into a group, and a tap on the folded group opens the app as its launcher does: unfold it first.
            self.unfold_above(node)
            node = self.wait_for(f"the notification “{title}” in the unfolded group", in_shade)
        self.capture("shade")
        self.tap(node)

    def unfold_above(self, node: Node) -> None:
        """Taps the nearest `Expand` button that starts no lower than the node: the one of the row or group that holds it."""
        buttons = [other for other in self.screen() if other.get("content-desc") == "Expand" and top(other) <= top(node)]
        if buttons:
            self.tap(max(buttons, key=top))
            time.sleep(2)

    # The screen lock, the emulator's restart, and how the device reaches the node.

    def lock(self) -> None:
        self.shell("input keyevent KEYCODE_SLEEP")
        time.sleep(10)

    def tap_the_pin(self) -> bool:
        """Brings up the lock screen's pad and taps the PIN on it; False while the pad is not on the screen.

        Tapped, not typed: a tap reaches the window it lands on, while typed keys go to whatever holds the input focus, which after a restart may never be the pad.
        """
        self.shell("input keyevent KEYCODE_WAKEUP")
        time.sleep(1)
        self.shell("wm dismiss-keyguard")
        time.sleep(2)
        pad = {node.get("resource-id", ""): node for node in self.screen()}
        keys = [f"{PIN_PAD}{key}" for key in [*PIN, "_enter"]]
        if not all(key in pad for key in keys):
            return False
        for key in keys:
            self.tap(pad[key])
        time.sleep(5)
        return True

    def unlock(self) -> None:
        entered = False
        relocked = False

        def ready() -> bool:
            nonlocal entered, relocked
            if not entered:
                entered = self.tap_the_pin()
                return False
            windows = self.shell("dumpsys window")
            if unlocked(windows):
                return True
            # Even a verified PIN can leave the lock clock above the app. Give this
            # specific stuck transition one fresh sleep/wake cycle within the same wait.
            if not relocked and "isKeyguardShowing=true" in windows and "NotificationShade" in focused_window(windows):
                if self.find(is_lock_clock) is not None:
                    self.lock()
                    relocked = True
                    entered = False
            return False

        wait("the lock screen to release input after the PIN", ready)

    def unlock_after_a_restart(self) -> None:
        """The PIN is entered until the user's storage is open, since the lock screen may not be up at first: the app starts only once it is."""
        def is_open() -> bool:
            state = self.shell("am get-started-user-state 0").strip()
            if state == "RUNNING_LOCKED":
                self.tap_the_pin()
            return state == "RUNNING_UNLOCKED"

        wait("the unlock after the restart", is_open, 120)

    def booted(self) -> None:
        self.run("wait-for-device", timeout=300)

        def done() -> bool:
            try:
                return self.shell("getprop sys.boot_completed").strip() == "1"
            except Failed:
                return False

        wait("the boot to complete", done, 300)

    def become_root(self) -> None:
        """Restarts adbd as root. `adb root` fails when the connection closes before adbd is back, so what counts is who the shell is afterwards."""
        def is_root() -> bool:
            try:
                self.run("wait-for-device")
                if self.shell("id -u").strip() == "0":
                    return True
                self.run("root")
            except Failed:
                pass
            return False

        wait("adb as root", is_root, 120)

    def reach_the_node(self, authority: Path, name: str) -> None:
        """Until the emulator stops or restarts: the run's authority is trusted, the node's name is this device, and its port 443 is the node's."""
        self.become_root()
        store, updatable = "/system/etc/security/cacerts", "/apex/com.android.conscrypt/cacerts"
        self.run("push", str(authority), f"/data/local/tmp/{name}")
        # A copy in memory of the store the system reads, with the authority added, over the system's own place and, where it has one, the updatable one.
        self.shell(f"rm -rf /data/local/tmp/cacerts && mkdir /data/local/tmp/cacerts "
                   f"&& (cp {updatable}/* /data/local/tmp/cacerts/ || cp {store}/* /data/local/tmp/cacerts/) && mount -t tmpfs tmpfs {store} "
                   f"&& cp /data/local/tmp/cacerts/* /data/local/tmp/{name} {store}/ && chown root:root {store}/* && chmod 644 {store}/* "
                   f"&& chcon u:object_r:system_file:s0 {store} {store}/*")
        # Apps see the updatable store through the mount namespace they are forked into, so it is put over in the namespace of each process that forks them.
        self.shell(f"for pid in $(pidof zygote zygote64); do nsenter --mount=/proc/$pid/ns/mnt -- /system/bin/mount --bind {store} {updatable}; done")
        self.shell(f"cp /system/etc/hosts /data/local/tmp/hosts && echo '127.0.0.1 {notices_node.HOST}' >> /data/local/tmp/hosts "
                   f"&& chmod 644 /data/local/tmp/hosts && chcon u:object_r:system_file:s0 /data/local/tmp/hosts "
                   f"&& mount -o bind /data/local/tmp/hosts /system/etc/hosts")
        self.run("reverse", "tcp:443", f"tcp:{NODE_PORT}")
