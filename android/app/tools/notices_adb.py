"""The calls of adb of the check of the notices, and what is done when one does not come back.

A call that only reads is made once more, after the device has answered a short call; where it does not answer, adb connects to it again first. A call that changes
something on the device is made once. What stood still is told in words of its own (`StoodStill`), apart from a wrong answer of the app (`Failed`).
"""
import subprocess
import time
from typing import Callable, TypeVar

ANSWER_SECONDS = 10
CONNECT_SECONDS = 30

Answer = TypeVar("Answer")


class Failed(Exception):
    """The device answered, and not with what the check expects."""


class StoodStill(Exception):
    """A call of adb did not come back: nothing is known of the app."""


def expect(condition: bool, what: str) -> None:
    if not condition:
        raise Failed(what)


class AppTime:
    """The time the app has had: the clock without the time in which a reading call stood still. One check drives one device, so there is one."""

    def __init__(self) -> None:
        self.stood_still = 0.0

    def now(self) -> float:
        return time.monotonic() - self.stood_still


APP_TIME = AppTime()


def wait(what: str, read: Callable[[], object], seconds: int = 60) -> None:
    end = APP_TIME.now() + seconds
    while not read():
        expect(APP_TIME.now() < end, f"{what}: not within {seconds} s")
        time.sleep(1)


class Adb:
    def __init__(self, adb: list[str]) -> None:
        self.adb = adb
        # What the device's ports lead to, which ends with the connection: (the device's, this machine's).
        self.reversed: list[tuple[str, str]] = []
        self.is_gone = False

    def call(self, *arguments: str, timeout: int) -> str:
        done = subprocess.run([*self.adb, *arguments], capture_output=True, text=True, timeout=timeout)
        expect(done.returncode == 0, f"adb {' '.join(arguments)} failed: {done.stdout}{done.stderr}")
        return done.stdout

    def run(self, *arguments: str, timeout: int = 90) -> str:
        """A call that may change the device: made once, whatever becomes of it."""
        try:
            return self.call(*arguments, timeout=timeout)
        except subprocess.TimeoutExpired as stuck:
            found = self.find_what_stood_still(stuck)
            raise StoodStill(f"{found} The call may have changed the device, so it is not made again: adb {' '.join(arguments)}") from stuck

    def read(self, *arguments: str, timeout: int = 90) -> str:
        """A call that only reads: made once more when it does not come back."""
        return self.twice(lambda: self.call(*arguments, timeout=timeout))

    def shell(self, command: str, timeout: int = 90) -> str:
        return self.run("shell", command, timeout=timeout)

    def ask(self, command: str, timeout: int = 90) -> str:
        """A command of the device's shell that only reads."""
        return self.read("shell", command, timeout=timeout)

    def reverse(self, device: str, machine: str) -> None:
        """The device's port leads to this machine's, also after adb has connected again."""
        self.run("reverse", device, machine)
        self.reversed = [(device, machine)]

    def twice(self, read: Callable[[], Answer]) -> Answer:
        began = time.monotonic()
        try:
            return read()
        except subprocess.TimeoutExpired as stuck:
            found = self.find_what_stood_still(stuck)
            APP_TIME.stood_still += time.monotonic() - began
            print(f"{found} Asking once more.", flush=True)
        try:
            return read()
        except subprocess.TimeoutExpired as stuck:
            raise StoodStill(f"{self.find_what_stood_still(stuck)} It was the second time in a row.") from stuck

    def find_what_stood_still(self, stuck: subprocess.TimeoutExpired) -> str:
        """Names it, and connects again where the device does not answer. Raises `StoodStill` when it does not answer after that either."""
        what = f"A call of adb did not come back within {stuck.timeout:.0f} s"
        if self.answers("shell", "true"):
            return f"{what}, and the device answers another one: only that call stood still."
        self.answers("reconnect")
        end = time.monotonic() + CONNECT_SECONDS
        while time.monotonic() < end:
            if self.answers("shell", "true") and all(self.answers("reverse", *ports) for ports in self.reversed):
                return f"{what}, and the device answers over a new connection: the connection stood still."
            time.sleep(1)
        self.is_gone = True
        raise StoodStill(f"{what}, and the device does not answer over a new connection either: the emulator stood still.") from stuck

    def answers(self, *arguments: str) -> bool:
        try:
            self.call(*arguments, timeout=ANSWER_SECONDS)
            return True
        except (Failed, subprocess.TimeoutExpired):
            return False
