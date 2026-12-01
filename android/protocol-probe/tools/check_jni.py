"""Check the JNI name/descriptor boundary in the actual optimized release DEX."""

import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

# JNA 5.19.1: native/dispatch.c Java_com_sun_jna_Native_initIDs and native/callback.c.
# https://github.com/java-native-access/jna/blob/5.19.1/native/dispatch.c
P = "Lcom/sun/jna/Pointer;"
C = "Ljava/lang/Class;"
O = "Ljava/lang/Object;"
M = "Ljava/lang/reflect/Method;"
CB = "Lcom/sun/jna/Callback;"
NM = "Lcom/sun/jna/NativeMapped;"
FN = "Lcom/sun/jna/FromNativeConverter;"
JNI = {
    "Pointer": [("<init>", "(J)V"), ("peer", "J")],
    "Native": [("dispose", "()V"), ("fromNative", f"({C}{O}){NM}"),
               ("fromNative", f"({M}{O}){NM}"), ("nativeType", f"({C}){C}"),
               ("toNative", f"(Lcom/sun/jna/ToNativeConverter;{O}){O}"),
               ("fromNative", f"({FN}{O}{M}){O}"),
               ("callbackExceptionHandler", "Lcom/sun/jna/Callback$UncaughtExceptionHandler;")],
    "Structure": [("memory", P), ("typeInfo", "J"), ("getTypeInfo", f"(){P}"),
                  ("newInstance", f"({C}J)Lcom/sun/jna/Structure;"),
                  ("autoRead", "()V"), ("autoWrite", "()V")],
    "Structure$ByValue": [], "Callback": [], "CallbackReference$AttachOptions": [],
    "CallbackReference": [("getCallback", f"({C}{P}Z){CB}"),
                          ("getFunctionPointer", f"({CB}Z){P}"),
                          ("getNativeString", f"({O}Z){P}"),
                          ("initializeThread", f"({CB}Lcom/sun/jna/CallbackReference$AttachOptions;)Ljava/lang/ThreadGroup;")],
    "WString": [("<init>", "(Ljava/lang/String;)V")],
    "NativeMapped": [("toNative", f"(){O}")],
    "IntegerType": [("value", "J")], "PointerType": [("pointer", P)], "JNIEnv": [],
    "Native$ffi_callback": [("invoke", "(JJJ)V")],
    "FromNativeConverter": [("nativeType", f"(){C}")],
    "Callback$UncaughtExceptionHandler": [("uncaughtException", f"({CB}Ljava/lang/Throwable;)V")],
    "Structure$FFIType$FFITypes": [(f"ffi_type_{name}", P) for name in (
        "void", "float", "double", "longdouble", "uint8", "sint8", "uint16", "sint16",
        "uint32", "sint32", "uint64", "sint64", "pointer")],
}


def read_symbols(apk: Path, dexdump: Path) -> tuple[dict, dict]:
    symbols = {}
    orders = {}
    with zipfile.ZipFile(apk) as archive, tempfile.TemporaryDirectory() as directory:
        for name in archive.namelist():
            if not re.fullmatch(r"classes[0-9]*\.dex", name):
                continue
            dex = Path(directory) / name
            dex.write_bytes(archive.read(name))
            dump = subprocess.check_output([str(dexdump), "-a", str(dex)], text=True)
            for block in re.split(r"(?m)^Class #[0-9]+", dump)[1:]:
                descriptor = re.search(r"Class descriptor\s*:\s*'([^']+)'", block)
                if descriptor:
                    symbols[descriptor[1]] = set(re.findall(r"name\s*:\s*'([^']+)'\s+type\s*:\s*'([^']+)'", block))
            for annotation, definition in re.findall(
                    r"(?ms)^Class #[0-9]+ annotations:\n(.*?)^Class #[0-9]+[ \t]+-\n(.*?)(?=^Class #|\Z)", dump):
                descriptor = re.search(r"Class descriptor\s*:\s*'([^']+)'", definition)
                order = re.search(r"VISIBILITY_RUNTIME Lcom/sun/jna/Structure\$FieldOrder; value=\{([^}]+)\}", annotation)
                if descriptor and order:
                    orders[descriptor[1]] = re.findall(r'"([^"]+)"', order[1])
    return symbols, orders


def check_field_orders(generated: Path, orders: dict) -> int:
    expected = {
        "Lcom/sun/jna/Structure$FFIType;": ["size", "alignment", "type", "elements"],
    }
    for source in generated.rglob("*.kt"):
        for fields, name in re.findall(r'@Structure\.FieldOrder\(([^)]+)\)\s+(?:\w+\s+)*class (\w+)', source.read_text()):
            expected[f"Luniffi/agency_client_protocol/{name};"] = re.findall(r'"([^"]+)"', fields)
    if len(expected) <= 1:
        raise AssertionError("No generated structure field orders found")
    for name, fields in expected.items():
        if orders.get(name) != fields:
            raise AssertionError(f"Release DEX lost FieldOrder: {name}: expected {fields}, got {orders.get(name)}")
    return len(expected)


def check(apk: Path, generated: Path, sdk: Path) -> None:
    symbols, orders = read_symbols(apk, sdk / "build-tools/36.0.0/dexdump")
    missing = []
    for name, members in JNI.items():
        descriptor = f"Lcom/sun/jna/{name};"
        if descriptor not in symbols:
            missing.append(descriptor)
        else:
            missing.extend(f"{name}.{member}{signature}" for member, signature in members
                           if (member, signature) not in symbols[descriptor])
    # UniFFI uses Native.register for generated external methods; keep that boundary intact.
    expected = set()
    for source in generated.rglob("*.kt"):
        expected.update(re.findall(r"fun ((?:ffi_|uniffi_)[A-Za-z0-9_]+)\(", source.read_text()))
    if not expected:
        raise AssertionError("No generated native functions found")
    actual = {name for members in symbols.values() for name, _ in members}
    missing.extend(sorted(expected - actual))
    if missing:
        raise AssertionError("Release DEX lost JNI symbols: " + ", ".join(missing))
    count = check_field_orders(generated, orders)
    print(f"Release DEX retains {len(JNI)} JNI classes, {len(expected)} native function names and {count} field orders")


if __name__ == "__main__":
    output = Path(os.environ["PROBE_OUTPUT_DIR"])
    check(output / "apks/app-ffi-universal-release.apk", output / "generated", Path(os.environ["ANDROID_HOME"]))
