#!/bin/zsh
# SPDX-License-Identifier: AGPL-3.0-only
# The Mac's real-input tests (apps/mac/SeamUITests). The popover: open → type → Return; ↓ ↓ Tab →
# type → Return; right-click → Clear → ⌘Z; Escape; a banner click. The main window: ⌘1–⌘3, Settings
# and back, refusing the pairing code check, ⌘F then Escape, ↑ ↓ through the conversations, typing a
# reply from the list, ⌘N, Delete on a notification and ⌘C on a copy. They drive the real keyboard and mouse
# for about a minute, so run them only when nobody is using this Mac. They use the debug build
# ("Seam Debug", its own identity) in demo mode: the installed Seam and its pairing are untouched.
# First run: allow the test runner in System Settings → Privacy & Security → Accessibility, and
# notifications for Seam Debug (the banner test). Arguments replace the default
# -only-testing:SeamUITests and go to xcodebuild, e.g. one test:
#   scripts/mac-ui-test.sh -only-testing:SeamUITests/PopoverUITests/testEscapeStepsBackThenCloses
set -euo pipefail
# The clipboard test is skipped while Seam (not Seam Debug) runs: it would send the test's copy to the phone
if [ "$(osascript -e 'application id "com.avetero.seam" is running' 2>/dev/null)" = true ]; then
  echo "Seam is running: the window's clipboard test will be skipped. Quit Seam to run it." >&2
fi
cd "$(dirname "$0")/.."
[ -d apps/mac/Packages/SeamCore/SeamCoreFFI.xcframework ] || PROFILE=debug scripts/build-mac-core.sh
cd apps/mac
xcodegen generate --quiet
mkdir -p Seam.xcodeproj/project.xcworkspace/xcshareddata/swiftpm
cp Package.resolved Seam.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved
xcodebuild test -project Seam.xcodeproj -scheme Seam -configuration Debug \
  -onlyUsePackageVersionsFromResolvedFile -disableAutomaticPackageResolution \
  -destination "platform=macOS,arch=$(uname -m)" \
  CODE_SIGN_IDENTITY=- CODE_SIGN_STYLE=Manual DEVELOPMENT_TEAM= \
  "${@:--only-testing:SeamUITests}"
