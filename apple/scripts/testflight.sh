#!/usr/bin/env bash
# Archives the app and sends it to App Store Connect, where it becomes a TestFlight build.
#
#   ASC_KEY_PATH=...  ASC_KEY_ID=...  ASC_ISSUER_ID=...  apple/scripts/testflight.sh [--platform ios|macos]
#
# The platform is ios unless it says macos, which builds the Mac app (the AgencyMac scheme) for TestFlight
# for Mac. Both go to the same app record, because the Mac app has the iPhone app's bundle ID.
#
# Needs apple/Local.xcconfig (team and bundle ID) and an app record for that bundle ID. The key
# settings come from the environment only (see docs/apple.md). Nothing secret is printed. The build
# number is the current UTC time, so every run is higher than the one before; BUILD_NUMBER overrides it.
# The build says which source it was made from (the commit, and `git describe` against the apple-v tags,
# in its Info.plist), and each upload is recorded in apple/uploads.log: time, build number, platform, version,
# commit, and describe. A tree with uncommitted changes is built, and recorded as -dirty.
# The packages are the versions of apple/AgencyKit/Package.resolved, and no others.
# The archive and this project's DerivedData are deleted at the end, also after a failure. AGENCY_SYMBOLS_DIR (an absolute path) keeps the debug symbols of an uploaded
# build first, in a folder named by its build number.
# The output of xcodebuild goes through hide_signing_identity, because the log of a run is public and a signing identity names the certificate's holder.
set -euo pipefail

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
APPLE_DIR=$(cd "$SCRIPT_DIR/.." && pwd)
REPOSITORY_ROOT=$(cd "$APPLE_DIR/.." && pwd)
BUILD_DIR="$APPLE_DIR/build"
DERIVED_DATA_ROOT="${DERIVED_DATA_ROOT:-$HOME/Library/Developer/Xcode/DerivedData}"

# shellcheck source=lib/common.sh
. "$SCRIPT_DIR/lib/common.sh"

PLATFORM="ios"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --platform)
      [ "$#" -ge 2 ] || die "--platform needs ios or macos"
      PLATFORM="$2"
      shift 2
      ;;
    *) die "unknown argument: $1 (the only option is --platform ios|macos)" ;;
  esac
done
case "$PLATFORM" in
  ios)
    SCHEME="Agency"
    DESTINATION="generic/platform=iOS"
    ARCHIVE_SIGNING=()
    ARCHIVE_USES_KEY=yes
    ENTITLEMENTS="App/Agency.entitlements"
    # A development profile adds get-task-allow to the archive, and the export for the App Store takes it out again.
    ENTITLEMENTS_ALSO='["get-task-allow"]'
    ;;
  macos)
    SCHEME="AgencyMac"
    DESTINATION="generic/platform=macOS"
    # The Mac archive is not signed for development: that needs a Mac registered in the team, which the hosted runner's team does not have. It is signed ad hoc, which keeps the entitlements
    # in the archive, and the export below signs it for the App Store with the API key.
    ARCHIVE_SIGNING=(CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY=-)
    # The archive is told no key and no permission to update profiles: with them Xcode takes the target as automatically signed whatever the signing style says, and asks Apple for a
    # Mac development profile, which the team cannot have without a registered Mac. The export below has the key, and makes the distribution profile and certificate that it needs.
    ARCHIVE_USES_KEY=no
    ENTITLEMENTS="Mac/Agency.entitlements"
    ENTITLEMENTS_ALSO='[]'
    ;;
  *) die "--platform must be ios or macos, not '$PLATFORM'" ;;
esac

load_local_config "$APPLE_DIR"
load_asc_credentials "$REPOSITORY_ROOT"
for tool in xcodegen xcodebuild jq codesign plutil; do require_command "$tool"; done
BUILD_NUMBER="${BUILD_NUMBER:-$(date -u +%Y%m%d%H%M)}"
if ! grep -Eq '^[0-9]+(\.[0-9]+){0,2}$' <<<"$BUILD_NUMBER"; then
  problem "BUILD_NUMBER must be numbers separated by dots, for example 202611251830"
fi
exit_if_problems

# Where the build comes from. Outside a git checkout, or without a tag, these say so.
BUILD_COMMIT=$(git -C "$REPOSITORY_ROOT" rev-parse --short=12 HEAD 2> /dev/null || echo unknown)
BUILD_DESCRIBE=$(git -C "$REPOSITORY_ROOT" describe --tags --match 'apple-v*' --long --dirty --always --abbrev=12 2> /dev/null || echo unknown)
MARKETING_VERSION=$(read_marketing_version "$APPLE_DIR/project.yml")
case "$BUILD_DESCRIBE" in
  *-dirty) printf 'Warning: the working tree has uncommitted changes; this build is recorded as %s.\n' "$BUILD_DESCRIBE" ;;
esac

# Xcode keeps one folder per project, named after it with 28 letters of hash.
remove_derived_data() {
  local folder
  for folder in "$DERIVED_DATA_ROOT"/Agency-????????????????????????????; do
    if [ -d "$folder" ]; then
      rm -rf "$folder"
    fi
  done
}

# keep_symbols ARCHIVE FOLDER: the DWARF file of each binary of the archive, by the binary's name. The bundles' Info.plist stays behind: it names the bundle ID.
keep_symbols() {
  local file kept=no
  mkdir -p "$2" || return 1
  for file in "$1"/dSYMs/*.dSYM/Contents/Resources/DWARF/*; do
    [ -f "$file" ] || continue
    cp "$file" "$2/" || return 1
    kept=yes
  done
  [ "$kept" = yes ]
}

cleanup() {
  rm -rf "$BUILD_DIR"
  remove_derived_data
}
trap cleanup EXIT

cd "$APPLE_DIR"
rm -rf "$BUILD_DIR"

AUTHENTICATION=(
  -allowProvisioningUpdates
  -authenticationKeyPath "$ASC_KEY_PATH"
  -authenticationKeyID "$ASC_KEY_ID"
  -authenticationKeyIssuerID "$ASC_ISSUER_ID"
)

# Kept symbols can be downloaded: the paths that the build writes into them do not name the home folder of the machine that built it.
PATH_MAP=()
if [ -n "${AGENCY_SYMBOLS_DIR:-}" ]; then
  PATH_MAP=("OTHER_SWIFT_FLAGS=\$(inherited) -file-prefix-map $HOME=/build" "OTHER_CFLAGS=\$(inherited) -ffile-prefix-map=$HOME=/build")
fi

ARCHIVE_AUTHENTICATION=()
if [ "$ARCHIVE_USES_KEY" = yes ]; then
  ARCHIVE_AUTHENTICATION=("${AUTHENTICATION[@]}")
fi

printf 'Generating the Xcode project.\n'
xcodegen generate --quiet || die "xcodegen failed"

# The generated project has no Package.resolved of its own (*.xcodeproj is ignored), and Xcode does not read the one of AgencyKit when AgencyKit is a dependency, so the archive
# would take the newest version of each package that AgencyKit allows on the day. The committed file is put where Xcode reads the project's pins, and the archive is told to use only
# those versions: a package that the file does not pin, or a version the file does not allow, fails the archive instead of being fetched.
PINS_SOURCE="$APPLE_DIR/AgencyKit/Package.resolved"
PINS_DIRECTORY="$APPLE_DIR/Agency.xcodeproj/project.xcworkspace/xcshareddata/swiftpm"
[ -f "$PINS_SOURCE" ] || die "apple/AgencyKit/Package.resolved is missing: the archive needs the pinned versions of the packages"
mkdir -p "$PINS_DIRECTORY"
cp "$PINS_SOURCE" "$PINS_DIRECTORY/Package.resolved" || die "the pinned versions could not be put into the project"

printf 'Archiving build %s for %s.\n' "$BUILD_NUMBER" "$PLATFORM"
xcodebuild archive -quiet \
  -project Agency.xcodeproj -scheme "$SCHEME" -configuration Release \
  -destination "$DESTINATION" \
  -archivePath "$BUILD_DIR/Agency.xcarchive" \
  -derivedDataPath "$BUILD_DIR/DerivedData" \
  -onlyUsePackageVersionsFromResolvedFile \
  CURRENT_PROJECT_VERSION="$BUILD_NUMBER" \
  AGENCY_BUILD_COMMIT="$BUILD_COMMIT" \
  AGENCY_BUILD_DESCRIBE="$BUILD_DESCRIBE" \
  ${PATH_MAP[@]+"${PATH_MAP[@]}"} \
  ${ARCHIVE_SIGNING[@]+"${ARCHIVE_SIGNING[@]}"} \
  ${ARCHIVE_AUTHENTICATION[@]+"${ARCHIVE_AUTHENTICATION[@]}"} 2>&1 | hide_signing_identity || die "the archive failed"

# A re-resolution during the archive would leave other code in the signed build than the committed pins name. The pins that the archive left in the project (the packages, their versions and
# their revisions; how Xcode writes the file around them does not matter) must be those of the committed file, or nothing is sent.
if [ "$(jq -S .pins "$PINS_SOURCE")" != "$(jq -S .pins "$PINS_DIRECTORY/Package.resolved")" ]; then
  die "the archive changed the pinned versions of the packages (apple/AgencyKit/Package.resolved): nothing is sent"
fi

# The export signs for the App Store and sends the build in one step, and leaves no app on disk, so the entitlements are read here, from the archive that it signs, before anything is sent: one that
# the archive lost or changed (an ad hoc signature that left it out) or one that it added is found. This covers the archive, not the uploaded build. Only names are said.
# The archive holds one app: none, or more than one, is refused, since it is not known which one the export signs.
ARCHIVED_APPS=$(find "$BUILD_DIR/Agency.xcarchive/Products/Applications" -maxdepth 1 -name '*.app' 2> /dev/null || true)
[ -n "$ARCHIVED_APPS" ] || die "the archive holds no app: nothing is sent"
[ "$(wc -l <<< "$ARCHIVED_APPS")" -eq 1 ] || die "the archive holds more than one app: nothing is sent"
ARCHIVED_APP="$ARCHIVED_APPS"
check_entitlements "$ARCHIVED_APP" "$ENTITLEMENTS" "archived app" "$ENTITLEMENTS_ALSO" || die "the archive does not hold the entitlements of the project: nothing is sent"

# An ad hoc signature names no team, so the export of the Mac archive is told which team signs for the App Store. The team is a value of Local.xcconfig and not of the repository, so the options
# are the committed ones with the team added, written into the build folder, which is deleted at the end.
EXPORT_OPTIONS="ExportOptions.plist"
if [ "$PLATFORM" = macos ]; then
  mkdir -p "$BUILD_DIR"
  EXPORT_OPTIONS="$BUILD_DIR/ExportOptions.mac.plist"
  awk -v team="$DEVELOPMENT_TEAM" '/<\/dict>/ { print "    <key>teamID</key>"; print "    <string>" team "</string>" } { print }' ExportOptions.plist > "$EXPORT_OPTIONS" || die "the options of the export could not be written"
fi

printf 'Sending build %s to App Store Connect.\n' "$BUILD_NUMBER"
xcodebuild -exportArchive -quiet \
  -archivePath "$BUILD_DIR/Agency.xcarchive" \
  -exportOptionsPlist "$EXPORT_OPTIONS" \
  -exportPath "$BUILD_DIR/export" \
  "${AUTHENTICATION[@]}" 2>&1 | hide_signing_identity || die "the export or the upload failed"

printf '%s\tbuild %s\tplatform %s\tversion %s\tcommit %s\t%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$BUILD_NUMBER" "$PLATFORM" \
  "${MARKETING_VERSION:-unknown}" "$BUILD_COMMIT" "$BUILD_DESCRIBE" >> "$APPLE_DIR/uploads.log"
if [ -n "${AGENCY_SYMBOLS_DIR:-}" ]; then
  keep_symbols "$BUILD_DIR/Agency.xcarchive" "$AGENCY_SYMBOLS_DIR/$BUILD_NUMBER" || die "build $BUILD_NUMBER is uploaded, but its debug symbols could not be kept"
fi
printf 'Done: build %s (%s) is uploaded. It shows up in TestFlight after App Store Connect has processed it.\n' "$BUILD_NUMBER" "$PLATFORM"
