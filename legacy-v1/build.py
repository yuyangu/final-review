#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
期末冲刺 FinalReview · 手工构建脚本（不依赖 Gradle / Android Studio）

流程：aapt2 compile -> aapt2 link -> javac -> d8 -> 塞 dex -> zipalign -> apksigner
用法：python build.py [install]
"""

import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile

# 控制台编码保护：中文 Windows 默认 GBK，遇到替换字符会崩
try:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

ROOT = os.path.dirname(os.path.abspath(__file__))

SDK_BT = os.environ.get("ANDROID_BUILD_TOOLS") or r"D:\TOOLS\android-build\bt"
SDK_PLATFORM = os.environ.get("ANDROID_PLATFORM") or r"D:\TOOLS\android-build\platform"
ANDROID_JAR = os.path.join(SDK_PLATFORM, "android.jar")

AAPT2 = os.path.join(SDK_BT, "aapt2.exe")
ZIPALIGN = os.path.join(SDK_BT, "zipalign.exe")
D8_JAR = os.path.join(SDK_BT, "lib", "d8.jar")
APKSIGNER_JAR = os.path.join(SDK_BT, "lib", "apksigner.jar")
ADB = os.environ.get("ADB_PATH") or r"C:\Program Files\adb\adb.exe"

JDK_BIN = os.environ.get("JDK_BIN") or r"C:\Program Files\Microsoft\jdk-17.0.13.11-hotspot\bin"

MIN_SDK = "26"
TARGET_SDK = "35"


def _sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


_BUILD_TS = int(time.time())
VERSION_CODE = os.environ.get("FR_VERSION_CODE") or str(_BUILD_TS)
VERSION_NAME = os.environ.get("FR_VERSION_NAME") or (
    "1.1." + time.strftime("%Y%m%d.%H%M", time.localtime(_BUILD_TS)))

APP_NAME = "FinalReview"
KEYSTORE = os.path.join(ROOT, "release.keystore")
KS_PASS = os.environ.get("FR_KEYSTORE_PASSWORD", "")
KEY_ALIAS = "finalreview"


def log(msg):
    print("\n==> %s" % msg)


def run(cmd, cwd=None):
    print("    " + " ".join('"%s"' % c if " " in c else c for c in cmd))
    env = dict(os.environ)
    env["PATH"] = JDK_BIN + os.pathsep + env.get("PATH", "")
    env["JAVA_HOME"] = os.path.dirname(JDK_BIN)
    r = subprocess.run(cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env)
    out = r.stdout.decode("utf-8", "replace").strip()
    if out:
        for line in out.splitlines():
            print("    " + line)
    if r.returncode != 0:
        print("\n[构建失败] 退出码 %d" % r.returncode)
        sys.exit(r.returncode)


def is_ascii(p):
    try:
        p.encode("ascii")
        return True
    except UnicodeEncodeError:
        return False


STAGE = os.path.join(tempfile.gettempdir(), "finalreview_stage")
WORK = STAGE if not is_ascii(ROOT) else ROOT
BUILD = os.path.join(WORK, "build")


def stage():
    if WORK == ROOT:
        return
    log("工程路径含非 ASCII 字符，复制到临时目录构建")
    if os.path.isdir(STAGE):
        shutil.rmtree(STAGE)
    os.makedirs(STAGE)
    for folder in ("res", "src", "assets"):
        src = os.path.join(ROOT, folder)
        if os.path.isdir(src):
            shutil.copytree(src, os.path.join(STAGE, folder))
    shutil.copy2(os.path.join(ROOT, "AndroidManifest.xml"),
                 os.path.join(STAGE, "AndroidManifest.xml"))


def prepare():
    log("清理 build 目录")
    if os.path.isdir(BUILD):
        shutil.rmtree(BUILD)
    os.makedirs(BUILD)
    os.makedirs(os.path.join(BUILD, "gen"))
    os.makedirs(os.path.join(BUILD, "classes"))
    os.makedirs(os.path.join(BUILD, "dex"))


def compile_res():
    log("aapt2 compile 资源")
    res_zip = os.path.join(BUILD, "res.zip")
    run([AAPT2, "compile", "--dir", os.path.join(WORK, "res"), "-o", res_zip])
    return res_zip


def link_res(res_zip):
    log("aapt2 link 生成 base.apk + R.java")
    base_apk = os.path.join(BUILD, "base.apk")
    cmd = [
        AAPT2, "link",
        "-o", base_apk,
        "-I", ANDROID_JAR,
        "--manifest", os.path.join(WORK, "AndroidManifest.xml"),
        "-R", res_zip,
        "--java", os.path.join(BUILD, "gen"),
        "--min-sdk-version", MIN_SDK,
        "--target-sdk-version", TARGET_SDK,
        "--version-code", VERSION_CODE,
        "--version-name", VERSION_NAME,
        "--replace-version",
        "--auto-add-overlay",
    ]
    assets = os.path.join(WORK, "assets")
    if os.path.isdir(assets):
        cmd += ["-A", assets]
    run(cmd)
    return base_apk


def collect_sources():
    sources = []
    for base in (os.path.join(WORK, "src"), os.path.join(BUILD, "gen")):
        for root, _, files in os.walk(base):
            for f in files:
                if f.endswith(".java"):
                    sources.append(os.path.join(root, f))
    return sources


def javac():
    log("javac 编译 Java 源码")
    sources = collect_sources()
    print("    %d 个源文件" % len(sources))

    argfile = os.path.join(BUILD, "javac.args")
    with open(argfile, "w", encoding="utf-8") as f:
        f.write("-encoding UTF-8\n")
        f.write("-source 8\n-target 8\n-nowarn\n")
        f.write('-classpath "%s"\n' % ANDROID_JAR.replace("\\", "/"))
        f.write('-d "%s"\n' % os.path.join(BUILD, "classes").replace("\\", "/"))
        for s in sources:
            f.write('"%s"\n' % s.replace("\\", "/"))

    run([os.path.join(JDK_BIN, "javac.exe"), "@" + argfile])


def make_class_jar():
    log("打包 class 成 jar")
    out_path = os.path.join(BUILD, "app-classes.jar")
    classes_dir = os.path.join(BUILD, "classes")
    count = 0
    with zipfile.ZipFile(out_path, "w", zipfile.ZIP_DEFLATED) as z:
        for root, _, files in os.walk(classes_dir):
            for f in files:
                if not f.endswith(".class"):
                    continue
                full = os.path.join(root, f)
                z.write(full, os.path.relpath(full, classes_dir).replace("\\", "/"))
                count += 1
    print("    %d 个 class" % count)
    return out_path


def dex(app_jar):
    log("d8 转 dex")
    run([
        os.path.join(JDK_BIN, "java.exe"), "-cp", D8_JAR,
        "com.android.tools.r8.D8",
        "--release",
        "--lib", ANDROID_JAR,
        "--min-api", MIN_SDK,
        "--output", os.path.join(BUILD, "dex"),
        app_jar,
    ])
    dex_path = os.path.join(BUILD, "dex", "classes.dex")
    if not os.path.isfile(dex_path):
        print("[d8] 没有产出 classes.dex")
        sys.exit(1)
    print("    classes.dex %.1f KB" % (os.path.getsize(dex_path) / 1024.0))
    return dex_path


def pack(base_apk, dex_path):
    log("把 classes.dex 打进 APK")
    packed = os.path.join(BUILD, "packed.apk")
    shutil.copyfile(base_apk, packed)
    with zipfile.ZipFile(packed, "a", zipfile.ZIP_DEFLATED) as z:
        z.write(dex_path, "classes.dex")
    return packed


def ensure_keystore():
    if os.path.isfile(KEYSTORE):
        return
    log("生成签名证书")
    run([
        os.path.join(JDK_BIN, "keytool.exe"), "-genkeypair",
        "-keystore", KEYSTORE,
        "-alias", KEY_ALIAS,
        "-storepass", KS_PASS,
        "-keypass", KS_PASS,
        "-keyalg", "RSA",
        "-keysize", "2048",
        "-validity", "20000",
        "-dname", "CN=FinalReview,O=Xiaobu,C=CN",
    ])


def align_and_sign(packed, out_apk):
    log("zipalign 对齐")
    aligned = os.path.join(BUILD, "aligned.apk")
    run([ZIPALIGN, "-f", "4", packed, aligned])

    log("apksigner 签名")
    ensure_keystore()
    run([
        os.path.join(JDK_BIN, "java.exe"), "-jar", APKSIGNER_JAR, "sign",
        "--ks", KEYSTORE,
        "--ks-pass", "pass:" + KS_PASS,
        "--key-pass", "pass:" + KS_PASS,
        "--ks-key-alias", KEY_ALIAS,
        "--out", out_apk,
        aligned,
    ])


def install(apk):
    log("安装到设备")
    run([ADB, "install", "-r", apk])


def read_notes():
    path = os.path.join(ROOT, "release_note.txt")
    notes = []
    if os.path.isfile(path):
        for line in open(path, encoding="utf-8"):
            t = line.strip()
            if t and not t.startswith("#"):
                notes.append(t)
    return notes


def write_meta(apk_path):
    import json as _json
    notes = read_notes()
    meta = {
        "versionCode": int(VERSION_CODE),
        "versionName": VERSION_NAME,
        "builtAt": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(_BUILD_TS)),
        "size": os.path.getsize(apk_path),
        "sha256": _sha256(apk_path),
        "apk": APP_NAME + ".apk",
        "apkUrl": "https://github.com/yuyangu/final-review/releases/download/v%s/%s.apk"
                  % (VERSION_NAME, APP_NAME),
        "note": "\n".join(notes),
        "changelog": notes,
    }
    json_path = os.path.join(ROOT, "version.json")
    with open(json_path, "w", encoding="utf-8") as f:
        _json.dump(meta, f, ensure_ascii=False, indent=2)
        f.write("\n")
    dist = os.path.join(ROOT, "dist")
    os.makedirs(dist, exist_ok=True)
    shutil.copy2(apk_path, os.path.join(dist, APP_NAME + ".apk"))
    shutil.copy2(json_path, os.path.join(dist, "version.json"))
    print("[OK] version.json 已更新（code=%d, name=%s）" % (int(VERSION_CODE), VERSION_NAME))


def main():
    stage()
    prepare()
    res_zip = compile_res()
    base_apk = link_res(res_zip)
    javac()
    app_jar = make_class_jar()
    dex_path = dex(app_jar)
    packed = pack(base_apk, dex_path)

    out_apk = os.path.join(ROOT, APP_NAME + ".apk")
    if os.path.isfile(out_apk):
        os.remove(out_apk)
    align_and_sign(packed, out_apk)

    print("\n[OK] %s（%.0f KB）" % (out_apk, os.path.getsize(out_apk) / 1024.0))
    write_meta(out_apk)

    if "install" in sys.argv:
        install(out_apk)


if __name__ == "__main__":
    main()
