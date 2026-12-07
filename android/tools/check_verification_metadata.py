"""Check that explicitly versioned Gradle coordinates have verification metadata."""
from __future__ import annotations

import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
METADATA = ROOT / "gradle" / "verification-metadata.xml"
COORDINATE = re.compile(r"(?<![\w.-])([\w.-]+):([\w.-]+):([\w.+-]+)(?:@\w+)?(?![\w.-])")
NS = {"g": "https://schema.gradle.org/dependency-verification"}


def declared_coordinates() -> set[tuple[str, str, str]]:
    coordinates: set[tuple[str, str, str]] = set()
    for path in ROOT.rglob("*.gradle.kts"):
        if any(part in {"build", ".gradle"} for part in path.parts):
            continue
        for match in COORDINATE.finditer(path.read_text(encoding="utf-8")):
            coordinates.add(match.groups())
    return coordinates


def recorded_coordinates() -> set[tuple[str, str, str]]:
    root = ET.parse(METADATA).getroot()
    return {
        (component.attrib["group"], component.attrib["name"], component.attrib["version"])
        for component in root.findall("g:components/g:component", NS)
    }


def main() -> int:
    declared = declared_coordinates()
    recorded = recorded_coordinates()
    missing = sorted(declared - recorded)
    if missing:
        print("Missing Gradle verification metadata:", file=sys.stderr)
        for group, name, version in missing:
            print(f"  {group}:{name}:{version}", file=sys.stderr)
        return 1
    print(f"Verified {len(declared)} explicitly versioned Gradle coordinates.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
