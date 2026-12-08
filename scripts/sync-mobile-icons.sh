#!/bin/sh
# src-tauri/icons 의 모바일 아이콘을 Xcode/Gradle 이 읽는 gen 경로에 다시 넣는다.
set -eu
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
ios_src="$root/src-tauri/icons/ios"
ios_dst="$root/src-tauri/gen/apple/Assets.xcassets/AppIcon.appiconset"
and_src="$root/src-tauri/icons/android"
and_dst="$root/src-tauri/gen/android/app/src/main/res"

mkdir -p "$ios_dst"
cp -f "$ios_src"/*.png "$ios_dst/"

for dir in "$and_src"/*; do
  [ -d "$dir" ] || continue
  name=$(basename "$dir")
  mkdir -p "$and_dst/$name"
  cp -f "$dir"/* "$and_dst/$name/"
done
