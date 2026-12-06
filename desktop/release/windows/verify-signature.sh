#!/bin/bash
# Fails unless the file carries a valid, time-stamped Authenticode signature (Windows PowerShell's
# Get-AuthenticodeSignature) and, with the options below, unless the certificate and the file name who they should. It runs
# after the signing step, so that a signing request that came back unsigned, or signed by someone else, does not go on to the
# smoke test as a release. It never skips: no PowerShell, or an answer that is not a signature, fails.
#
#   desktop/release/windows/verify-signature.sh <installer.exe> [--signer <organization>] [--issuer <organization>]
#                                                [--product-name <name>] [--product-version <version>]
#
# --signer and --issuer name the O= attribute of the certificate's subject and of its issuer. The names are read one
# attribute to a line (SubjectName.Format($true)) and a whole line must be `O=<organization>`: the text of a subject that
# is cut at its commas would let `CN="x, O=SignPath Foundation, y"` pass. A name that needed quoting or escaping (it has a
# quote or a backslash) is refused, as is a line that is not an attribute: the certificates that are asked for have none.
# --product-name and --product-version are the file's version resource, which SignPath checks when it signs.
set -euo pipefail

usage() {
  echo "usage: $0 <installer.exe> [--signer <organization>] [--issuer <organization>] [--product-name <name>] [--product-version <version>]" >&2
  exit 2
}
[ $# -ge 1 ] || usage
file="$1"
shift
signer="" issuer="" product_name="" product_version=""
while [ $# -gt 0 ]; do
  [ $# -ge 2 ] && [ -n "$2" ] || usage
  case "$1" in
    --signer) signer="$2" ;;
    --issuer) issuer="$2" ;;
    --product-name) product_name="$2" ;;
    --product-version) product_version="$2" ;;
    *) usage ;;
  esac
  shift 2
done
[ -f "$file" ] || usage
powershell="$(command -v powershell || command -v pwsh || true)"
[ -n "$powershell" ] || { echo "neither powershell nor pwsh is on PATH: the signature of $file cannot be checked" >&2; exit 1; }
path="$file"
if command -v cygpath >/dev/null; then path="$(cygpath -w "$file")"; fi

# One value to a line: a file's version resource is its maker's text, and must not be able to write a line of its own.
read -r -d '' script <<'POWERSHELL' || true
$s = Get-AuthenticodeSignature -LiteralPath $env:INSTALLER;
$v = (Get-Item -LiteralPath $env:INSTALLER).VersionInfo;
'status=' + $s.Status;
'timestamp=' + [bool]$s.TimeStamperCertificate;
'product-name=' + ($v.ProductName -replace '[\r\n]+', ' ');
'product-version=' + ($v.ProductVersion -replace '[\r\n]+', ' ');
'--subject';
if ($s.SignerCertificate) { $s.SignerCertificate.SubjectName.Format($true) };
'--issuer';
if ($s.SignerCertificate) { $s.SignerCertificate.IssuerName.Format($true) }
POWERSHELL
answer="$(INSTALLER="$path" "$powershell" -NoProfile -NonInteractive -Command "$script" | tr -d '\r')"

field() { printf '%s\n' "$answer" | sed -n "s/^$1=//p" | sed -n 1p; }
subject="$(printf '%s\n' "$answer" | sed -n '/^--subject$/,/^--issuer$/{/^--/!p;}' | sed '/^$/d')"
issuers="$(printf '%s\n' "$answer" | sed -n '/^--issuer$/,${/^--/!p;}' | sed '/^$/d')"

status="$(field status)"
[ "$status" = Valid ] || { echo "$file does not carry a valid signature (Get-AuthenticodeSignature says '${status:-nothing}')" >&2; exit 1; }
[ "$(field timestamp)" = True ] || { echo "$file is signed without a timestamp: the signature would stop being valid when the certificate expires" >&2; exit 1; }
if [ -n "$signer$issuer" ]; then
  # Each check below reads its text from a here-string, which is whole before grep starts, so the answer is grep's alone, whatever
  # order the processes run in.
  if grep -vqE '^[A-Za-z0-9.]+=[^"\\]*$' <<<"$subject"$'\n'"$issuers"; then
    echo "$file: the name of the certificate has a line that is not a plain attribute (a quote, a backslash or a line break in a value): not accepted as '$signer$issuer'" >&2
    exit 1
  fi
fi
if [ -n "$signer" ]; then
  grep -Fxq -- "O=$signer" <<<"$subject" || { echo "$file is signed, but not by $signer (the certificate's subject is '$(printf '%s' "$subject" | tr '\n' ',')')" >&2; exit 1; }
fi
if [ -n "$issuer" ]; then
  grep -Fxq -- "O=$issuer" <<<"$issuers" || { echo "$file is signed by a certificate that $issuer did not issue (the issuer is '$(printf '%s' "$issuers" | tr '\n' ',')')" >&2; exit 1; }
fi
if [ -n "$product_name" ] && [ "$(field product-name)" != "$product_name" ]; then
  echo "$file is named '$(field product-name)' in its version resource, not '$product_name'" >&2
  exit 1
fi
if [ -n "$product_version" ] && [ "$(field product-version)" != "$product_version" ]; then
  echo "$file has the version '$(field product-version)' in its version resource, not '$product_version'" >&2
  exit 1
fi
echo "$file is signed${signer:+ by $signer}${issuer:+, issued by $issuer}"
