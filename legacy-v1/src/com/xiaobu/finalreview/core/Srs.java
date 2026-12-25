package com.xiaobu.finalreview.core;

/**
 * 错题间隔重现调度（纯函数）。
 * 连续答对次数 streak 越高，下次重现间隔越长：1 → 2 → 4 → 7 → 15 天。
 * streak >= 3 视为可「毕业」（自动标记已掌握）。
 */
public final class Srs {

    private Srs() {
    }

    /** 每级间隔（天） */
    public static final int[] INTERVAL_DAYS = {1, 2, 4, 7, 15};

    public static final int GRADUATE_STREAK = 3;

    public static final long DAY_MS = 24L * 60 * 60 * 1000;

    /** 下次重现时间：lastWrongAt 为最近一次答错的时间戳；streak 为之后连续答对次数。 */
    public static long nextDue(long lastWrongAt, int streak) {
        int i = Math.max(0, Math.min(streak, INTERVAL_DAYS.length - 1));
        return lastWrongAt + INTERVAL_DAYS[i] * DAY_MS;
    }

    /** 是否到期（该重练了） */
    public static boolean isDue(long dueAt, long now) {
        return now >= dueAt;
    }

    /** 答对后 streak 递增；达到毕业线返回 true。 */
    public static boolean promotedAfterCorrect(int streakBefore) {
        return streakBefore + 1 >= GRADUATE_STREAK;
    }
}
