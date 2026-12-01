#!/bin/bash
# Fails unless the file carries a valid Authenticode signature (Windows PowerShell's Get-AuthenticodeSignature), and, with
# --signer, unless the certificate that signed it names that organization (its O= attribute: a certificate whose name only
# holds the words does not pass). It runs after the signing step, so that a signing request that came back unsigned, or
# signed by someone else, does not go on to the smoke test as a release. It never skips: no PowerShell, or an answer that
# is not a signature, fails.
#
#   desktop/release/windows/verify-signature.sh <installer.exe> [--signer <organization>]
set -euo pipefail

usage() { echo "usage: $0 <installer.exe> [--signer <organization>]" >&2; exit 2; }
[ $# -eq 1 ] || { [ $# -eq 3 ] && [ "$2" = --signer ] && [ -n "$3" ]; } || usage
[ -f "$1" ] || usage
file="$1" signer="${3:-}"
powershell="$(command -v powershell || command -v pwsh || true)"
[ -n "$powershell" ] || { echo "neither powershell nor pwsh is on PATH: the signature of $file cannot be checked" >&2; exit 1; }
path="$file"
if command -v cygpath >/dev/null; then path="$(cygpath -w "$file")"; fi

# shellcheck disable=SC2016  # the text of the PowerShell command
answer="$(INSTALLER="$path" "$powershell" -NoProfile -NonInteractive -Command '$s = Get-AuthenticodeSignature -LiteralPath $env:INSTALLER; $s.Status; $s.SignerCertificate.Subject' | tr -d '\r')"
status="$(printf '%s\n' "$answer" | sed -n 1p)"
subject="$(printf '%s\n' "$answer" | sed -n 2p)"
[ "$status" = Valid ] || { echo "$file does not carry a valid signature (Get-AuthenticodeSignature says '${status:-nothing}')" >&2; exit 1; }
if [ -n "$signer" ]; then
  printf '%s\n' "$subject" | sed 's/, /\n/g' | grep -Fxq -- "O=$signer" || { echo "$file is signed, but not by $signer (the certificate's subject is '$subject')" >&2; exit 1; }
fi
echo "$file is signed${signer:+ by $signer}"
