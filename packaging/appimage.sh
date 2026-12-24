#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tools="$PWD/.anvix/tools"
mkdir -p "$tools"
fetch() {
  local path="$tools/$2"
  if ! echo "$3  $path" | sha256sum --check --status 2>/dev/null; then
    curl -fsSL --retry 3 "https://github.com/$1/$2" -o "$work/$2"
    echo "$3  $work/$2" | sha256sum --check --status
    mv "$work/$2" "$path"
  fi
  chmod 755 "$path"
}
fetch linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1 linuxdeploy-x86_64.AppImage \
  c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
fetch linuxdeploy/linuxdeploy-plugin-appimage/releases/download/1-alpha-20250213-1 linuxdeploy-plugin-appimage-x86_64.AppImage \
  992d502a248e14ab185448ddf6f6e7d25558cb84d4623c354c3af350c25fccb3
fetch AppImage/type2-runtime/releases/download/20251108 runtime-x86_64 \
  2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

dpkg-deb -x "$1" "$work/AppDir"
(
  cd "$work"
  export APPIMAGE_EXTRACT_AND_RUN=1 LDAI_RUNTIME_FILE="$tools/runtime-x86_64" OUTPUT="$work/Plicowarden.AppImage"
  "$tools/linuxdeploy-x86_64.AppImage" --appdir AppDir --output appimage
)
mv "$work/Plicowarden.AppImage" "$2"
