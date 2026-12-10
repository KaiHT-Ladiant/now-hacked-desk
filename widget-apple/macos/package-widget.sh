#!/bin/bash
# Tauri 가 만든 .app 에 macOS 위젯 확장을 넣고 애드혹 서명한 뒤 DMG 를 만든다.
# 사용: package-widget.sh <앱 경로> <출력 dmg>
set -euo pipefail
app="$1"
dmg="$2"
here="$(cd "$(dirname "$0")" && pwd)"
build="$here/build"
rm -rf "$build"
(cd "$here" && xcodegen generate)
xcodebuild -project "$here/NowHackedWidgetMac.xcodeproj" -target NowHackedWidget -configuration Release \
  SYMROOT="$build" CODE_SIGNING_ALLOWED=NO ARCHS="arm64 x86_64" ONLY_ACTIVE_ARCH=NO build
appex="$build/Release/NowHackedWidget.appex"
test -d "$appex"
lipo -info "$appex/Contents/MacOS/NowHackedWidget"
mkdir -p "$app/Contents/PlugIns"
rm -rf "$app/Contents/PlugIns/NowHackedWidget.appex"
ditto "$appex" "$app/Contents/PlugIns/NowHackedWidget.appex"
# 확장은 샌드박스 + network.client 만. 앱 본체는 기존처럼 권한 없이 애드혹 서명한다.
codesign --force --sign - --entitlements "$here/NowHackedWidget.entitlements" "$app/Contents/PlugIns/NowHackedWidget.appex"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
codesign -d --entitlements - "$app/Contents/PlugIns/NowHackedWidget.appex"
plutil -extract NSExtension.NSExtensionPointIdentifier raw "$app/Contents/PlugIns/NowHackedWidget.appex/Contents/Info.plist"
stage="$(mktemp -d)"
ditto "$app" "$stage/$(basename "$app")"
ln -s /Applications "$stage/Applications"
rm -f "$dmg"
hdiutil create -volname "지금 털린 곳" -srcfolder "$stage" -ov -format UDZO "$dmg"
rm -rf "$stage"
