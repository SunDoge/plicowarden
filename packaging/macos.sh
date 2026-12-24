#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case "$1" in
  bundle)
    app="$work/Plicowarden.app"
    contents="$app/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    install -m 755 "$3" "$contents/MacOS/plicowarden"
    install -m 644 "$4" "$contents/Resources/plicowarden.icns"
    [[ $5 =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Invalid bundle version" >&2; exit 1; }
    cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>io.github.sundoge.plicowarden</string>
    <key>CFBundleName</key><string>Plicowarden</string>
    <key>CFBundleExecutable</key><string>plicowarden</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleVersion</key><string>$5</string>
    <key>CFBundleShortVersionString</key><string>$5</string>
    <key>CFBundleIconFile</key><string>plicowarden.icns</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
    if [[ $OSTYPE == linux* ]]; then
      rcodesign sign "$app"
      (cd "$work" && zip -q -r - Plicowarden.app) > "$2"
    else
      codesign --force --sign - "$app"
      codesign --verify --strict "$app"
      ditto -c -k --keepParent "$app" "$2"
    fi
    ;;
  image)
    ditto -x -k "$3" "$work"
    codesign --verify --strict "$work/Plicowarden.app"
    ln -s /Applications "$work/Applications"
    hdiutil create -ov -format UDZO -volname Plicowarden -srcfolder "$work" "$2"
    ;;
  *) exit 2 ;;
esac
