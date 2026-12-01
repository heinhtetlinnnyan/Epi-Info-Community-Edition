#!/bin/sh
# Wrap each program in a macOS .app bundle: make-apps.sh <bin-dir> <out-dir> <version>
set -e
bin=$1; out=$2; version=$3
mkdir -p "$out"
for spec in "epi-info:Epi Info Sieben" "epi-enter:Epi Info Enter" "epi-analysis:Epi Info Analysis" "epi-dashboard:Epi Info Dashboard" "epi-statcalc:Epi Info StatCalc"; do
  exe=${spec%%:*}; name=${spec#*:}
  app="$out/$name.app"
  mkdir -p "$app/Contents/MacOS"
  cp "$bin/$exe" "$app/Contents/MacOS/$exe"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>org.epiinfo-rust.$exe</string>
  <key>CFBundleExecutable</key><string>$exe</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
done
cp "$bin/epi" "$out/epi"
