#!/usr/bin/env bash
# Installs the Playwright browsers and the system packages they need (`playwright install --with-deps`), and tries again when that fails.
#
#   scripts/ci/install-playwright.sh BROWSER...        (from web/, where Playwright is installed)
#
# The install runs `apt-get update` and then `apt-get install`. When the update fetches only the Microsoft lists and none of the Ubuntu archive's (seen
# once, on a runner of the same image as the ones that passed), the install stops on packages that are in the archive ("Unable to locate package
# fonts-unifont"). A try that failed starts the whole install again, and shows what the package index looked like, so that a failure that stays
# says why. PLAYWRIGHT_INSTALL_ATTEMPTS and PLAYWRIGHT_INSTALL_PAUSE (seconds) set the tries and the wait between them.
set -euo pipefail

attempts="${PLAYWRIGHT_INSTALL_ATTEMPTS:-3}"
pause="${PLAYWRIGHT_INSTALL_PAUSE:-20}"

show_package_index() {
  echo "The package index after the failed try:"
  grep -h -E '^(URIs|Suites|Components):' /etc/apt/sources.list.d/*.sources 2>&1 | sort | uniq -c || true
  echo "lists fetched: $(find /var/lib/apt/lists -maxdepth 1 -type f 2>/dev/null | wc -l)"
  apt-cache policy fonts-liberation 2>&1 | sed -n 1,3p || true
}

for attempt in $(seq 1 "$attempts"); do
  if npx playwright install --with-deps "$@"; then
    exit 0
  fi
  echo "::warning::Installing the Playwright browsers failed (try $attempt of $attempts)."
  show_package_index
  if [ "$attempt" -lt "$attempts" ]; then
    sleep "$pause"
  fi
done
echo "::error::The Playwright browsers could not be installed in $attempts tries."
exit 1
