#!/usr/bin/env python3
"""رقم الإصدار بيتحسب لوحده قبل كل بناء.

الرقم = 0.6.<عدد الكوميتات> — كل كوميت جديد بيرفع الرقم، فالمثبت الجديد
دايمًا أعلى من المتثبت ويركب فوقه، من غير ما حد يكتب رقم بإيده.
نفس الرقم بيطلع في أي مكان (جهازك أو GitHub) لأنه محسوب من تاريخ المشروع.

الاستخدام: python3 tools/set_build_version.py
"""

import sys

for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

import json
import os
import re
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# الجزء الأول من الإصدار: بيتغير بإيد لما نطلع إصدار رئيسي جديد
BASE = "0.6"

# ملفات الإعداد اللي شايلة الرقم اللي البرنامج والمثبت بيقروا منه.
# Cargo.toml ما بيتلمسش: رقمه مالوش لازمة للواجهة، وتغييره كل بناء بيكسر كاش
# البناء في GitHub (الرقم داخل في Cargo.lock).
CONFIGS = [
    os.path.join(ROOT, "src-tauri", "tauri.conf.json"),
    os.path.join(ROOT, "installer", "tauri.conf.json"),
    os.path.join(ROOT, "uninstaller", "tauri.conf.json"),
]


def git_commits():
    """عدد الكوميتات في التاريخ الحالي — بيرتفع لوحده مع كل كوميت."""
    out = subprocess.check_output(
        ["git", "-C", ROOT, "rev-list", "--count", "HEAD"],
        stderr=subprocess.STDOUT,
    )
    return int(out.decode("utf-8", "replace").strip())


def current_version():
    n = git_commits()
    if n <= 0:
        raise SystemExit("مش قادر أحسب عدد الكوميتات")
    return "%s.%d" % (BASE, n)


def conf_version(path):
    """الإصدار المكتوب في ملف إعداد (أول "version" في أول مستوى)."""
    with open(path, encoding="utf-8") as f:
        text = f.read()
    m = re.search(r'^\s*"version"\s*:\s*"([^"]*)"', text, re.M)
    return m.group(1) if m else ""


def write_conf_version(path, version):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    new, count = re.subn(
        r'^(\s*"version"\s*:\s*")([^"]*)(")',
        lambda m: m.group(1) + version + m.group(3),
        text,
        count=1,
        flags=re.M,
    )
    if count != 1:
        raise SystemExit("مفيش سطر إصدار في %s" % path)
    # نتأكد إن الملف فضل JSON سليم قبل ما نكتبه
    json.loads(new)
    with open(path, "w", encoding="utf-8") as f:
        f.write(new)


def apply(version=None):
    """بيحط الرقم في كل ملفات الإعداد وبيرجّعه."""
    v = version or current_version()
    for path in CONFIGS:
        write_conf_version(path, v)
    return v


def main():
    v = apply()
    print("الإصدار: %s" % v)
    for path in CONFIGS:
        print("  %s: %s" % (os.path.relpath(path, ROOT), conf_version(path)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
