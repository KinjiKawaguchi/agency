"""check_windows_imports.py on synthetic 64-bit executables: it must find every import and refuse the C++ runtime.

    python ci/test_windows_imports.py
"""
import pathlib
import struct
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from check_windows_imports import DELAY_IMPORTS, IMPORTS, imported_dlls, runtime_imports  # noqa: E402

SECTION_RVA, SECTION_RAW, SECTION_SIZE = 0x1000, 0x400, 0x1000


def executable(imports=(), delayed=()):
    """A PE32+ file with one section holding the import table, the delay-load table and the DLL names."""
    image = bytearray(SECTION_RAW + SECTION_SIZE)
    struct.pack_into("<2sI", image, 0, b"MZ", 0)
    struct.pack_into("<I", image, 0x3C, 0x80)
    image[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<HH12xHH", image, 0x84, 0x8664, 1, 240, 0x22)
    optional = 0x98
    struct.pack_into("<H", image, optional, 0x20B)
    import_rva, delay_rva, names_rva = SECTION_RVA, SECTION_RVA + 0x200, SECTION_RVA + 0x400
    struct.pack_into("<II", image, optional + 112 + 8 * IMPORTS, import_rva if imports else 0, 0)
    struct.pack_into("<II", image, optional + 112 + 8 * DELAY_IMPORTS, delay_rva if delayed else 0, 0)
    struct.pack_into("<8sIIII", image, optional + 240, b".idata", SECTION_SIZE, SECTION_RVA, SECTION_SIZE, SECTION_RAW)
    raw = lambda rva: rva - SECTION_RVA + SECTION_RAW  # noqa: E731
    for table_rva, entry_size, name_at, dlls in ((import_rva, 20, 12, imports), (delay_rva, 32, 4, delayed)):
        for index, dll in enumerate(dlls):
            name = names_rva
            image[raw(name):raw(name) + len(dll) + 1] = dll.encode() + b"\0"
            names_rva += 32
            struct.pack_into("<I", image, raw(table_rva) + index * entry_size + name_at, name)
    return bytes(image)


def main():
    system = executable(["KERNEL32.dll", "USER32.dll", "ucrtbase.dll"])
    assert imported_dlls(system) == ["KERNEL32.dll", "USER32.dll", "ucrtbase.dll"], imported_dlls(system)
    assert runtime_imports(system) == []
    for dll in ("VCRUNTIME140.dll", "MSVCP140.dll", "api-ms-win-crt-runtime-l1-1-0.dll"):
        assert runtime_imports(executable(["KERNEL32.dll", dll])) == [dll], dll
    delayed = executable(["KERNEL32.dll"], delayed=["USER32.dll", "vcruntime140_1.dll"])
    assert imported_dlls(delayed) == ["KERNEL32.dll", "USER32.dll", "vcruntime140_1.dll"], imported_dlls(delayed)
    assert runtime_imports(delayed) == ["vcruntime140_1.dll"]
    print("The import check finds direct and delay-loaded imports and refuses the C++ runtime.")


if __name__ == "__main__":
    main()
