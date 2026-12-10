#!/usr/bin/env bash
# 두 변형(legacy: GNOME 42-44, esm: GNOME 45-48)을 조립해서 release/ 에 zip 으로 만든다.
set -euo pipefail
cd "$(dirname "$0")"
UUID="now-hacked@kaiht.kr"
SCHEMA=org.gnome.shell.extensions.now-hacked.gschema.xml
rm -rf build release
mkdir -p build release

assemble() {  # $1=legacy|esm  $2=shell-version JSON
  local v="$1" dir="build/$1"
  mkdir -p "$dir/schemas" "$dir/icons"
  cp "src-$v/extension.js" "src-$v/prefs.js" "$dir/"
  cp shared/stylesheet.css "$dir/"
  cp shared/icons/now-hacked-symbolic.svg "$dir/icons/"
  cp shared/schemas/$SCHEMA "$dir/schemas/"
  glib-compile-schemas "$dir/schemas"
  sed "s/__SHELL_VERSIONS__/$2/" shared/metadata.template.json > "$dir/metadata.json"
  if [ "$v" = legacy ]; then
    cp shared/rssCore.js "$dir/rssCore.js"
  else
    # ESM 은 var/function 선언을 그대로 export 한다.
    { cat shared/rssCore.js; echo; echo -n "export {"; grep -oE '^(var|function) [A-Za-z0-9_]+' shared/rssCore.js | awk '{print $2}' | paste -sd, | sed 's/,/, /g' | tr -d '\n'; echo "};"; } > "$dir/rssCore.js"
  fi
}

assemble legacy '["42", "43", "44"]'
assemble esm '["45", "46", "47", "48"]'

pack() {  # $1=variant dir  $2=zip name
  # gnome-extensions pack 이 있으면 쓰고, 없으면 같은 구성으로 zip 을 직접 만든다.
  local out="$PWD/release/$2"
  if command -v gnome-extensions >/dev/null 2>&1; then
    local tmp; tmp="$(mktemp -d)"
    gnome-extensions pack --force --out-dir="$tmp" --extra-source=rssCore.js --extra-source=icons "build/$1" >/dev/null
    mv "$tmp/$UUID.shell-extension.zip" "$out"
    rm -rf "$tmp"
    # 42/43 은 컴파일된 스키마가 있어야 설정을 읽는다. pack 결과에 같이 넣어 둔다.
    ( cd "build/$1" && zip -q -X "$out" schemas/gschemas.compiled )
  else
    ( cd "build/$1" && zip -q -r -X "$out" metadata.json extension.js prefs.js rssCore.js stylesheet.css icons schemas/$SCHEMA schemas/gschemas.compiled )
  fi
}
pack legacy now-hacked-gnome42-44.zip
pack esm now-hacked-gnome45-48.zip
( cd release && sha256sum *.zip > SHA256SUMS.txt && cat SHA256SUMS.txt )
