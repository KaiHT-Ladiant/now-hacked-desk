#!/usr/bin/env python3
"""APK에 홈 화면 위젯이 들어 있는지, 권한이 늘지 않았는지 확인한다.

사용: check-android-widget.py <apk> <aapt2 dump permissions 출력 파일>
"""
import os
import re
import subprocess
import sys

apk, perms_file = sys.argv[1], sys.argv[2]
pkg = "kr.kaiht.now_hacked_desk"
# 앱이 원래 쓰던 것들. 위젯 때문에 더한 권한은 없다.
# DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION 은 androidx.core 가 앱 내부용으로 선언하는 서명 권한이다.
allowed = {
    "android.permission.INTERNET",
    "android.permission.POST_NOTIFICATIONS",
    f"{pkg}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION",
}

text = open(perms_file, encoding="utf-8", errors="replace").read()
used = set(re.findall(r"uses-permission(?:-sdk-23)?: name='([^']+)'", text))
print("uses-permission:", sorted(used))
extra = used - allowed
if extra:
    sys.exit(f"unexpected permissions: {sorted(extra)}")
for bad in ("RECEIVE_BOOT_COMPLETED", "WAKE_LOCK", "FOREGROUND_SERVICE", "ACCESS_NETWORK_STATE"):
    if any(bad in p for p in used):
        sys.exit(f"widget must not add {bad}")

bt = os.path.join(os.environ["ANDROID_HOME"], "build-tools", "36.0.0")
xml = subprocess.run(
    [os.path.join(bt, "aapt2"), "dump", "xmltree", "--file", "AndroidManifest.xml", apk],
    check=True, capture_output=True, text=True,
).stdout
for needle in (
    ".widget.FeedWidgetSmall",
    ".widget.FeedWidgetMedium",
    "android.appwidget.action.APPWIDGET_UPDATE",
    "android.appwidget.provider",
):
    if needle not in xml:
        sys.exit(f"manifest is missing {needle}")
for res in ("res/xml/widget_feed_small_info.xml", "res/xml/widget_feed_medium_info.xml"):
    out = subprocess.run([os.path.join(bt, "aapt2"), "dump", "xmltree", "--file", res, apk],
                         capture_output=True, text=True)
    if out.returncode != 0 or "appwidget-provider" not in out.stdout:
        sys.exit(f"{res} missing or not an appwidget-provider")
    m = re.search(r"updatePeriodMillis\(0x[0-9a-f]+\)=(\d+)", out.stdout)
    print(res, "updatePeriodMillis=", m.group(1) if m else "?")
print("android widget check ok")
