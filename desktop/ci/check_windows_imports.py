"""Fail when the Windows app imports the Visual C++ runtime, which a machine without the redistributable lacks.

The app links the C runtime statically (desktop/.cargo/config.toml), so its executable must import none of
vcruntime*, msvcp* or the api-ms-win-crt-* forwarders, directly or delay-loaded. Reads the PE import tables directly,
with no Visual Studio tool. ci/test_windows_imports.py checks it on synthetic executables.

    python ci/check_windows_imports.py <agency-desktop.exe>
"""
import re
import struct
import sys

RUNTIME = re.compile(r"^(vcruntime|msvcp|api-ms-win-crt-)", re.I)
IMPORTS, DELAY_IMPORTS = 1, 13
# Each table's entry size and where the DLL name's RVA sits in it.
TABLES = {IMPORTS: (20, 12), DELAY_IMPORTS: (32, 4)}


def imported_dlls(data):
    """The DLL names of the import and delay-load tables of a 64-bit PE file."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    assert data[pe:pe + 4] == b"PE\0\0", "not a PE file"
    sections_count, optional_size = struct.unpack_from("<H12xH", data, pe + 6)
    optional = pe + 24
    assert struct.unpack_from("<H", data, optional)[0] == 0x20B, "not a 64-bit PE file"
    sections = [struct.unpack_from("<8xIIII", data, optional + optional_size + 40 * index)
                for index in range(sections_count)]

    def offset(rva):
        for size, address, _, raw in sections:
            if address <= rva < address + size:
                return rva - address + raw
        raise AssertionError(f"RVA {rva:#x} is in no section")

    names = []
    for table, (entry_size, name_at) in TABLES.items():
        rva = struct.unpack_from("<I", data, optional + 112 + 8 * table)[0]
        entry = offset(rva) if rva else None
        while entry is not None and any(data[entry:entry + entry_size]):
            start = offset(struct.unpack_from("<I", data, entry + name_at)[0])
            names.append(data[start:data.index(b"\0", start)].decode("ascii"))
            entry += entry_size
    return names


def runtime_imports(data):
    return [name for name in imported_dlls(data) if RUNTIME.match(name)]


def main():
    data = open(sys.argv[1], "rb").read()
    print("imports:", ", ".join(imported_dlls(data)))
    runtime = runtime_imports(data)
    assert not runtime, f"{sys.argv[1]} imports the Visual C++ runtime: {', '.join(runtime)}"
    print("No Visual C++ runtime import: the app starts without the redistributable.")


if __name__ == "__main__":
    main()
