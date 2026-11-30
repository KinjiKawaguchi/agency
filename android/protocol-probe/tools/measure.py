"""Fail the gate on oversized APKs or native libraries that cannot load at 16 KB."""

import json
import os
from pathlib import Path
import struct
import subprocess
import zipfile

MAX_ADDED_BYTES = 5_000_000
PAGE_SIZE = 16_384
ABIS = ("arm64-v8a", "x86_64")
LIBRARIES = {"libagency_client_protocol.so", "libjnidispatch.so"}


def check_elf(data: bytes) -> None:
    if data[:6] != b"\x7fELF\x02\x01":
        raise ValueError("Expected a 64-bit little-endian ELF")
    offset = struct.unpack_from("<Q", data, 32)[0]
    entry_size, count = struct.unpack_from("<HH", data, 54)
    if entry_size != 56 or offset + entry_size * count > len(data):
        raise ValueError("Invalid ELF program header table")
    headers = [struct.unpack_from("<IIQQQQQQ", data, offset + entry_size * i) for i in range(count)]
    loads = [row for row in headers if row[0] == 1]
    if not loads or any(row[7] < PAGE_SIZE for row in loads):
        raise ValueError("ELF LOAD alignment is below 16 KB")
    for row in loads:
        if (row[2] - row[3]) % PAGE_SIZE:
            raise ValueError("ELF LOAD offset and address disagree at 16 KB")
    for relro in (row for row in headers if row[0] == 0x6474E552):
        end = relro[3] + relro[6]
        if end % PAGE_SIZE == 0:
            continue
        protected_end = (end + PAGE_SIZE - 1) // PAGE_SIZE * PAGE_SIZE
        for load in (row for row in loads if row[1] & 2):
            if load[3] < protected_end and load[3] + load[6] > end:
                raise ValueError("ELF RELRO protection overlaps writable data at 16 KB")


def check_zip(apk: Path, zipalign: Path) -> None:
    subprocess.run([str(zipalign), "-c", "-P", "16", "4", str(apk)], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def check_size(baseline: int, ffi: int) -> int:
    added = ffi - baseline
    if added < 0 or added > MAX_ADDED_BYTES:
        raise ValueError("Added APK size is outside the 0–5 MB gate")
    return added


def inspect_apk(apk: Path, zipalign: Path, expected_abis: tuple[str, ...]) -> dict:
    check_zip(apk, zipalign)
    libraries = {}
    with zipfile.ZipFile(apk) as archive:
        for entry in archive.infolist():
            if entry.filename.endswith(".so"):
                if entry.compress_type != zipfile.ZIP_STORED:
                    raise ValueError("Native libraries must be uncompressed")
                check_elf(archive.read(entry))
                libraries[entry.filename] = entry.file_size
    expected = {f"lib/{abi}/{library}" for abi in expected_abis for library in LIBRARIES}
    if set(libraries) != expected:
        raise ValueError("APK native library inventory differs from the declared ABIs")
    return {"bytes": apk.stat().st_size, "native_libraries": libraries}


def measure(output: Path, sdk: Path) -> dict:
    zipalign = sdk / "build-tools/36.0.0/zipalign"
    metrics = {}
    for name, abis in [("arm64-v8a", (ABIS[0],)), ("x86_64", (ABIS[1],)), ("universal", ABIS)]:
        baseline = inspect_apk(output / f"apks/app-baseline-{name}-release.apk", zipalign, ())
        ffi = inspect_apk(output / f"apks/app-ffi-{name}-release.apk", zipalign, abis)
        added = check_size(baseline["bytes"], ffi["bytes"])
        metrics[name] = {"baseline": baseline, "ffi": ffi, "added_bytes": added}
    return metrics


if __name__ == "__main__":
    output = Path(os.environ["PROBE_OUTPUT_DIR"])
    sdk = Path(os.environ["ANDROID_HOME"])
    metrics = measure(output, sdk)
    (output / "apk-metrics.json").write_text(json.dumps(metrics, indent=2) + "\n")
    print(json.dumps(metrics, indent=2))
