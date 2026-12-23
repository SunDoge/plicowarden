#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case "$1" in
  bundle)
    if [[ $6 == universal ]]; then
      lipo "$3" -verify_arch arm64 x86_64
    fi
    app="$work/Plicowarden.app"
    contents="$app/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    install -m 755 "$3" "$contents/MacOS/plicowarden"
    install -m 644 "$4" "$contents/Resources/plicowarden.icns"
    plist="$contents/Info.plist"
    plutil -create xml1 "$plist"
    plutil -insert CFBundleIdentifier -string io.github.sundoge.plicowarden "$plist"
    plutil -insert CFBundleName -string Plicowarden "$plist"
    plutil -insert CFBundleExecutable -string plicowarden "$plist"
    plutil -insert CFBundlePackageType -string APPL "$plist"
    plutil -insert CFBundleVersion -string "$5" "$plist"
    plutil -insert CFBundleShortVersionString -string "$5" "$plist"
    plutil -insert CFBundleIconFile -string plicowarden.icns "$plist"
    plutil -insert LSMinimumSystemVersion -string 13.0 "$plist"
    plutil -insert NSHighResolutionCapable -bool YES "$plist"
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    ditto -c -k --keepParent "$app" "$2"
    ;;
  image)
    ditto -x -k "$3" "$work"
    codesign --verify --strict "$work/Plicowarden.app"
    ln -s /Applications "$work/Applications"
    hdiutil create -ov -format UDZO -volname Plicowarden -srcfolder "$work" "$2"
    ;;
  *) exit 2 ;;
esac
