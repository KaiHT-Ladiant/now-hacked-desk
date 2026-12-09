#!/bin/sh
# 유니버설 APK를 zipalign 한 뒤 v1+v2+v3로 서명하고, 검증에 실패하면 중단한다.
set -eu

unsigned=${1:?unsigned apk}
out=${2:?signed apk}
ks=${KEYSTORE_FILE:?}
alias=${KEY_ALIAS:?}
pass=${KEY_PASSWORD:?}

bt="${ANDROID_HOME:?}/build-tools/36.0.0"
aligned=$(mktemp)
trap 'rm -f "$aligned"' EXIT

echo "keystore source: ${KEYSTORE_SOURCE:-unknown}"
"$bt/zipalign" -f -p 4 "$unsigned" "$aligned"
# minSdk 24 이상이면 apksigner가 v1을 빼므로, 서명 범위만 23으로 내려 v1+v2+v3를 같이 만든다.
# 매니페스트의 minSdk는 그대로다.
"$bt/apksigner" sign \
  --ks "$ks" \
  --ks-key-alias "$alias" \
  --ks-pass "pass:$pass" \
  --key-pass "pass:$pass" \
  --min-sdk-version 23 \
  --v1-signing-enabled true \
  --v2-signing-enabled true \
  --v3-signing-enabled true \
  --out "$out" \
  "$aligned"

echo "----- apksigner verify -----"
"$bt/apksigner" verify --verbose --print-certs "$out"
echo "----- apksigner verify (api 23, v1+v2+v3) -----"
verify_low=$(mktemp)
"$bt/apksigner" verify --verbose --print-certs --min-sdk-version 23 "$out" > "$verify_low"
cat "$verify_low"
grep -q "Verified using v1 scheme (JAR signing): true" "$verify_low"
grep -q "Verified using v2 scheme (APK Signature Scheme v2): true" "$verify_low"
grep -q "Verified using v3 scheme (APK Signature Scheme v3): true" "$verify_low"
rm -f "$verify_low"

badging=$(mktemp)
"$bt/aapt2" dump badging "$out" > "$badging"
echo "----- aapt2 dump badging -----"
cat "$badging"
BADGING_FILE="$badging" python3 - <<'PY'
import os
import re
import sys

text = open(os.environ["BADGING_FILE"], encoding="utf-8", errors="replace").read()
pkg = re.search(
    r"package: name='([^']+)' versionCode='(\d+)' versionName='([^']+)'",
    text,
)
if not pkg:
    sys.exit("badging has no package line")
name, code_s, version_name = pkg.group(1), pkg.group(2), pkg.group(3)
code = int(code_s)
if name != "kr.kaiht.now_hacked_desk":
    sys.exit(f"unexpected package {name}")
if code < 1:
    sys.exit(f"invalid versionCode {code}")
sdk = re.search(r"(?:minSdkVersion|sdkVersion):'(\d+)'", text)
target = re.search(r"targetSdkVersion:'(\d+)'", text)
if not sdk or not target:
    sys.exit("badging missing minSdk or targetSdk")
if re.search(r"testOnly='true'", text) or re.search(r"testOnly=-1", text):
    sys.exit("manifest is testOnly")
print(
    f"package={name} versionCode={code} versionName={version_name} "
    f"minSdk={sdk.group(1)} targetSdk={target.group(1)}"
)
PY
rm -f "$badging"
echo "signed apk: $out"
