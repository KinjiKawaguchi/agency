"""Capture what ended and cannot go on (`--capture-ended`): the page that asks to be added, the chat and the inbox, each with
the reason behind the ⓘ closed and open, inside the CI X display. The start asks no node: what it shows is in the program."""
import time

import inbox_captures as base


def settle(_window):
    """The view takes the steps to what ended by itself, in a few looks of 100 ms."""
    time.sleep(3)


def capture(shown, reason, locale, theme, width):
    arguments = ["--capture-ended", shown, reason, "--language", locale, "--appearance", theme]
    return base.capture_start(arguments, width, f"ended-{shown}-{reason}-{locale}-{theme}-{width}", settle)


def main():
    captured = []
    for locale in ["en", "ja"]:
        for shown in ["page", "message", "decision"]:
            for reason in ["closed", "open"]:
                for theme, width in [("light", 1000), ("dark", 1000), ("light", 390), ("light", 1560)]:
                    captured.append(capture(shown, reason, locale, theme, width))
    assert all(captured), f"{captured.count(False)} of {len(captured)} views did not draw"


if __name__ == "__main__":
    main()
