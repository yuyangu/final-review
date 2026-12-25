package com.xiaobu.finalreview.core;

/**
 * 更新判定规则（纯函数）。
 * 主判据是 versionCode（构建时间戳），versionName 仅在清单缺 versionCode 时兜底。
 */
public final class UpdatePolicy {

    private UpdatePolicy() {
    }

    /** 远端 versionCode 是否比当前新（0 或负数视为无效清单）。 */
    public static boolean isNewer(int remoteCode, int currentCode) {
        return remoteCode > 0 && remoteCode > currentCode;
    }

    /**
     * 版本名比较：按「.」分段，能转数字的按数值比，不能转的按字符串比。
     * 返回 >0 表示 a 比 b 新，<0 表示更旧，0 相等。
     */
    public static int compareNames(String a, String b) {
        if (a == null || a.trim().length() == 0) {
            return b == null || b.trim().length() == 0 ? 0 : -1;
        }
        if (b == null || b.trim().length() == 0) {
            return 1;
        }
        String[] pa = a.trim().split("\\.");
        String[] pb = b.trim().split("\\.");
        int n = Math.max(pa.length, pb.length);
        for (int i = 0; i < n; i++) {
            String x = i < pa.length ? pa[i] : "0";
            String y = i < pb.length ? pb[i] : "0";
            int c = comparePart(x, y);
            if (c != 0) {
                return c;
            }
        }
        return 0;
    }

    private static int comparePart(String x, String y) {
        Long nx = parseLong(x);
        Long ny = parseLong(y);
        if (nx != null && ny != null) {
            return Long.compare(nx, ny);
        }
        return x.compareTo(y);
    }

    private static Long parseLong(String s) {
        try {
            return Long.parseLong(s);
        } catch (NumberFormatException e) {
            return null;
        }
    }

    /** 是否需要提示更新：优先 versionCode，缺失时用版本名兜底。 */
    public static boolean shouldUpdate(int remoteCode, String remoteName,
                                       int currentCode, String currentName) {
        if (isNewer(remoteCode, currentCode)) {
            return true;
        }
        if (remoteCode <= 0) {
            return compareNames(remoteName, currentName) > 0;
        }
        return false;
    }
}
