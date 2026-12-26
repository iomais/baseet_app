#!/usr/bin/env python3
"""يبني حزمة تحديث: ملف التشغيل في جذر الحزمة، وملفات الواجهة كلها جوه مجلد ui.

الاستخدام: python3 tools/make_update.py <ملف التشغيل exe> <مجلد الواجهة> <الإصدار> [ملف الخروج] [--key مفتاح.key]

مع --key الحزمة بتتوقّع في نفس الخطوة وبيطلع جنبها <اسم الحزمة>.sig، والبرنامج
بيرفض أي حزمة من غير التوقيع ده.

- مفيش أي ملف واجهة بيطلع في جذر البرنامج: كلها بتتنسخ جوه ui/.
- البرنامج نفسه بيشيل أي نسخة قديمة سايبة في الجذر وقت التحديث (بعد نسخة احتياطية).
"""

import sys

# ويندوز بيطبع بترميز cp1252، فالعربي في الرسائل بيرمي UnicodeEncodeError
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass
import os
import shutil
import subprocess
import sys
import tempfile

UI_EXT = (".html", ".js", ".css", ".png", ".svg", ".ico", ".woff", ".woff2", ".ttf", ".json")


def main():
    args = [a for a in sys.argv[1:]]
    key = None
    if "--key" in args:
        i = args.index("--key")
        if i + 1 >= len(args):
            print("--key محتاج مسار المفتاح")
            return 2
        key = args[i + 1]
        del args[i:i + 2]
    if len(args) < 3:
        print(__doc__)
        return 2
    exe, ui_dir, version = args[0], args[1], args[2]
    out = args[3] if len(args) > 3 else "baseet-%s-update.zip" % version
    if not os.path.isfile(exe):
        print("ملف التشغيل مش موجود: %s" % exe)
        return 1
    if not os.path.isdir(ui_dir):
        print("مجلد الواجهة مش موجود: %s" % ui_dir)
        return 1

    stage = tempfile.mkdtemp(prefix="baseet_pkg_")
    try:
        shutil.copy2(exe, os.path.join(stage, os.path.basename(exe)))
        dst_ui = os.path.join(stage, "ui")
        os.makedirs(dst_ui)
        count = 0
        for name in sorted(os.listdir(ui_dir)):
            src = os.path.join(ui_dir, name)
            if os.path.isfile(src) and name.lower().endswith(UI_EXT):
                shutil.copy2(src, os.path.join(dst_ui, name))
                count += 1
        if count == 0:
            print("مفيش ملفات واجهة في: %s" % ui_dir)
            return 1
        pack = os.path.join(os.path.dirname(os.path.abspath(__file__)), "pack_update.py")
        rc = subprocess.call([sys.executable, pack, stage, version, out])
        if rc != 0:
            return rc
        if key:
            # التوقيع بعد البناء على طول: الحزمة من غير توقيع مش هتتثبت عند المستخدم
            signer = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sign_update.py")
            return subprocess.call([sys.executable, signer, out, "--key", key])
        print("تنبيه: الحزمة اتطلعت من غير توقيع. البرنامج هيرفضها لحد ما تتوقّع بـ--key.")
        return 0
    finally:
        shutil.rmtree(stage, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
