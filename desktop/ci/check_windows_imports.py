"""Fail when the Windows app imports the Visual C++ runtime, which a machine without the redistributable lacks.

The app links the C runtime statically (desktop/.cargo/config.toml), so its executable must import none of
vcruntime*, msvcp* or the api-ms-win-crt-* forwarders. Reads the PE import table directly, with no Visual Studio tool.

    python ci/check_windows_imports.py <agency-desktop.exe>
"""
import re
import struct
import sys

RUNTIME = re.compile(r"^(vcruntime|msvcp|api-ms-win-crt-)", re.I)


def imported_dlls(data):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    assert data[pe:pe + 4] == b"PE\0\0", "not a PE file"
    sections_count, optional_size = struct.unpack_from("<H12xH", data, pe + 6)
    optional = pe + 24
    assert struct.unpack_from("<H", data, optional)[0] == 0x20B, "not a 64-bit PE file"
    import_rva = struct.unpack_from("<I", data, optional + 112 + 8)[0]
    sections = [struct.unpack_from("<8xIIII", data, optional + optional_size + 40 * index)
                for index in range(sections_count)]

    def offset(rva):
        for size, address, _, raw in sections:
            if address <= rva < address + size:
                return rva - address + raw
        raise AssertionError(f"RVA {rva:#x} is in no section")

    names, entry = [], offset(import_rva)
    while True:
        name_rva = struct.unpack_from("<12xI", data, entry)[0]
        if name_rva == 0:
            return names
        start = offset(name_rva)
        names.append(data[start:data.index(b"\0", start)].decode("ascii"))
        entry += 20


def main():
    names = imported_dlls(open(sys.argv[1], "rb").read())
    print("imports:", ", ".join(names))
    runtime = [name for name in names if RUNTIME.match(name)]
    assert not runtime, f"{sys.argv[1]} imports the Visual C++ runtime: {', '.join(runtime)}"
    print("No Visual C++ runtime import: the app starts without the redistributable.")


if __name__ == "__main__":
    main()
