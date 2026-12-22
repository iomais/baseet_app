#!/usr/bin/env python3
"""تجهيز حزمة البرنامج اللي بتتحط جوه المثبت (installer/payload.xz).

الاستخدام: python3 tools/make_installer_payload.py

- بيبني ملف الإزالة (uninstaller) أول حاجة.
- بيجمع: baseet_desktop.exe + ملفات الواجهة + baseet_uninstall.exe + manifest.json.
- الحزمة: zip من غير ضغط (stored) جوّه xz -9e — xz لوحده هو اللي بيضغط، فالملف
  بيطلع أصغر بحوالي الربع من zip deflate، وكود القراءة في البرنامج بيفضل زي ما هو
  بعد ما يفك الـxz.
- بيحسب رقم الإصدار الجديد (0.6.<عدد الكوميتات>) وبيحطه في ملفات الإعداد،
  وبيتأكد إن البرنامج والمثبت والإزالة شايلين نفس الرقم.
- المخرج: installer/payload.xz
"""

import sys

# ويندوز بيطبع بترميز cp1252، فالعربي في الرسائل بيرمي UnicodeEncodeError
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

import json
import lzma
import os
import re
import subprocess
import zipfile
import io

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import set_build_version  # noqa: E402  (نفس المجلد)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP_CARGO = os.path.join(ROOT, "src-tauri", "Cargo.toml")
INST_CARGO = os.path.join(ROOT, "installer", "Cargo.toml")
UNINST_CARGO = os.path.join(ROOT, "uninstaller", "Cargo.toml")
APP_EXE = os.path.join(ROOT, "src-tauri", "target", "release", "baseet_desktop.exe")
UNINST_EXE = os.path.join(ROOT, "uninstaller", "target", "release", "baseet_uninstall.exe")
UI_DIR = os.path.join(ROOT, "src-tauri", "ui")
OUT = os.path.join(ROOT, "installer", "payload.xz")
# الملف القديم: بيتشال لو موجود من بناء قديم
OLD_ZIP = os.path.join(ROOT, "installer", "payload.zip")

UI_EXT = (".html", ".js", ".css", ".png", ".svg", ".ico", ".woff", ".woff2", ".ttf", ".json")


def version_of(path):
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = re.match(r'\s*version\s*=\s*"([^"]+)"', line)
            if m:
                return m.group(1)
    return ""


def main():
    # رقم البناء بيتحسب هنا وبينكتب في ملفات الإعداد التلاتة، فالمثبت الجديد
    # دايمًا أعلى من المتثبت — من غير أي رقم يتكتب بإيد
    build_ver = set_build_version.apply()

    app_ver = version_of(APP_CARGO)
    inst_ver = version_of(INST_CARGO)
    uninst_ver = version_of(UNINST_CARGO)
    if not app_ver:
        print("مش لاقي الإصدار في %s" % APP_CARGO)
        return 1
    if app_ver != inst_ver or app_ver != uninst_ver:
        # مش قاتل: المثبت بيقرا إصداره من manifest.json جوه الحزمة، وإصدار Cargo هنا
        # مش بيوصل للمستخدم. بنطبع تنبيه وبنكمّل برقم البرنامج.
        print("تنبيه: إصدارات Cargo مختلفة (البرنامج %s / المثبت %s / الإزالة %s) — هنستخدم %s"
              % (app_ver, inst_ver, uninst_ver, app_ver))

    # الإعدادات التلاتة لازم تشيل رقم البناء نفسه، وإلا المثبت هيقارن برقم غلط
    for conf in set_build_version.CONFIGS:
        got = set_build_version.conf_version(conf)
        if got != build_ver:
            print("إصدار %s هو %s مش %s" % (os.path.relpath(conf, ROOT), got, build_ver))
            return 1
    if not os.path.isfile(APP_EXE):
        print("ملف التشغيل المبني مش موجود: %s" % APP_EXE)
        return 1

    # ملف الإزالة: بيتحط جوه مجلد التثبيت وقت التثبيت
    print("بناء ملف الإزالة…")
    cargo = os.environ.get("CARGO") or "cargo"
    code = subprocess.call([cargo, "build", "--release", "--manifest-path", UNINST_CARGO])
    if code != 0:
        print("فشل بناء ملف الإزالة")
        return code
    if not os.path.isfile(UNINST_EXE):
        print("ملف الإزالة مش موجود بعد البناء: %s" % UNINST_EXE)
        return 1

    entries = [(APP_EXE, "baseet_desktop.exe"), (UNINST_EXE, "baseet_uninstall.exe")]
    ui_files = []
    if os.path.isdir(UI_DIR):
        for name in sorted(os.listdir(UI_DIR)):
            src = os.path.join(UI_DIR, name)
            if os.path.isfile(src) and name.lower().endswith(UI_EXT):
                ui_files.append("ui/" + name)
                entries.append((src, "ui/" + name))
    if not ui_files:
        print("مفيش ملفات واجهة في: %s" % UI_DIR)
        return 1

    manifest = {"version": build_ver, "files": [rel for _, rel in entries]}
    if os.path.exists(OUT):
        os.remove(OUT)
    if os.path.exists(OLD_ZIP):
        os.remove(OLD_ZIP)
    # zip من غير ضغط في الرام، وبعده xz على أقصى مستوى
    raw = io.BytesIO()
    with zipfile.ZipFile(raw, "w", zipfile.ZIP_STORED) as z:
        for src, rel in entries:
            z.write(src, rel)
        z.writestr("manifest.json", json.dumps(manifest, ensure_ascii=False))
    packed = raw.getvalue()
    with open(OUT, "wb") as f:
        f.write(lzma.compress(packed, format=lzma.FORMAT_XZ, preset=9 | lzma.PRESET_EXTREME))

    size = os.path.getsize(OUT)
    print(
        "payload: %s — %.2f ميجا (zip من غير ضغط %.2f ميجا) — %d ملف — الإصدار %s"
        % (OUT, size / 1048576.0, len(packed) / 1048576.0, len(entries) + 1, build_ver)
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
