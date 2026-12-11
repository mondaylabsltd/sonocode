#!/bin/sh
# Build, install and launch on the booted simulator; optional SONO_SCRIPT in $1 (debug builds).
#   scripts/sim.sh "nav:send;tab:text;text:hello;sendtext"
# The simulator plays through the Mac's speakers and listens with its microphone, so by default
# the app is muted (SONO_MUTE=1: the core still runs, the output is silence) and the microphone
# is simulated (SONO_FAKE_MIC=1: never opened; `loop:<text>` feeds it a second core's sound).
# SONO_MUTE=0 / SONO_FAKE_MIC=0 use the real speaker and microphone.
set -eu
cd "$(dirname "$0")/.."
SIM="${SONO_SIM:-$(xcrun simctl list devices booted | grep -Eo '[0-9A-F-]{36}' | head -1)}"
[ -n "$SIM" ] || { echo "boot a simulator first"; exit 1; }
[ "${SONO_SKIP_CORE:-0}" = 1 ] || [ -d SonoCoreKit/Artifacts/SonoFFI.xcframework ] || SONO_IOS_SIM_ONLY=1 ./scripts/build-core.sh
xcodegen generate -q
xcodebuild -project Sono.xcodeproj -scheme Sono -configuration Debug -destination "id=$SIM" -derivedDataPath build build -quiet
xcrun simctl install "$SIM" build/Build/Products/Debug-iphonesimulator/Sono.app
SIMCTL_CHILD_SONO_MUTE="${SONO_MUTE:-1}" SIMCTL_CHILD_SONO_FAKE_MIC="${SONO_FAKE_MIC:-1}" SIMCTL_CHILD_SONO_SCRIPT="${1:-}" \
  xcrun simctl launch --terminate-running-process "$SIM" ltd.mondaylabs.sonocode
