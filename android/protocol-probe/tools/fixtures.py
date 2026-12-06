"""Extract public inputs only; private test seeds never enter the APK."""

import base64
import json
from pathlib import Path


def key_cases(vectors: dict) -> list:
    fingerprint = vectors["fingerprint"]
    p256 = vectors["p256Device"]
    return [
        [vectors["publicKey"], fingerprint, "d-" + fingerprint[:12],
         "-".join(fingerprint[i:i + 4] for i in (0, 4, 8)), True],
        [p256["publicKey"], p256["fingerprint"], p256["deviceId"],
         p256["pairingCode"], False],
    ]


def invalid_keys(vectors: dict) -> list[str]:
    p256 = vectors["p256Device"]["publicKey"]
    point = base64.b64decode(p256.removeprefix("p256:"), validate=True)
    malformed = [bytes([2]) + point[1:33], point[:-1] + bytes([point[-1] ^ 1]),
                 bytes([5]) + point[1:]]
    return ["", "p256:AA==", "x" * 129] + [
        item["publicKey"] for group in vectors["weakKeys"].values() for item in group
    ] + ["p256:" + base64.b64encode(raw).decode() for raw in malformed] + [
        p256.rstrip("="), vectors["publicKey"].rstrip("="),
    ]


def envelope_cases(vectors: dict) -> list:
    cases = [[vectors[name]["canonical"], vectors[name]["signer"],
              vectors["device"]["publicKey"], vectors[name]["signature"]]
             for name in ["envelope", "commentEnvelope", "prioritizeEnvelope"]]
    p256 = vectors["p256Device"]
    all_cases = cases + [[vectors["commentEnvelope"]["canonical"], p256["deviceId"],
                         p256["publicKey"], p256["commentSignature"]]]
    return [case + [json.dumps({"body": json.loads(case[0]), "signer": case[1],
                              "signature": case[3]}, sort_keys=True,
                             ensure_ascii=False, separators=(",", ":"))] for case in all_cases]


def message_cases(vectors: dict) -> list:
    cases = [[vectors[name]["canonical"], vectors[name]["signer"],
              vectors[name].get("publicKey", vectors["device"]["publicKey"]),
              vectors[name]["signature"]]
             for name in ["message", "messageWithReply", "messageP256"]]
    return [case + [json.dumps({"body": json.loads(case[0]), "signer": case[1],
                              "signature": case[3]}, sort_keys=True,
                             ensure_ascii=False, separators=(",", ":"))] for case in cases]


def kotlin(value: str | bool) -> str:
    return json.dumps(value).replace("$", "\\$")


def records(name: str, kind: str, cases: list) -> str:
    rows = ",\n".join("    " + kind + "(" + ", ".join(map(kotlin, case)) + ")" for case in cases)
    return f"val {name} = listOf(\n{rows}\n)\n\n"


def generate_fixtures(output: Path, repository: Path) -> None:
    vectors = json.loads((repository / "testdata/vectors.json").read_text())
    rejected = ",\n".join("    " + kotlin(key) for key in invalid_keys(vectors))
    destination = output / "generated/org/example/protocolprobe/PublicVectors.kt"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(
        "package org.example.protocolprobe\n\n"
        + records("validKeys", "KeyCase", key_cases(vectors))
        + f"val invalidKeys = listOf(\n{rejected}\n)\n\n"
        + records("envelopes", "EnvelopeCase", envelope_cases(vectors))
        + records("messages", "MessageCase", message_cases(vectors))
        + "val envelopeSignature = " + kotlin(vectors["p256Device"]["commentSignature"]) + "\n"
        + "val otherKindSignature = " + kotlin(vectors["messageP256"]["signature"]) + "\n"
    )
