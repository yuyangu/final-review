package com.xiaobu.finalreview;

import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.os.Build;

import com.xiaobu.finalreview.core.Json;
import com.xiaobu.finalreview.core.UpdatePolicy;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.Map;

/**
 * 检查更新通道：公开仓库 yuyangu/final-review。
 * 清单：dist/version.json（raw.githubusercontent，无 Token 也能读）
 * 安装包：dist/version.json 里的 apkUrl（指向 Release 资产）
 */
public final class UpdateChecker {

    public static final String OWNER = "yuyangu";
    public static final String REPO = "final-review";
    public static final String BRANCH = "main";

    private static final int TIMEOUT = 15000;

    private UpdateChecker() {
    }

    public static class Info {
        public int versionCode;
        public String versionName = "";
        public String apkUrl = "";
        public long size;
        public String sha256 = "";
        public String note = "";
    }

    public static int currentCode(Context c) {
        try {
            PackageInfo pi = c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
            if (Build.VERSION.SDK_INT >= 28) {
                return (int) pi.getLongVersionCode();
            }
            return pi.versionCode;
        } catch (Exception e) {
            return 0;
        }
    }

    /** 是否需要更新（规则在 core.UpdatePolicy，可单测）。 */
    public static boolean needsUpdate(Info info, Context c) {
        return UpdatePolicy.shouldUpdate(info.versionCode, info.versionName,
                currentCode(c), currentName(c));
    }

    public static String currentName(Context c) {
        try {
            PackageInfo pi = c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
            return pi.versionName == null ? "" : pi.versionName;
        } catch (Exception e) {
            return "";
        }
    }

    /**
     * 拉取远端版本清单。
     * 优先 contents API（实时，raw.githubusercontent 有 CDN 缓存会滞后几分钟）；
     * API 不可用（如未登录限流 403）时回退 raw.githubusercontent。
     */
    @SuppressWarnings("unchecked")
    public static Info fetch() throws IOException {
        String api = "https://api.github.com/repos/" + OWNER + "/" + REPO
                + "/contents/dist/version.json?ref=" + BRANCH;
        String text;
        try {
            text = httpGetText(api, true);
        } catch (IOException first) {
            String raw = "https://raw.githubusercontent.com/" + OWNER + "/" + REPO + "/"
                    + BRANCH + "/dist/version.json?t=" + System.currentTimeMillis();
            text = httpGetText(raw, false);
        }
        Info info = new Info();
        Map<String, Object> root = (Map<String, Object>) Json.parse(text);
        info.versionCode = root.get("versionCode") == null ? 0
                : (int) Math.round((Double) root.get("versionCode"));
        info.versionName = str(root.get("versionName"));
        info.apkUrl = str(root.get("apkUrl"));
        info.size = root.get("size") == null ? 0 : (long) (double) (Double) root.get("size");
        info.sha256 = str(root.get("sha256"));
        info.note = str(root.get("note"));
        return info;
    }

    private static String str(Object o) {
        return o == null ? "" : String.valueOf(o);
    }

    private static String httpGetText(String url, boolean viaApi) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        try {
            c.setConnectTimeout(TIMEOUT);
            c.setReadTimeout(TIMEOUT);
            c.setInstanceFollowRedirects(true);
            c.setRequestProperty("Cache-Control", "no-cache");
            c.setRequestProperty("User-Agent", "FinalReview-update");
            if (viaApi) {
                c.setRequestProperty("Accept", "application/vnd.github.raw");
                c.setRequestProperty("X-GitHub-Api-Version", "2022-11-28");
            }
            int code = c.getResponseCode();
            if (code != 200) {
                throw new IOException("HTTP " + code + " " + c.getResponseMessage());
            }
            return readAll(c.getInputStream()).toString("UTF-8");
        } finally {
            c.disconnect();
        }
    }

    private static ByteArrayOutputStream readAll(InputStream in) throws IOException {
        ByteArrayOutputStream bo = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int r;
        while ((r = in.read(buf)) > 0) {
            bo.write(buf, 0, r);
        }
        in.close();
        return bo;
    }

    public interface Progress {
        void onProgress(long done, long total);
    }

    public interface CancelCheck {
        boolean cancelled();
    }

    /** 下载 APK 到指定文件；支持进度与取消。 */
    public static void download(String url, File out, long knownSize,
                                Progress cb, CancelCheck check) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        try {
            c.setConnectTimeout(TIMEOUT);
            c.setReadTimeout(30000);
            c.setInstanceFollowRedirects(true);
            c.setRequestProperty("User-Agent", "FinalReview-update");
            int code = c.getResponseCode();
            if (code / 100 != 2) {
                throw new IOException("HTTP " + code + " " + c.getResponseMessage());
            }
            long total = c.getContentLengthLong();
            if (total <= 0) {
                total = knownSize;
            }
            InputStream in = c.getInputStream();
            FileOutputStream fo = new FileOutputStream(out);
            long done = 0;
            byte[] buf = new byte[16384];
            int r;
            try {
                while ((r = in.read(buf)) > 0) {
                    if (check != null && check.cancelled()) {
                        throw new IOException("已取消");
                    }
                    fo.write(buf, 0, r);
                    done += r;
                    if (cb != null) {
                        cb.onProgress(done, total);
                    }
                }
            } finally {
                try {
                    fo.close();
                } catch (Exception ignored) {
                }
                try {
                    in.close();
                } catch (Exception ignored) {
                }
            }
        } finally {
            c.disconnect();
        }
    }

    /** 拉起系统安装器。 */
    public static void install(Context ctx, File apk) {
        Intent i = new Intent(Intent.ACTION_VIEW);
        i.setDataAndType(ApkProvider.uriOf(apk.getName()),
                "application/vnd.android.package-archive");
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
        ctx.startActivity(i);
    }
}
