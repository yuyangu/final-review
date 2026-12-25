#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""真机 UI 驱动小工具：按文本找控件中心点再点击，避免硬编码坐标。

用法：
  python test/ui_drive.py dump                     # 打印当前屏幕全部文本
  python test/ui_drive.py tap 刷题                 # 点击第一个含该文本的控件
  python test/ui_drive.py tap "3. 进入 高数" -n 1   # 点击第 2 个匹配项
  python test/ui_drive.py swipe 1900 700           # 从 y1 滑到 y2
  python test/ui_drive.py shot fr_xx               # 截图保存 shots/fr_xx.png
"""
import io
import os
import re
import subprocess
import sys
import time

ADB = os.environ.get("ADB_PATH", r"C:\Program Files\adb\adb.exe")
PKG = "com.xiaobu.finalreview"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def sh(*args):
    return subprocess.run([ADB] + list(args), capture_output=True)


def dump_xml():
    sh("shell", "uiautomator", "dump", "/data/local/tmp/ui_drive.xml")
    time.sleep(0.6)
    r = subprocess.run([ADB, "shell", "cat", "/data/local/tmp/ui_drive.xml"],
                       capture_output=True)
    return r.stdout.decode("utf-8", "replace")


def nodes(xml):
    out = []
    for m in re.finditer(r'<node[^>]*text="([^"]*)"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml):
        t = m.group(1)
        x1, y1, x2, y2 = map(int, m.groups()[1:])
        out.append((t, (x1 + x2) // 2, (y1 + y2) // 2))
    return out


def main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else "dump"
    if cmd == "dump":
        xml = dump_xml()
        for t, cx, cy in nodes(xml):
            if t:
                print("%4d,%4d  %s" % (cx, cy, t))
    elif cmd == "tap":
        needle = sys.argv[2]
        idx = int(sys.argv[4]) if len(sys.argv) > 4 and sys.argv[3] == "-n" else 0
        xml = dump_xml()
        hits = [(t, cx, cy) for t, cx, cy in nodes(xml) if needle in t and t]
        if not hits:
            print("NOT FOUND: %s" % needle)
            sys.exit(1)
        t, cx, cy = hits[min(idx, len(hits) - 1)]
        print("tap %d,%d  %s" % (cx, cy, t))
        sh("shell", "input", "tap", str(cx), str(cy))
        time.sleep(1)
    elif cmd == "swipe":
        sh("shell", "input", "swipe", "540", sys.argv[2], "540", sys.argv[3], "350")
        time.sleep(1)
    elif cmd == "shot":
        name = sys.argv[2]
        sh("shell", "screencap", "-p", "/sdcard/%s.png" % name)
        sh("pull", "/sdcard/%s.png" % name, os.path.join(ROOT, "shots", "%s.png" % name))
        print("saved shots/%s.png" % name)
    elif cmd == "restart":
        sh("shell", "am", "force-stop", PKG)
        sh("shell", "am", "start", "-n", PKG + "/.MainActivity")
        time.sleep(2)
    else:
        print(__doc__)


if __name__ == "__main__":
    main()
