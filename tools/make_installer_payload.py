#!/usr/bin/env python3
"""تجهيز حزمة البرنامج اللي بتتحط جوه المثبت (installer/payload.zip).

الاستخدام: python3 tools/make_installer_payload.py

- بياخد ملف التشغيل المبني (src-tauri/target/release/sahl_desktop.exe) + مجلد الواجهة.
- بيقرا الإصدار من src-tauri/Cargo.toml، وبيتأكد إنه زي إصدار المثبت نفسه.
- المخرج: installer/payload.zip (بيتبني بنفس أداة حزمة التحديث: manifest.json + exe + ui/).
"""

import sys

# ويندوز بيطبع بترميز cp1252، فالعربي في الرسائل بيرمي UnicodeEncodeError
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP_CARGO = os.path.join(ROOT, "src-tauri", "Cargo.toml")
INST_CARGO = os.path.join(ROOT, "installer", "Cargo.toml")
APP_EXE = os.path.join(ROOT, "src-tauri", "target", "release", "sahl_desktop.exe")
UI_DIR = os.path.join(ROOT, "src-tauri", "ui")
OUT = os.path.join(ROOT, "installer", "payload.zip")


def version_of(path):
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = re.match(r'\s*version\s*=\s*"([^"]+)"', line)
            if m:
                return m.group(1)
    return ""


def main():
    app_ver = version_of(APP_CARGO)
    inst_ver = version_of(INST_CARGO)
    if not app_ver:
        print("مش لاقي الإصدار في %s" % APP_CARGO)
        return 1
    if app_ver != inst_ver:
        print("إصدار المثبت (%s) مش زي إصدار البرنامج (%s)" % (inst_ver, app_ver))
        return 1
    if not os.path.isfile(APP_EXE):
        print("ملف التشغيل المبني مش موجود: %s" % APP_EXE)
        return 1
    cmd = [
        sys.executable,
        os.path.join(ROOT, "tools", "make_update.py"),
        APP_EXE,
        UI_DIR,
        app_ver,
        OUT,
    ]
    code = subprocess.call(cmd)
    if code != 0:
        return code
    size = os.path.getsize(OUT)
    print("payload: %s — %.1f ميجا — الإصدار %s" % (OUT, size / 1048576.0, app_ver))
    return 0


if __name__ == "__main__":
    sys.exit(main())
