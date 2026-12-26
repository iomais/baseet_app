#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""توقيع حزمة تحديث لبرنامج «بسيط».

بياخد الحزمة اللي اتطلعت من pack_update.py ويعمل جنبها ملف بنفس الاسم + .sig
محتواه توقيع RSA (PKCS#1 v1.5 مع SHA-256) على بايتات الحزمة بالمفتاح الخاص.

البرنامج جوّاه المفتاح العام بس، وأي حزمة من غير التوقيع ده أو بتوقيع مفتاح
تاني بتترفض قبل ما تلمس أي ملف.

مش محتاج أي مكتبة: openssl مش مطلوب، وبيشتغل على ويندوز ولينكس بنفس الشكل.

الاستخدام:
    python3 tools/sign_update.py <الحزمة.zip> --key <المفتاح.key> [--out <التوقيع>]
    python3 tools/sign_update.py <الحزمة.zip> --verify --key <المفتاح.pub>

لو --out مش مكتوب، التوقيع بيتكتب جنب الحزمة باسم <الحزمة>.sig
"""

import argparse
import hashlib
import sys

SHA256_DIGEST_INFO = bytes.fromhex("3031300d060960864801650304020105000420")


def der_read(buf, pos):
    tag = buf[pos]
    pos += 1
    ln = buf[pos]
    pos += 1
    if ln & 0x80:
        n = ln & 0x7F
        ln = int.from_bytes(buf[pos:pos + n], "big")
        pos += n
    return tag, buf[pos:pos + ln], pos + ln


def der_int(buf):
    tag, body, _ = der_read(buf, 0)
    if tag != 0x02:
        raise ValueError("مش عدد صحيح في المفتاح")
    return int.from_bytes(body, "big")


def pem_body(text):
    lines = [l.strip() for l in text.strip().splitlines()]
    body = [l for l in lines if l and not l.startswith("-----")]
    import base64

    return base64.b64decode("".join(body))


def read_private_key(path):
    raw = pem_body(open(path, "r", encoding="utf-8").read())
    tag, seq, _ = der_read(raw, 0)
    if tag != 0x30:
        raise ValueError("ملف المفتاح مش بصيغة معروفة")
    # PKCS#8: 0, algid, OCTET STRING فيه مفتاح PKCS#1
    _, first, nxt = der_read(seq, 0)
    if first == b"\x00":
        _, _alg, nxt = der_read(seq, nxt)
        tag2, octets, _ = der_read(seq, nxt)
        if tag2 != 0x04:
            raise ValueError("مفتاح PKCS#8 غريب")
        tag4, inner, _ = der_read(octets, 0)
        if tag4 != 0x30:
            raise ValueError("مفتاح PKCS#8 غريب")
        return parse_pkcs1(inner)
    # PKCS#1 مباشرة
    return parse_pkcs1(seq)


def parse_pkcs1(seq):
    pos = 0
    vals = []
    for _ in range(4):  # version, n, e, d
        tag, body, pos = der_read(seq, pos)
        if tag != 0x02:
            raise ValueError("مفتاح RSA غريب")
        vals.append(int.from_bytes(body, "big"))
    _, n, e, d = vals
    return n, e, d


def read_public_key(path):
    raw = pem_body(open(path, "r", encoding="utf-8").read())
    tag, seq, _ = der_read(raw, 0)
    if tag != 0x30:
        raise ValueError("ملف المفتاح العام مش بصيغة معروفة")
    _, _alg, pos = der_read(seq, 0)
    tag, bits, _ = der_read(seq, pos)
    if tag != 0x03:
        raise ValueError("المفتاح العام مش BIT STRING")
    inner = bits[1:]  # أول بايت عدد بتات مش مستخدمة
    _, rsa, _ = der_read(inner, 0)
    pos = 0
    tag, nbody, pos = der_read(rsa, pos)
    tag2, ebody, pos = der_read(rsa, pos)
    return int.from_bytes(nbody, "big"), int.from_bytes(ebody, "big")


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.digest()


def sign(path, key_path):
    n, _e, d = read_private_key(key_path)
    k = (n.bit_length() + 7) // 8
    digest = sha256_file(path)
    info = SHA256_DIGEST_INFO + digest
    if len(info) + 11 > k:
        raise ValueError("المفتاح صغير على التوقيع")
    em = b"\x00\x01" + b"\xff" * (k - len(info) - 3) + b"\x00" + info
    sig = pow(int.from_bytes(em, "big"), d, n)
    return sig.to_bytes(k, "big")


def verify(path, pub_path, sig_bytes):
    n, e = read_public_key(pub_path)
    k = (n.bit_length() + 7) // 8
    if len(sig_bytes) != k:
        return False
    m = pow(int.from_bytes(sig_bytes, "big"), e, n)
    em = m.to_bytes(k, "big")
    info = SHA256_DIGEST_INFO + sha256_file(path)
    return em == b"\x00\x01" + b"\xff" * (k - len(info) - 3) + b"\x00" + info


def main(argv=None):
    ap = argparse.ArgumentParser(description="توقيع حزمة تحديث بسيط")
    ap.add_argument("package")
    ap.add_argument("--key", required=True, help="المفتاح الخاص (أو العام مع --verify)")
    ap.add_argument("--out", help="مسار ملف التوقيع")
    ap.add_argument("--verify", action="store_true", help="يتأكد من توقيع موجود بدل ما يوقّع")
    ap.add_argument("--sig", help="ملف التوقيع اللي هيتأكد منه --verify")
    a = ap.parse_args(argv)

    if a.verify:
        sig_path = a.sig or (a.package + ".sig")
        import base64

        raw = open(sig_path, "rb").read().strip()
        try:
            sig = base64.b64decode(raw, validate=True)
        except Exception:
            sig = raw  # توقيع خام مش base64
        ok = verify(a.package, a.key, sig)
        print("التوقيع صح" if ok else "التوقيع مش صح")
        return 0 if ok else 1

    sig = sign(a.package, a.key)
    import base64

    out = a.out or (a.package + ".sig")
    with open(out, "w", encoding="utf-8") as f:
        f.write(base64.b64encode(sig).decode("ascii"))
        f.write("\n")
    print("اتوقّعت: {}".format(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
