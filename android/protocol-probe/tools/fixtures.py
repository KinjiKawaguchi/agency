"""Extract public inputs only; private test seeds never enter the APK."""

import json
from pathlib import Path


def generate_fixtures(output: Path, repository: Path) -> None:
    vectors = json.loads((repository / "testdata/vectors.json").read_text())
    fingerprint = vectors["fingerprint"]
    p256 = vectors["p256Device"]
    cases = [
        [vectors["publicKey"], fingerprint, "d-" + fingerprint[:12],
         "-".join(fingerprint[i:i + 4] for i in (0, 4, 8)), True],
        [p256["publicKey"], p256["fingerprint"], p256["deviceId"],
         p256["pairingCode"], False],
    ]
    invalid = ["", "p256:AA==", "x" * 129] + [
        item["publicKey"]
        for group in vectors["weakKeys"].values()
        for item in group
    ]
    accepted = ",\n".join(
        "    KeyCase(" + ", ".join(json.dumps(value) for value in case) + ")"
        for case in cases
    )
    rejected = ",\n".join("    " + json.dumps(key) for key in invalid)
    destination = output / "generated/org/example/protocolprobe/PublicVectors.kt"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(
        "package org.example.protocolprobe\n\n"
        f"val validKeys = listOf(\n{accepted}\n)\n\n"
        f"val invalidKeys = listOf(\n{rejected}\n)\n"
    )
