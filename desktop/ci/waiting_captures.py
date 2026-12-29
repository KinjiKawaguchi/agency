"""Capture the page that asks to be added while its request waits (`--capture-waiting`), for one org waited for, for two,
and for two of three with the explanation of how it is approved open, inside the CI X display. The start asks no node: what it shows is in the program."""
import time

import inbox_captures as base


def settle(_window):
    """The page says what it waits for at once."""
    time.sleep(3)


def capture(orgs, locale, theme, width):
    arguments = ["--capture-waiting", orgs, "--language", locale, "--appearance", theme]
    return base.capture_start(arguments, width, f"waiting-{orgs}-{locale}-{theme}-{width}", settle)


def main():
    captured = []
    for locale in ["en", "ja"]:
        for orgs in ["one", "two", "two-of-three"]:
            for theme, width in [("light", 1000), ("dark", 1000), ("light", 390), ("light", 1560)]:
                captured.append(capture(orgs, locale, theme, width))
    assert all(captured), f"{captured.count(False)} of {len(captured)} views did not draw"


if __name__ == "__main__":
    main()
