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
# 1.1.4 APK에 이미 있던 권한 그대로다. 위젯 때문에 더한 권한은 없다.
# RECEIVE_BOOT_COMPLETED, WAKE_LOCK 은 tauri-plugin-notification(예약 알림 복원)이 선언한다.
# DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION 은 androidx.core 가 앱 내부용으로 선언하는 서명 권한이다.
allowed = {
    "android.permission.INTERNET",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.RECEIVE_BOOT_COMPLETED",
    "android.permission.WAKE_LOCK",
    f"{pkg}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION",
}

text = open(perms_file, encoding="utf-8", errors="replace").read()
used = set(re.findall(r"uses-permission(?:-sdk-23)?: name='([^']+)'", text))
print("uses-permission:", sorted(used))
extra = used - allowed
if extra:
    sys.exit(f"unexpected permissions: {sorted(extra)}")
for bad in ("FOREGROUND_SERVICE", "ACCESS_NETWORK_STATE", "SCHEDULE_EXACT_ALARM"):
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
# 릴리스 빌드는 리소스 경로를 줄이므로(res/xml/... -> res/Ab.xml) 리소스 표에서 실제 파일을 찾는다.
table = subprocess.run([os.path.join(bt, "aapt2"), "dump", "resources", apk],
                       check=True, capture_output=True, text=True).stdout
for name in ("xml/widget_feed_small_info", "xml/widget_feed_medium_info",
             "layout/widget_feed_small", "layout/widget_feed_medium"):
    m = re.search(re.escape(name) + r"\b.*?\(file\) (\S+)", table, re.S)
    if not m:
        sys.exit(f"resource {name} is missing")
    path = m.group(1)
    if name.startswith("xml/"):
        out = subprocess.run([os.path.join(bt, "aapt2"), "dump", "xmltree", "--file", path, apk],
                             capture_output=True, text=True)
        if out.returncode != 0 or "appwidget-provider" not in out.stdout:
            sys.exit(f"{name} ({path}) is not an appwidget-provider")
        p = re.search(r"updatePeriodMillis\(0x[0-9a-f]+\)=(\d+)", out.stdout)
        print(name, path, "updatePeriodMillis=", p.group(1) if p else "?")
    else:
        print(name, path)
print("android widget check ok")
