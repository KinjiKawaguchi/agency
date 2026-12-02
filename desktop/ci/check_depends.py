"""Fail when the Linux binary links a library whose package desktop/packaging/README.md does not name in Depends.

Only the libraries the binary names itself (ELF NEEDED) are checked here; the ones GPUI opens at run time (Vulkan,
Wayland) show up in the release workflow's start in a clean container. libc6 is added by the Debian package itself.

    python ci/check_depends.py <binary> [<readme>]
"""
import os
import pathlib
import re
import subprocess
import sys


# The tools' messages are parsed, so they must not be translated.
ENV = {**os.environ, "LC_ALL": "C"}


def run(*command, check=True):
    return subprocess.run(command, check=check, text=True, capture_output=True, env=ENV)


def depends(readme):
    lines = re.findall(r"^<!-- Depends: (.*) -->$", readme.read_text(), re.M)
    assert len(lines) == 1, f"{readme} needs exactly one '<!-- Depends: ... -->' line"
    return {name.strip() for name in lines[0].split(",")}


def needed(binary):
    names = re.findall(r"\(NEEDED\)\s+Shared library: \[(.+?)\]", run("readelf", "-d", "--wide", binary).stdout)
    assert names, f"{binary} names no shared library"
    return names


def package_of(binary, soname):
    if soname.startswith("ld-linux"):
        return "libc6"  # the dynamic loader, which ldd lists without a path to resolve
    match = re.search(rf"^\s*{re.escape(soname)} => (\S+)", run("ldd", binary).stdout, re.M)
    assert match, f"{soname} is not found on this machine"
    path = pathlib.Path(match.group(1)).resolve()
    # dpkg keeps some files under /usr/lib and others under /lib; the merged /usr makes both the same file.
    for candidate in (str(path), re.sub(r"^/usr/lib/", "/lib/", str(path))):
        owner = run("dpkg", "-S", candidate, check=False)
        if owner.returncode == 0:
            return owner.stdout.split(":")[0].strip()
    raise AssertionError(f"no package owns {path} ({soname})")


def main():
    binary = sys.argv[1]
    readme = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else pathlib.Path(__file__).parents[1] / "packaging" / "README.md")
    listed = depends(readme)
    packages = {soname: package_of(binary, soname) for soname in needed(binary)}
    missing = sorted({package for package in packages.values() if package != "libc6" and package not in listed})
    for soname, package in sorted(packages.items()):
        print(f"{soname}: {package}")
    assert not missing, f"Depends in {readme} does not name: {', '.join(missing)}"
    print(f"Every linked library's package is in the Depends line of {readme}.")


if __name__ == "__main__":
    main()
