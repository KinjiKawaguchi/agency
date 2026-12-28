#!/usr/bin/env bash
# Tests the Windows packaging scripts (desktop/release/windows) on a fixture repository, with stand-ins for Inno Setup's
# compiler, the installer it makes, the app and PowerShell (desktop/release/windows/test/fakes). Each rule of a script has a
# case that must fail when the line that holds it is removed. What the stand-ins cannot say (that the real compiler
# accepts agency-desktop.iss, that the real installer installs and starts the app) is exercised by the `installer`
# job of desktop-windows-installer.yml, on a Windows runner.
# shellcheck disable=SC2016  # the text of stand-in scripts
set -euo pipefail
cd "$(dirname "$0")/../../../.."
src="$PWD/desktop/release"
fakes="$src/windows/test/fakes"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }
lacks() { case "$3" in *"$2"*) fail "$1: the output says '$2': $3" ;; esac; }

# pe_file <path> <machine as two bytes, low first, in \x escapes> [<signature>]: a file with a PE header (64 bytes of DOS
# header that point at the PE signature, which is followed by the machine field), and nothing else.
pe_file() {
  {
    printf 'MZ'
    head -c 58 /dev/zero
    printf '\x40\x00\x00\x00'
    # shellcheck disable=SC2059  # the arguments are \x escapes, which printf turns into bytes
    printf "${3:-PE\\x00\\x00}$2"
  } > "$1"
}
pe_file "$work/app-x64.exe" '\x64\x86'
pe_file "$work/app-arm64.exe" '\x64\xaa'
pe_file "$work/app-x86.exe" '\x4c\x01'
pe_file "$work/app-nosig.exe" '\x64\x86' 'PX\x00\x00'
pe_file "$work/app-nomz.exe" '\x64\x86'
printf 'XX' | dd of="$work/app-nomz.exe" conv=notrunc 2>/dev/null
printf 'MZ' > "$work/app-short.exe"
printf '#!/bin/sh\nexit 0\n' > "$work/app-script.exe"

# fixture: a repository with the workspace and the scripts.
fixture() {
  rm -rf "$work/repo" "$work/out"
  mkdir -p "$work/repo/desktop/release/windows" "$work/repo/desktop/packaging" "$work/start-menu"
  printf 'ico' > "$work/repo/desktop/packaging/agency-desktop.ico"
  cp "$src/common.sh" "$work/repo/desktop/release/"
  cp "$src"/windows/*.sh "$src"/windows/*.iss "$work/repo/desktop/release/windows/"
  cd "$work/repo"
  printf '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.3.0"\nedition = "2024"\n' > desktop/Cargo.toml
  git init -q -b main .
  git add -A
  git -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false commit -q -m fixture
  cd "$OLDPWD"
}
in_repo() { (cd "$work/repo" && "$@"); }

# pack <args...>: runs package-installer.sh in the fixture with the stand-in compiler; sets status and output.
pack() {
  : > "$work/iscc.log"
  set +e
  output="$(in_repo env ISCC="${ISCC:-$fakes/iscc}" ISCC_LOG="$work/iscc.log" desktop/release/windows/package-installer.sh "$@" 2>&1)"
  status=$?
  set -e
}
pack_ok() { pack "$work/app-x64.exe" "$work/out"; }

# ---- package-installer.sh
fixture
pack_ok
[ "$status" -eq 0 ] || echo "$output" >&2
expect "a build with an x86-64 exe packs" "$status" 0
short="$(in_repo git rev-parse --short=7 HEAD)"
expect "the installer is named with the version and the commit" "$(basename "$(ls "$work"/out/*.exe)")" "agency-desktop-0.3.0+git${short}-x64-setup.exe"
expect "the compiler is given the versions, the name and the script" "$(cat "$work/iscc.log")" "0.3.0+git${short}|0.3.0.0|agency-desktop-0.3.0+git${short}-x64-setup|agency-desktop.iss"
mentions "it says what it wrote" "agency-desktop-0.3.0+git${short}-x64-setup.exe" "$output"

fixture
pack "$work/app-x64.exe" "$work/out" --release
expect "a release without a tag fails" "$status" 1
mentions "it says the tag" "HEAD is not at the tag desktop-v0.3.0" "$output"
in_repo git tag v0.3.0
in_repo git tag desktop-v0.2.0
pack "$work/app-x64.exe" "$work/out" --release
expect "a release at other tags only fails" "$status" 1
in_repo git tag desktop-v0.3.0
pack "$work/app-x64.exe" "$work/out" --release
expect "a release at its tag, with other tags on the commit, packs" "$status" 0
expect "and is named with the plain version" "$(basename "$(ls "$work"/out/*.exe)")" "agency-desktop-0.3.0-x64-setup.exe"
expect "and the compiler is told the plain version" "$(cut -d'|' -f1,2 "$work/iscc.log")" "0.3.0|0.3.0.0"
in_repo git tag -d desktop-v0.3.0 >/dev/null
in_repo git tag desktop-v0.3.01
pack "$work/app-x64.exe" "$work/out" --release
expect "a tag that only starts like the version is not the tag" "$status" 1

# The file that is packed must be an x86-64 Windows executable.
for bad in app-arm64 app-x86 app-nosig app-nomz app-short app-script; do
  fixture
  pack "$work/$bad.exe" "$work/out"
  expect "$bad is refused" "$status" 1
  mentions "$bad: it says why" "is not an x86-64 Windows executable" "$output"
  expect "$bad: nothing is packed" "$(find "$work/out" -type f | wc -l | tr -d ' ')" 0
done
fixture
pack "$work/missing.exe" "$work/out"
expect "a file that is not there fails" "$status" 1
mentions "it says so" "is not a file" "$output"

# The icon.
fixture
rm "$work/repo/desktop/packaging/agency-desktop.ico"
pack_ok
expect "a build without the icon fails" "$status" 1
mentions "it says so" "desktop/packaging/agency-desktop.ico is missing" "$output"

# The compiler.
fixture
ISCC="$work/no-compiler" pack_ok
expect "a missing compiler fails" "$status" 1
mentions "it says where it looked" "is not at $work/no-compiler" "$output"
printf '#!/bin/sh\nexit 0\n' > "$work/silent-iscc"
chmod +x "$work/silent-iscc"
ISCC="$work/silent-iscc" pack_ok
expect "a compiler that makes no installer fails" "$status" 1
mentions "it says so" "made no" "$output"
printf '#!/bin/sh\necho broken >&2\nexit 3\n' > "$work/failing-iscc"
chmod +x "$work/failing-iscc"
ISCC="$work/failing-iscc" pack_ok
[ "$status" -ne 0 ] || fail "a compiler that fails does not fail the script"
# a stale installer is not taken for the new one
fixture
pack_ok
rm -f "$work"/out/*.exe
ISCC="$work/silent-iscc" pack_ok
expect "no installer after a compiler that wrote none" "$(find "$work/out" -type f | wc -l | tr -d ' ')" 0
fixture
pack_ok
ISCC="$work/silent-iscc" pack_ok
expect "an installer of an earlier run is not taken for this one" "$status" 1

# The version.
fixture
sed -i 's/^version = .*/version = "next"/' "$work/repo/desktop/Cargo.toml"
in_repo git -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false commit -q -am v
pack_ok
expect "a version that does not start with three numbers fails" "$status" 1
mentions "it says so" "does not start with three numbers" "$output"
fixture
sed -i 's/^version = .*/version = "1.20.3-rc.1"/' "$work/repo/desktop/Cargo.toml"
in_repo git -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false commit -q -am v
pack_ok
expect "a version with a suffix packs" "$status" 0
expect "and the numbers are its first three" "$(cut -d'|' -f2 "$work/iscc.log")" "1.20.3.0"

# The arguments.
fixture
pack
expect "no arguments is a usage error" "$status" 2
pack "$work/app-x64.exe" "$work/out" --publish
expect "an unknown flag is a usage error" "$status" 2
pack "$work/app-x64.exe" "$work/out" --release extra
expect "too many arguments is a usage error" "$status" 2

# ---- agency-desktop.iss: what a person is promised, kept in the script.
iss="$src/windows/agency-desktop.iss"
has() { grep -qxF -- "$2" "$iss" || fail "$1: agency-desktop.iss does not hold the line '$2'"; }
has "the AppId never changes" 'AppId={{5358E9EE-8EEA-4891-BD1D-A30506FD693E}'
has "the install is per person" 'PrivilegesRequired=lowest'
has "the program files go to the person's programs directory" 'DefaultDirName={autopf}\Agency'
has "it installs for x86-64 only" 'ArchitecturesAllowed=x64compatible'
has "it runs the app as 64-bit" 'ArchitecturesInstallIn64BitMode=x64compatible'
has "the Start menu entry is the app's, with its icon and the identity its notifications are shown under" 'Name: "{autoprograms}\Agency"; Filename: "{app}\agency-desktop.exe"; IconFilename: "{app}\agency-desktop.ico"; AppUserModelID: "Agency.Desktop"'
has "the setup has the app's icon" 'SetupIconFile={#IconFile}'
has "the icon is installed for the Start menu entry" 'Source: "{#IconFile}"; DestDir: "{app}"; DestName: "agency-desktop.ico"'
has "the product name is on the installer" 'VersionInfoProductName=Agency'
has "the product version is on the installer" 'VersionInfoProductVersion={#NumericVersion}'
has "the product text version is the version" 'VersionInfoProductTextVersion={#AppVersion}'
has "the exe is replaced by an upgrade" 'Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "agency-desktop.exe"; Flags: ignoreversion'
if grep -qiE 'UninstallDelete|localappdata|appdata|desktopicon|PrivilegesRequiredOverridesAllowed' <<<"$(grep -v '^;' "$iss")"; then
  fail "agency-desktop.iss removes or installs what is a person's (UninstallDelete, an app data directory), offers an install for everyone, or puts an icon on the desktop"
fi

# ---- smoke-windows.sh
smoke_env=(env FAKE_APP="$fakes/app" SMOKE_START_MENU="$work/start-menu" SMOKE_SECONDS=2 SMOKE_UNINSTALL_SECONDS=1)
# smoke <env assignments...> -- <args...>
smoke() {
  local assignments=()
  while [ "$1" != -- ]; do assignments+=("$1"); shift; done
  shift
  rm -f "$work/start-menu"/*
  set +e
  output="$("${smoke_env[@]}" "${assignments[@]}" "$src/windows/smoke-windows.sh" "$@" 2>&1)"
  status=$?
  set -e
}

# The stand-in app that the Windows runner builds (standin-app.rs) must answer what smoke-windows.sh asks of the app: --smoke with 0, and the
# development signer's flag, with the other arguments valid, with 2. The Windows installer check runs it on main only, so a pull request
# is not shown the step failing; this pins the two answers in the source, and a compiler, where there is one, runs them.
standin="$src/windows/test/standin-app.rs"
mentions "the stand-in refuses the capture's flag" 'any(|argument| argument == "--capture-ended")' "$(cat "$standin")"
mentions "the stand-in refuses the development signer's flag" 'any(|argument| argument == "--development-signer")' "$(cat "$standin")"
mentions "with the status the smoke test requires" "std::process::exit(2);" "$(cat "$standin")"
if command -v rustc >/dev/null 2>&1; then
  rustc -O -o "$work/standin-app" "$standin" 2>/dev/null
  set +e
  "$work/standin-app" --development-node http://127.0.0.1:4711 --development-account alice --development-signer >/dev/null 2>&1
  expect "the compiled stand-in exits 2 for the development signer's flag" "$?" 2
  "$work/standin-app" --smoke >/dev/null 2>&1
  expect "and 0 for --smoke" "$?" 0
  set -e
fi

smoke -- "$fakes/setup"
[ "$status" -eq 0 ] || echo "$output" >&2
expect "the stand-in installer installs, starts, upgrades and uninstalls" "$status" 0
mentions "the app was started" "stand-in app: smoke" "$output"
mentions "the development signer's flag was refused" "stand-in app: development signer" "$output"
mentions "the capture's flag was refused" "stand-in app: capture: --capture-ended page closed" "$output"
mentions "it was run with the other arguments valid" "development signer: --development-node http://127.0.0.1:4711 --development-account alice --development-signer" "$output"
mentions "it says it passed" "windows smoke test passed" "$output"

smoke FAKE_FAIL=install -- "$fakes/setup"
expect "a failed install fails" "$status" 1
mentions "it names the step" "the installer (install) exited 5" "$output"
mentions "it shows the installer's log" "the installation failed" "$output"
smoke FAKE_FAIL=upgrade -- "$fakes/setup"
expect "a failed upgrade fails" "$status" 1
mentions "it names the step" "the installer (upgrade) exited 6" "$output"
smoke FAKE_NO_EXE=1 -- "$fakes/setup"
expect "an install without the exe fails" "$status" 1
mentions "it says so" "the install has no agency-desktop.exe" "$output"
smoke FAKE_NO_UNINSTALLER=1 -- "$fakes/setup"
expect "an install without an uninstaller fails" "$status" 1
mentions "it says so" "no uninstaller" "$output"
smoke FAKE_NO_SHORTCUT=1 -- "$fakes/setup"
expect "an install without a Start menu entry fails" "$status" 1
mentions "it says so" "no Start menu entry" "$output"
smoke FAKE_SMOKE_STATUS=3 -- "$fakes/setup"
expect "an app that exits non-zero fails" "$status" 1
mentions "it says the status" "--smoke exited 3" "$output"
mentions "it shows what the app said" "stand-in app: smoke" "$output"
smoke FAKE_SIGNER_STATUS=0 -- "$fakes/setup"
expect "an app that takes the development signer's flag fails" "$status" 1
mentions "it says the status" "--development-signer exited 0, not 2" "$output"
mentions "it shows what the app said" "stand-in app: development signer" "$output"
smoke FAKE_CAPTURE_STATUS=0 -- "$fakes/setup"
expect "an app that takes the capture's flag fails" "$status" 1
mentions "it says the status" "--capture-ended exited 0, not 2" "$output"
smoke FAKE_SIGNER_HANGS=1 -- "$fakes/setup"
expect "an app that starts with the development signer's flag fails" "$status" 1
mentions "it says it ran out of time" "--development-signer exited 124, not 2" "$output"
smoke FAKE_SMOKE_HANGS=1 -- "$fakes/setup"
expect "an app that does not exit fails" "$status" 1
mentions "it says it ran out of time" "exited 124" "$output"
smoke FAKE_UNINSTALL_LEAVES=1 -- "$fakes/setup"
expect "an uninstaller that leaves the app fails" "$status" 1
mentions "it says so" "the uninstaller left agency-desktop.exe" "$output"
# a uninstaller that removes the app and leaves the entry
cat > "$work/leaves-entry-setup" <<EOF
#!/bin/bash
"$fakes/setup" "\$@"
dir=""; for arg in "\$@"; do case "\$arg" in /DIR=*) dir="\${arg#/DIR=}" ;; esac; done
printf '#!/bin/bash\nrm -f "%s/agency-desktop.exe"\n' "\$dir" > "\$dir/unins000.exe"
EOF
chmod +x "$work/leaves-entry-setup"
smoke -- "$work/leaves-entry-setup"
expect "an uninstaller that leaves the Start menu entry fails" "$status" 1
mentions "it says so" "the uninstaller left the Start menu entry" "$output"

smoke_env_fast=(SMOKE_UNINSTALL_SECONDS=8)
smoke FAKE_UNINSTALL_SLOW=1 "${smoke_env_fast[@]}" -- "$fakes/setup"
expect "an uninstaller that finishes after it returns is waited for" "$status" 0
smoke FAKE_UNINSTALL_SLOW=1 -- "$fakes/setup"
expect "but not for longer than the time it is given" "$status" 1
smoke -- "$work/missing-setup.exe"
expect "an installer that is not there fails" "$status" 1
mentions "it says so" "is not a file" "$output"
smoke SMOKE_START_MENU="$work/no-such-directory" -- "$fakes/setup"
expect "no Start menu directory fails" "$status" 1
mentions "it says so" "no Start menu directory" "$output"
smoke --
expect "no installer is a usage error" "$status" 2

# ---- verify-signature.sh
# verify <env assignments...> -- <args...>
verify() {
  local assignments=()
  while [ "$1" != -- ]; do assignments+=("$1"); shift; done
  shift
  set +e
  output="$(env PATH="$fakes:$PATH" "${assignments[@]}" "$src/windows/verify-signature.sh" "$@" 2>&1)"
  status=$?
  set -e
}
verify -- "$work/app-x64.exe"
expect "a valid signature passes" "$status" 0
verify -- "$work/app-x64.exe" --signer "SignPath Foundation"
expect "a valid signature by the signer passes" "$status" 0
mentions "it says by whom" "is signed by SignPath Foundation" "$output"
verify FAKE_SIGNATURE=NotSigned FAKE_SUBJECT= -- "$work/app-x64.exe"
expect "an unsigned file fails" "$status" 1
mentions "it says what PowerShell said" "'NotSigned'" "$output"
for answer in HashMismatch UnknownError NotTrusted valid; do
  verify FAKE_SIGNATURE="$answer" -- "$work/app-x64.exe"
  expect "'$answer' is not a valid signature" "$status" 1
  verify FAKE_SIGNATURE="$answer" -- "$work/app-x64.exe" --signer "SignPath Foundation"
  expect "'$answer' by the signer is not a valid signature either" "$status" 1
done
verify FAKE_SIGNATURE= -- "$work/app-x64.exe"
expect "no answer fails" "$status" 1
app="$work/app-x64.exe"
sp=(--signer "SignPath Foundation")
verify FAKE_SUBJECT=$'CN=Someone\nO=Someone Else\nC=US' -- "$app" "${sp[@]}"
expect "a signature by someone else fails" "$status" 1
mentions "it says who signed" "Someone Else" "$output"
verify FAKE_SUBJECT=$'CN=O=SignPath Foundation\nO=Other\nC=US' -- "$app" "${sp[@]}"
expect "a certificate whose name only holds the words fails" "$status" 1
verify FAKE_SUBJECT=$'CN=SignPath Foundation Fake\nO=SignPath Foundation Fake' -- "$app" "${sp[@]}"
expect "an organization that only starts with the name fails" "$status" 1
verify FAKE_SUBJECT= -- "$app" "${sp[@]}"
expect "no subject fails" "$status" 1
# A value that holds the words of another attribute is one line, quoted or broken over lines: it is not that attribute.
verify FAKE_SUBJECT=$'CN="Evil, O=SignPath Foundation, Ltd"\nO=Evil Corp' -- "$app" "${sp[@]}"
expect "a quoted name that holds ', O=SignPath Foundation,' fails" "$status" 1
verify FAKE_SUBJECT=$'CN="x\nO=SignPath Foundation\nL=y"\nO=Evil Corp' -- "$app" "${sp[@]}"
expect "a quoted name with a line break that holds O=SignPath Foundation fails" "$status" 1
verify FAKE_SUBJECT=$'O=SignPath Foundation\nCN="a"' -- "$app" "${sp[@]}"
expect "a quote in the name is refused even when the organization is right" "$status" 1
mentions "it says why" "not a plain attribute" "$output"
verify FAKE_SUBJECT=$'O=SignPath Foundation\nCN=a\\b' -- "$app" "${sp[@]}"
expect "a backslash in the name is refused even when the organization is right" "$status" 1
verify FAKE_SUBJECT=$'O=SignPath Foundation\nnot an attribute' -- "$app" "${sp[@]}"
expect "a line that is not an attribute is refused even when the organization is right" "$status" 1
verify FAKE_SUBJECT=$'O=SignPath Foundation\nO=Evil Corp' -- "$app" "${sp[@]}"
expect "an organization among others passes: the subject names it on a line of its own" "$status" 0
verify FAKE_SUBJECT=$'O=SignPath Foundation\n' FAKE_ISSUER=$'\nO=Test Authority\n\n' -- "$app" "${sp[@]}" --issuer "Test Authority"
expect "blank lines in the names are left out" "$status" 0
verify FAKE_SUBJECT=$'\nO=SignPath Foundation\n\nC=US' -- "$app" "${sp[@]}"
expect "a blank line inside the subject is left out" "$status" 0
# A grep that stops at its first answer (fakes/early-grep, as `grep` first on PATH) decides as one that reads everything: each check
# of the names reads a text that is whole before grep starts. The names here are longer than a pipe holds, with the line that decides
# near the top, so a text still being written when grep stops would not be whole.
early="$work/early-reader"
mkdir -p "$early"
ln -sf "$fakes/early-grep" "$early/grep"
long="$(for n in $(seq 1 120); do printf 'OU=%0900d\n' "$n"; done)"
verify PATH="$early:$fakes:$PATH" FAKE_SUBJECT=$'O=SignPath Foundation\nCN=a\\b' FAKE_ISSUER="$long"$'\nO=Test Authority' -- "$app" "${sp[@]}"
expect "a backslash in the name is refused by a grep that stops at its first answer" "$status" 1
mentions "it says why" "not a plain attribute" "$output"
verify PATH="$early:$fakes:$PATH" FAKE_SUBJECT="O=SignPath Foundation"$'\n'"$long" -- "$app" "${sp[@]}"
expect "the signer is found by a grep that stops at its first answer" "$status" 0
verify PATH="$early:$fakes:$PATH" FAKE_ISSUER="O=Test Authority"$'\n'"$long" -- "$app" "${sp[@]}" --issuer "Test Authority"
expect "the issuer is found by a grep that stops at its first answer" "$status" 0
# The issuer.
verify -- "$app" "${sp[@]}" --issuer "Test Authority"
expect "a certificate from the issuer passes" "$status" 0
mentions "it says who issued" "issued by Test Authority" "$output"
verify FAKE_ISSUER=$'CN=Other CA\nO=Other CA' -- "$app" "${sp[@]}" --issuer "Test Authority"
expect "a certificate from another issuer fails" "$status" 1
mentions "it says who issued" "Other CA" "$output"
verify FAKE_ISSUER=$'CN="x, O=Test Authority"\nO=Other CA' -- "$app" --issuer "Test Authority"
expect "a quoted issuer name that holds the words fails" "$status" 1
verify FAKE_ISSUER=$'CN=Test Authority Fake\nO=Test Authority Fake' -- "$app" --issuer "Test Authority"
expect "an issuer that only starts with the name fails" "$status" 1
verify FAKE_ISSUER=$'O=Test Authority\nCN="a"' -- "$app" --issuer "Test Authority"
expect "a quote in the issuer's name is refused" "$status" 1
verify FAKE_SUBJECT=$'O=Test Authority' FAKE_ISSUER=$'O=Other CA' -- "$app" --issuer "Test Authority"
expect "the issuer is not the organization the file is signed by" "$status" 1
verify FAKE_SUBJECT=$'O=Someone Else' -- "$app" "${sp[@]}" --issuer "Test Authority"
expect "the issuer being right does not make up for the signer" "$status" 1
verify FAKE_ISSUER=$'O=Test Authority' FAKE_SUBJECT=$'O=SignPath Foundation' -- "$app" --issuer "Test Authority"
expect "the issuer alone is checked when only it is asked for" "$status" 0
# The time stamp.
for stamp in False false ""; do
  verify FAKE_TIMESTAMP="$stamp" -- "$app"
  expect "a signature with no time stamp ('$stamp') fails" "$status" 1
  verify FAKE_TIMESTAMP="$stamp" -- "$app" "${sp[@]}"
  expect "a signature by the signer with no time stamp ('$stamp') fails" "$status" 1
done
mentions "it says why" "without a timestamp" "$output"
# The file's version resource.
verify -- "$app" --product-name Agency --product-version 0.0.0
expect "a file with the product name and version passes" "$status" 0
verify FAKE_PRODUCT_NAME=Other -- "$app" --product-name Agency
expect "another product name fails" "$status" 1
mentions "it says what it found" "'Other'" "$output"
verify FAKE_PRODUCT_NAME="Agency Fake" -- "$app" --product-name Agency
expect "a product name that only starts with the name fails" "$status" 1
verify FAKE_PRODUCT_VERSION=0.0.1 -- "$app" --product-version 0.0.0
expect "another product version fails" "$status" 1
mentions "it says what it found" "'0.0.1'" "$output"
verify FAKE_PRODUCT_VERSION=0.0.01 -- "$app" --product-version 0.0.0
expect "a product version that only starts with the version fails" "$status" 1
verify FAKE_PRODUCT_NAME=Other FAKE_PRODUCT_VERSION=9 -- "$app"
expect "the product is not checked when it is not asked for" "$status" 0
verify -- "$work/missing.exe"
expect "a file that is not there is a usage error" "$status" 2
verify -- "$work/app-x64.exe" --signer
expect "--signer without a name is a usage error" "$status" 2
verify -- "$work/app-x64.exe" --signer ""
expect "--signer with an empty name is a usage error" "$status" 2
verify -- "$work/app-x64.exe" --other x
expect "another flag is a usage error" "$status" 2
for flag in --issuer --product-name --product-version; do
  verify -- "$work/app-x64.exe" "$flag"
  expect "$flag without a value is a usage error" "$status" 2
  verify -- "$work/app-x64.exe" "$flag" ""
  expect "$flag with an empty value is a usage error" "$status" 2
done
verify --
expect "no file is a usage error" "$status" 2
# No PowerShell on PATH: the check fails, it is not skipped.
mkdir -p "$work/bin"
for tool in sed tr grep; do ln -sf "$(command -v "$tool")" "$work/bin/$tool"; done
set +e
output="$(env PATH="$work/bin" "$(command -v bash)" "$src/windows/verify-signature.sh" "$work/app-x64.exe" 2>&1)"
status=$?
set -e
expect "no PowerShell fails" "$status" 1
mentions "it says so" "neither powershell nor pwsh" "$output"
# PowerShell 7 is named pwsh: it is taken when Windows PowerShell is not there.
mkdir -p "$work/bin-pwsh"
for tool in sed tr grep; do ln -sf "$(command -v "$tool")" "$work/bin-pwsh/$tool"; done
ln -sf "$fakes/powershell" "$work/bin-pwsh/pwsh"
set +e
output="$(env PATH="$work/bin-pwsh" "$(command -v bash)" "$src/windows/verify-signature.sh" "$work/app-x64.exe" 2>&1)"
status=$?
set -e
expect "pwsh alone is enough" "$status" 0

if [ "$failures" -gt 0 ]; then
  echo "$failures check(s) failed" >&2
  exit 1
fi
echo "The Windows packaging scripts pass their tests."
