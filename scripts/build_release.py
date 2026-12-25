#!/usr/bin/env python3
"""FinalReview v2.0.3 双端构建/打包脚本。用法: windows | android | manifest | all"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TAURI = ROOT / "src-tauri"
DIST = ROOT / "dist"
VERSION = os.environ.get("FINALREVIEW_VERSION_NAME", "2.0.3")
VERSION_CODE = int(os.environ.get("FINALREVIEW_VERSION_CODE", "2026122504"))
JDK = Path(os.environ.get("JDK_HOME", r"C:\Program Files\Microsoft\jdk-17.0.13.11-hotspot"))
SDK = Path(os.environ.get("ANDROID_HOME", r"D:\TOOLS\android-sdk"))
NDK = Path(os.environ.get("NDK_HOME", r"D:\TOOLS\android-ndk\android-ndk-r27c"))
W64 = Path(os.environ.get("W64DEVKIT", r"D:\TOOLS\w64devkit"))
REPO = "https://github.com/yuyangu/final-review"
NDK_BIN = NDK / "toolchains/llvm/prebuilt/windows-x86_64/bin"


def run(cmd, cwd=ROOT, env=None):
    print(">>", " ".join(str(c) for c in cmd), flush=True)
    r = subprocess.run([str(c) for c in cmd], cwd=str(cwd), env=env)
    if r.returncode:
        raise SystemExit(r.returncode)


def tool_env(android=False):
    env = dict(os.environ)
    parts = [str(W64 / "bin")]
    if android:
        parts = [str(NDK_BIN), str(JDK / "bin"), *parts]
        env.update(JAVA_HOME=str(JDK), ANDROID_HOME=str(SDK), NDK_HOME=str(NDK))
    env["PATH"] = os.pathsep.join(parts + [env.get("PATH", "")])
    env["CC"] = str(W64 / "bin/gcc.exe")
    env["FINALREVIEW_VERSION_NAME"] = VERSION
    return env


def ensure_tools(android=False):
    try:
        sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        eh = Path(sysroot) / "lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained/libgcc_eh.a"
        dst = next((W64 / "lib/gcc/x86_64-w64-mingw32").glob("*/libgcc.a")).parent / "libgcc_eh.a"
        if eh.exists() and not dst.exists():
            shutil.copy2(eh, dst)
    except Exception as exc:
        print("跳过 libgcc_eh 检查:", exc)
    if android:
        for name in ("dlltool.exe", "as.exe", "ld.exe"):
            if (W64 / "bin" / name).exists() and not (NDK_BIN / name).exists():
                shutil.copy2(W64 / "bin" / name, NDK_BIN / name)


def sha(p: Path) -> str:
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def build_windows():
    DIST.mkdir(exist_ok=True)
    ensure_tools()
    env = tool_env()
    run(["npm.cmd", "run", "build"], env=env)
    run(["cargo", "build", "--release", "--features", "tauri/custom-protocol"], cwd=TAURI, env=env)
    run([ROOT / "node_modules/.bin/tauri.cmd", "bundle", "--bundles", "nsis", "--ci"], env=env)
    rel = TAURI / "target/release"
    inst = max((rel / "bundle/nsis").glob("FinalReview_*_x64-setup.exe"), key=lambda p: p.stat().st_mtime)
    target = DIST / f"FinalReview_{VERSION}_x64-setup.exe"
    shutil.copy2(inst, target)
    portable = DIST / f"FinalReview_{VERSION}_windows_x64.zip"
    with zipfile.ZipFile(portable, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.write(rel / "finalreview.exe", "FinalReview.exe")
        z.write(rel / "WebView2Loader.dll", "WebView2Loader.dll")
        z.writestr("使用说明.txt", f"FinalReview v{VERSION} 便携版\r\n解压后双击 FinalReview.exe。\r\nWindows 11 自带 WebView2；旧系统请先安装 WebView2 Runtime。\r\n未做代码签名，系统提示时选择仍要运行。\r\n")
    print("Windows 完成:", target, portable)


def build_android():
    DIST.mkdir(exist_ok=True)
    ensure_tools(android=True)
    run([ROOT / "node_modules/.bin/tauri.cmd", "android", "build", "--apk", "--target", "aarch64", "--ci"], env=tool_env(android=True))
    gen = TAURI / "gen/android"
    apk = max(gen.glob("app/build/outputs/apk/**/release/*.apk"), key=lambda p: p.stat().st_mtime)
    shutil.copy2(apk, DIST / "FinalReview.apk")
    print("Android 完成:", DIST / "FinalReview.apk")


def write_manifest():
    tag = f"v{VERSION}"
    release = f"{REPO}/releases/download/{tag}"
    note = (
        "FinalReview v2.0.3：在线学习平台登录全面升级。\r\n"
        "雨课堂、学习通、U校园、知到四个平台都能在 App 内直接完成登录，登录后展示个人信息与课程列表；\r\n"
        "Windows 与 Android 双端同步更新，继续包含跟随系统的明亮 / 暗色主题。"
    )
    changelog = [
        "新增 U校园账号密码登录：学号 / 手机号 + 密码，密码按门户同款 AES-128-CBC 加密后提交；也可粘贴网页 Cookie 登录",
        "新增知到 App 扫码登录：App 内生成登录二维码并自动轮询扫码状态，确认后换取会话并读取课程列表",
        "雨课堂、学习通支持 Cookie 校验登录，校验通过后读取头像、昵称、学号与课程列表",
        "登录成功展示已登录卡片与课程列表，支持退出登录与切换账号；切换平台自动重置登录状态与二维码轮询",
        "账号密码只用于本次登录请求，不保存明文；Cookie 与登录会话仅本次运行内有效，不写入磁盘",
        "版本 2.0.3（versionCode 2026122504）；沿用原包名、签名与数据目录，可覆盖升级",
    ]
    m = {"versionCode": VERSION_CODE, "versionName": VERSION, "builtAt": time.strftime("%Y-%m-%d %H:%M:%S"),
         "note": note, "changelog": changelog, "windows": None, "android": None}
    apk = DIST / "FinalReview.apk"
    if apk.exists():
        m["android"] = {"versionCode": VERSION_CODE, "versionName": VERSION, "apk": "FinalReview.apk",
                        "apkUrl": f"{release}/FinalReview.apk", "size": apk.stat().st_size, "sha256": sha(apk)}
        m.update({"size": apk.stat().st_size, "sha256": sha(apk), "apk": "FinalReview.apk", "apkUrl": f"{release}/FinalReview.apk"})
    inst = DIST / f"FinalReview_{VERSION}_x64-setup.exe"
    portable = DIST / f"FinalReview_{VERSION}_windows_x64.zip"
    if inst.exists():
        m["windows"] = {"version": VERSION, "installer": inst.name, "installerUrl": f"{release}/{inst.name}",
                        "installerSize": inst.stat().st_size, "installerSha256": sha(inst),
                        "portable": portable.name if portable.exists() else "",
                        "portableUrl": f"{release}/{portable.name}" if portable.exists() else "",
                        "portableSize": portable.stat().st_size if portable.exists() else 0,
                        "portableSha256": sha(portable) if portable.exists() else ""}
    text = json.dumps(m, ensure_ascii=False, indent=2) + "\n"
    for p in (DIST / "version.json", ROOT / "version.json"):
        p.write_text(text, encoding="utf-8")
    for p in (DIST / "release_note.txt", ROOT / "release_note.txt"):
        p.write_text(note + "\r\n\r\n" + "\r\n".join("· " + x for x in changelog) + "\r\n", encoding="utf-8")
    print("清单完成")


if __name__ == "__main__":
    action = sys.argv[1] if len(sys.argv) > 1 else "all"
    if action in ("windows", "all"):
        build_windows()
    if action in ("android", "all"):
        build_android()
    if action in ("manifest", "all"):
        write_manifest()
