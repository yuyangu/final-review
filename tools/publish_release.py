#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
期末冲刺 FinalReview · GitHub 发布脚本

流程：改代码 → PYTHONIOENCODING=utf-8 python build.py → 本脚本
做四件事：
  1. 仓库不存在则创建（public）：yuyangu/final-review
  2. git init / commit / push（main）
  3. 打标签 v<versionName> 并推送
  4. 创建 Release（正文见 release_note.txt）并上传 dist/FinalReview.apk

凭据：从 Windows 凭据管理器（wincred）取 github.com 的 PAT，不打印、不落盘。
"""
import json
import mimetypes
import os
import subprocess
import sys
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OWNER, REPO = "yuyangu", "final-review"
API = "https://api.github.com"
UPLOAD = "https://uploads.github.com"


def run(cmd, cwd=ROOT, check=True):
    p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True,
                       encoding="utf-8", errors="replace")
    if check and p.returncode != 0:
        print(p.stdout)
        print(p.stderr)
        sys.exit("命令失败：%s" % " ".join(cmd))
    return p


def get_token():
    p = subprocess.run(
        ["git", "credential", "fill"],
        input="protocol=https\nhost=github.com\n\n",
        capture_output=True, text=True)
    for line in p.stdout.splitlines():
        if line.startswith("password="):
            return line[len("password="):].strip()
    sys.exit("取不到 GitHub 凭据：先手工 git push 一次让凭据管理器存好 PAT")


def api(token, method, url, payload=None, raw=None, content_type=None):
    hdrs = {
        "Authorization": "token " + token,
        "Accept": "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "final-review-release",
    }
    data = None
    if payload is not None:
        data = json.dumps(payload).encode("utf-8")
        hdrs["Content-Type"] = "application/json"
    elif raw is not None:
        data = raw
        hdrs["Content-Type"] = content_type or "application/octet-stream"
    req = urllib.request.Request(url, data=data, method=method, headers=hdrs)
    try:
        with urllib.request.urlopen(req) as r:
            body = r.read()
            ctype = r.headers.get("Content-Type", "")
            return r.status, (json.loads(body) if body and ctype.startswith("application/json") else body)
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")


def ensure_repo(token):
    st, body = api(token, "GET", "%s/repos/%s/%s" % (API, OWNER, REPO))
    if st == 200:
        print("仓库已存在：%s/%s" % (OWNER, REPO))
        return
    st, body = api(token, "POST", "%s/user/repos" % API, payload={
        "name": REPO,
        "private": False,
        "description": "期末冲刺 FinalReview：高数1/数字电路/程序设计(C) 期末复习 App（Android，离线）",
        "has_issues": True,
        "has_wiki": False,
    })
    if st not in (200, 201):
        sys.exit("创建仓库失败：HTTP %s %s" % (st, body))
    print("已创建公开仓库：%s/%s" % (OWNER, REPO))


IGNORE_DIRS = {".git", "build", "shots", "__pycache__", "dist_tmp"}
IGNORE_EXT = {".apk", ".idsig", ".pyc", ".keystore"}


def _walk_files():
    """收集要上传的源码文件（相对路径），跳过构建产物/密钥/截图。"""
    out = []
    for base, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in IGNORE_DIRS]
        for name in files:
            ext = os.path.splitext(name)[1].lower()
            if ext in IGNORE_EXT or name.startswith("ui_dump"):
                continue
            full = os.path.join(base, name)
            rel = os.path.relpath(full, ROOT).replace("\\", "/")
            out.append(rel)
    return sorted(out)


def api_push(token, tag, message):
    """用 Git Data API 把工作区源码推成一次提交（不依赖 github.com:443）。

    校园网常封 github.com:443，但 api.github.com 可用，因此走 API 而非 git push。
    """
    st, ref = api(token, "GET", "%s/repos/%s/%s/git/ref/heads/main" % (API, OWNER, REPO))
    if st != 200:
        sys.exit("读取远端 main 失败：HTTP %s %s" % (st, ref))
    base_commit = ref["object"]["sha"]
    st, commit = api(token, "GET", "%s/repos/%s/%s/git/commits/%s" % (API, OWNER, REPO, base_commit))
    base_tree = commit["tree"]["sha"] if st == 200 else None

    tree = []
    for rel in _walk_files():
        with open(os.path.join(ROOT, rel), "rb") as f:
            data = f.read()
        st, blob = api(token, "POST", "%s/repos/%s/%s/git/blobs" % (API, OWNER, REPO), payload={
            "content": __import__("base64").b64encode(data).decode("ascii"),
            "encoding": "base64",
        })
        if st not in (200, 201):
            sys.exit("上传 blob 失败 %s：HTTP %s %s" % (rel, st, blob))
        tree.append({"path": rel, "mode": "100644", "type": "blob", "sha": blob["sha"]})

    payload = {"tree": tree}
    if base_tree:
        payload["base_tree"] = base_tree
    st, new_tree = api(token, "POST", "%s/repos/%s/%s/git/trees" % (API, OWNER, REPO), payload=payload)
    if st not in (200, 201):
        sys.exit("创建 tree 失败：HTTP %s %s" % (st, new_tree))

    st, new_commit = api(token, "POST", "%s/repos/%s/%s/git/commits" % (API, OWNER, REPO), payload={
        "message": message,
        "tree": new_tree["sha"],
        "parents": [base_commit],
    })
    if st not in (200, 201):
        sys.exit("创建 commit 失败：HTTP %s %s" % (st, new_commit))

    st, r = api(token, "PATCH", "%s/repos/%s/%s/git/refs/heads/main" % (API, OWNER, REPO),
                payload={"sha": new_commit["sha"], "force": True})
    if st != 200:
        sys.exit("更新 main 失败：HTTP %s %s" % (st, r))
    print("已推送 %d 个文件，commit=%s" % (len(tree), new_commit["sha"][:10]))

    # 标签指向新提交（已存在则强更）
    st, _ = api(token, "POST", "%s/repos/%s/%s/git/refs" % (API, OWNER, REPO),
                payload={"ref": "refs/tags/" + tag, "sha": new_commit["sha"]})
    if st not in (200, 201):
        api(token, "PATCH", "%s/repos/%s/%s/git/refs/tags/%s" % (API, OWNER, REPO, tag),
            payload={"sha": new_commit["sha"], "force": True})
    print("标签 %s 指向 %s" % (tag, new_commit["sha"][:10]))


def read_note():
    path = os.path.join(ROOT, "release_note.txt")
    lines = []
    if os.path.isfile(path):
        for line in open(path, encoding="utf-8"):
            t = line.strip()
            if t and not t.startswith("#"):
                lines.append(t)
    return "\n".join("- " + x for x in lines) if lines else "（无更新说明）"


def create_release(token, tag, name, body, apk_path):
    st, rel = api(token, "GET", "%s/repos/%s/%s/releases/tags/%s" % (API, OWNER, REPO, tag))
    if st != 200:
        st, rel = api(token, "POST", "%s/repos/%s/%s/releases" % (API, OWNER, REPO), payload={
            "tag_name": tag,
            "name": name,
            "body": body,
            "draft": False,
            "prerelease": False,
        })
        if st not in (200, 201):
            sys.exit("创建 Release 失败：HTTP %s %s" % (st, rel))
        print("Release 已创建：%s" % rel.get("html_url"))
    else:
        print("Release 已存在，复用：%s" % rel.get("html_url"))

    rid = rel["id"]
    asset_name = os.path.basename(apk_path)
    # 同名旧资产先删
    st, assets = api(token, "GET", "%s/repos/%s/%s/releases/%s/assets" % (API, OWNER, REPO, rid))
    if st == 200 and isinstance(assets, list):
        for a in assets:
            if a.get("name") == asset_name:
                api(token, "DELETE", "%s/repos/%s/%s/releases/assets/%s"
                    % (API, OWNER, REPO, a["id"]))
                print("已删除同名旧资产 %s" % asset_name)

    ctype = mimetypes.guess_type(apk_path)[0] or "application/octet-stream"
    with open(apk_path, "rb") as f:
        data = f.read()
    st, body = api(token, "POST",
                   "%s/repos/%s/%s/releases/%s/assets?name=%s"
                   % (UPLOAD, OWNER, REPO, rid, asset_name),
                   raw=data, content_type=ctype)
    if st not in (200, 201):
        sys.exit("上传资产失败：HTTP %s %s" % (st, body))
    print("资产已上传：%s（%d 字节）" % (body.get("browser_download_url"), body.get("size")))


def main():
    token = get_token()
    ver = json.load(open(os.path.join(ROOT, "version.json"), encoding="utf-8"))
    name = ver["versionName"]
    tag = "v" + name
    apk = os.path.join(ROOT, "dist", "FinalReview.apk")
    if not os.path.isfile(apk):
        sys.exit("缺少 dist/FinalReview.apk，先运行 python build.py")

    ensure_repo(token)
    api_push(token, tag, "FinalReview " + tag)
    create_release(token, tag, "期末冲刺 " + name, read_note(), apk)
    print("\n[OK] 发布完成：https://github.com/%s/%s/releases/tag/%s" % (OWNER, REPO, tag))


if __name__ == "__main__":
    main()
