#!/usr/bin/env bash
# מתקין את ה-APK באמולטור, מפעיל, מצלם מסכים ומוודא שדבר לא קרס.
set -u
P=io.sadrana.app; mkdir -p shots
A=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
shot() { adb exec-out screencap -p > "shots/$A-$1.png"; }
tap() { # לוחץ על רכיב לפי הטקסט שלו
  for _ in 1 2 3 4 5 6; do
    adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb pull /sdcard/ui.xml shots/ui.xml >/dev/null 2>&1
    XY=$(python3 - "$1" <<'PY'
import re, sys
import xml.etree.ElementTree as E
for n in E.parse("shots/ui.xml").iter("node"):
    t = n.get("text") or n.get("content-desc") or ""
    a = list(map(int, re.findall(r"\d+", n.get("bounds", "")))) or [0] * 4
    if t.strip() in (sys.argv[1], f"{sys.argv[1]} {sys.argv[1]}") and a[2] - a[0] > 8 and a[3] - a[1] > 14:
        print((a[0] + a[2]) // 2, (a[1] + a[3]) // 2); break
PY
)
    [ -n "$XY" ] && { adb shell input tap $XY; sleep 4; return 0; }
    adb shell input swipe 160 480 160 160 300; sleep 2 # אולי הוא מתחת לקצה המסך
  done
  echo "לא נמצא: $1"; return 1
}
echo 'bill for electricity, total 120' > note.txt
adb shell mkdir -p /sdcard/Download /sdcard/Documents
adb push note.txt /sdcard/Documents/electricity.txt; adb push installer/mac.png /sdcard/Download/picture.png
adb install dist/*.apk || exit 1
adb logcat -c
adb shell am start -W -n $P/.MainActivity; sleep 15; shot 1-first
for p in READ_EXTERNAL_STORAGE WRITE_EXTERNAL_STORAGE POST_NOTIFICATIONS RECORD_AUDIO; do adb shell pm grant $P android.permission.$p 2>/dev/null; done
[ "$A" -ge 30 ] && adb shell appops set --uid $P MANAGE_EXTERNAL_STORAGE allow
# באנדרואיד 7 כלי הבדיקה אינו מעדכן מיקומים אחרי גלילה. שני הצילומים הראשונים במסך צר, והמשך הבדיקה במסך שהכול נכנס בו
adb shell input keyevent HOME; sleep 2; [ "$A" -lt 26 ] && { adb shell am force-stop $P; adb shell wm size 400x1000; sleep 3; }
adb shell am start -W -n $P/.MainActivity; sleep 8; shot 2-folders
F=0
tap 'המשך' || F=1; shot 3-key
tap 'דילוג בינתיים' || F=1; shot 4-last
tap 'כניסה לסדרנא'; sleep 3; tap 'דילוג'; sleep 3; shot 5-home
adb shell am start -W -n $P/.QuickActivity; sleep 5; adb shell input text electricity; sleep 4; shot 6-quick
adb shell input keyevent BACK; sleep 2
adb shell am start -n $P/.MainActivity; sleep 4; tap 'קבצים' || F=1; shot 7-files
tap 'עוד' || F=1
# הדפדפן של אנדרואיד 7 אינו מדווח לכלי הבדיקה על תפריט שנפתח, ולכן שם הלחיצה לפי מיקום
if [ "$A" -lt 26 ]; then adb shell input tap 110 934; sleep 4; else tap 'הגדרות' || F=1; fi; shot 8-settings
adb shell pidof $P || { echo 'התהליך נסגר'; F=1; }
adb logcat -d > "shots/$A-log.txt"
grep -E "FATAL EXCEPTION|Fatal signal|chromium.*(Uncaught|Refused)" "shots/$A-log.txt" && F=1
exit $F
