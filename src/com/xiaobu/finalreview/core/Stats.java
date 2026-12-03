package com.xiaobu.finalreview.core;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * 进度统计与倒计时（纯函数）。
 * 输入题库 + 本地学习状态，输出每个科目的统计快照，供首页渲染。
 */
public final class Stats {

    private Stats() {
    }

    /** 单科统计快照 */
    public static class SubjectStat {
        public String id;
        public String name;
        public String color;
        public int daysLeft;         // 距考试天数（已过期=0）
        public int pointsTotal;
        public int pointsMastered;
        public int formulasTotal;
        public int formulasRemembered;
        public int qTotal;
        public int answered;         // 答过的人数（按题去重：答过的题数）
        public int correctDistinct;  // 最近作答正确且再未答错的题数
        public int wrongActive;      // 错题本中未掌握的题数
        public int wrongDue;         // 未掌握且已到期需要重练的题数

        public int masteredPct() {
            return pointsTotal == 0 ? 0 : pointsMastered * 100 / pointsTotal;
        }

        public int accuracyPct() {
            return answered == 0 ? 0 : correctDistinct * 100 / answered;
        }
    }

    /**
     * 解析 YYYY-MM-DD 为本地时区当日零点的毫秒值；非法返回 Long.MIN_VALUE。
     */
    public static long parseDate(String yyyyMmDd) {
        if (yyyyMmDd == null || yyyyMmDd.length() != 10 || yyyyMmDd.charAt(4) != '-'
                || yyyyMmDd.charAt(7) != '-') {
            return Long.MIN_VALUE;
        }
        try {
            int y = Integer.parseInt(yyyyMmDd.substring(0, 4));
            int m = Integer.parseInt(yyyyMmDd.substring(5, 7));
            int d = Integer.parseInt(yyyyMmDd.substring(8, 10));
            if (m < 1 || m > 12 || d < 1 || d > 31) {
                return Long.MIN_VALUE;
            }
            return new java.util.GregorianCalendar(y, m - 1, d, 0, 0, 0).getTimeInMillis();
        } catch (NumberFormatException e) {
            return Long.MIN_VALUE;
        }
    }

    /**
     * 距考试还有几天（自然日，向上取整）：今天 13:00 看 12-15 的考试 → 2 天后（14、15 两个整天）。
     * 已过期或非法返回 0。
     */
    public static int daysUntil(String yyyyMmDd, long now) {
        long exam = parseDate(yyyyMmDd);
        if (exam == Long.MIN_VALUE) {
            return 0;
        }
        long diff = exam - now;
        if (diff <= 0) {
            return 0; // 考试当天或已过期
        }
        return (int) ((diff + DAY_MS - 1) / DAY_MS);
    }

    private static final long DAY_MS = 24L * 60 * 60 * 1000;

    /**
     * 汇总三科统计。
     *
     * @param bank            题库
     * @param masteredPoints  已掌握知识点 id 集合
     * @param rememberedCards 已记住公式卡 id 集合（记忆次数>0）
     * @param answeredMap     qid → int[]{答对次数, 答错次数}
     * @param wrongDueMap     qid → 该错题是否到期需重练（仅未掌握错题）
     */
    public static List<SubjectStat> compute(List<Model.Subject> bank,
                                            Set<String> masteredPoints,
                                            Set<String> rememberedCards,
                                            Map<String, int[]> answeredMap,
                                            Map<String, Boolean> wrongDueMap) {
        List<SubjectStat> out = new ArrayList<SubjectStat>();
        for (Model.Subject s : bank) {
            SubjectStat st = new SubjectStat();
            st.id = s.id;
            st.name = s.name;
            st.color = s.color;
            st.daysLeft = daysUntil(s.examDate, System.currentTimeMillis());

            for (Model.Chapter c : s.chapters) {
                st.pointsTotal += c.points.size();
                st.formulasTotal += c.formulas.size();
                for (Model.Point p : c.points) {
                    if (masteredPoints.contains(p.id)) {
                        st.pointsMastered++;
                    }
                }
                for (Model.Formula f : c.formulas) {
                    if (rememberedCards.contains(f.id)) {
                        st.formulasRemembered++;
                    }
                }
            }
            st.qTotal = s.questions.size();
            for (Model.Question q : s.questions) {
                int[] ab = answeredMap.get(q.id);
                if (ab != null && (ab[0] > 0 || ab[1] > 0)) {
                    st.answered++;
                    // 答对次数 > 答错次数 视为已通过该题
                    if (ab[0] > ab[1]) {
                        st.correctDistinct++;
                    }
                }
                Boolean due = wrongDueMap.get(q.id);
                if (due != null) {
                    st.wrongActive++;
                    if (due.booleanValue()) {
                        st.wrongDue++;
                    }
                }
            }
            out.add(st);
        }
        return out;
    }
}
