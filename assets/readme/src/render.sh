#!/bin/sh
# Renders the README pictures in ../ from the pages here and the real apps. Needs macOS (unlocked, to capture
# windows), Xcode and XcodeGen, Google Chrome, JDK 17, the Android SDK (ANDROID_HOME) and Python with Pillow.
# SEAM_APP=<path to a Seam Debug .app> skips building the Mac app.
set -e
cd "$(dirname "$0")"
src=$PWD
root=$(cd ../../.. && pwd)
work=$(cd "$(mktemp -d)" && pwd -P)
cp ./*.html ./*.png sym.js "$work/"
cp "$root/apps/mac/Seam/Assets.xcassets/AppIcon.appiconset/icon_128x128.png" "$work/AppIcon.png"
cp "$root/apps/mac/Seam/Assets.xcassets/AppIcon.appiconset/icon_128x128@2x.png" "$work/icon.png"
mkdir "$work/sym"
(cd "$work" && swift "$src/assets.swift")

# The phone in the hero and the banner is the app itself, rendered by ScreensTest (home-wifi and home-clip only)
(cd "$root/apps/android" && ./gradlew -q :app:testFullDebugUnitTest --tests '*ScreensTest.homeWifi*' --tests '*ScreensTest.homeClip*' -Pscreens)
cp "$root/apps/android/app/build/screens/home-wifi.png" "$root/apps/android/app/build/screens/home-clip.png" "$work/"

# The Mac pictures are the debug build in demo mode: made-up state, nothing started, saved or sent
app=${SEAM_APP:+$(cd "$SEAM_APP" && pwd -P)}
if [ -z "$app" ]; then
  "$root/scripts/build-mac-core.sh"
  (cd "$root/apps/mac" && xcodegen generate -q)
  xcodebuild -quiet -project "$root/apps/mac/Seam.xcodeproj" -scheme Seam -configuration Debug -derivedDataPath "$work/dd" CODE_SIGN_IDENTITY=- build
  app="$work/dd/Build/Products/Debug/Seam.app"
fi
# The demo's times count back from now: in a time zone where it's just after 2 pm, they're never the middle of the night
tz=Etc/GMT$(printf %+d $(($(date -u +%-H) - 14)))
capture() { # out, window title, screencapture flags, then SEAM_ variables
  out=$1 title=$2 flags=$3; shift 3
  envs=""; for e in "$@"; do envs="$envs --env $e"; done
  rm -f "$work/log"
  # Through LaunchServices so the window is active, as people see it; only Seam's own window is captured
  open -n -W -a "$app" --env TZ="$tz" --env SEAM_DEMO_LOOK=light $envs --stdout "$work/log" &
  i=0; until grep -q "SEAM_DEMO_WINDOW .* $title" "$work/log" 2>/dev/null; do i=$((i + 1)); [ $i -lt 60 ] || exit 1; sleep 0.5; done
  sleep 5
  screencapture -x $flags -l "$(grep -m1 "SEAM_DEMO_WINDOW .* $title" "$work/log" | cut -d' ' -f2)" "$out"
  pkill -f "$app/Contents/MacOS/Seam" || true
  wait
}
capture "$work/popover.png" popover -o SEAM_DEMO=online SEAM_DEMO_POPOVER=items SEAM_DEMO_QUIET=1
capture "$work/messages.png" Messages "" SEAM_DEMO=online SEAM_DEMO_MESSAGES=normal
capture "$work/files-mac.png" Files "" SEAM_DEMO=online SEAM_DEMO_FILES=browse

shot() { # page, frame, width, height
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --disable-gpu --hide-scrollbars \
    --allow-file-access-from-files --force-device-scale-factor=2 --window-size="$3,$4" --default-background-color=00000000 \
    --virtual-time-budget=2000 --screenshot="$work/$1-$2.png" "file://$work/$1.html#$2" 2>/dev/null
}
for f in $(seq 1 19); do shot hero "$f" 1000 920; done
shot pairing 1 1112 752
shot banner 1 1280 640
shot files 1 1040 680

python3 - "$work" <<'PY'
import sys
from PIL import Image
work = sys.argv[1]
durs = [600,100,100,100,300,150,150,150,150,150,150,100,100,100,100,100,300,600,2500]
# The hero shows at 560 wide, so 1x frames keep it small; the stills stay 2x for sharp text
fr = [Image.open(f"{work}/hero-{i}.png").convert("RGBA").resize((1000, 920), Image.LANCZOS) for i in range(1, 20)]
fr[0].save("../hero-animated.png", save_all=True, append_images=fr[1:], duration=durs, loop=0, optimize=True)
for name in ("pairing", "banner", "files"):
    Image.open(f"{work}/{name}-1.png").save(f"../{name}.png", optimize=True)
for name in ("messages", "files-mac"):
    im = Image.open(f"{work}/{name}.png")
    # An inactive window has grey lights and a smaller shadow
    assert im.size == (2224, 1504), f"{name}: Seam wasn't in front when it was captured. Run again without touching the Mac"
    im.save(f"../{name}.png", optimize=True)
PY
rm -rf "$work"
