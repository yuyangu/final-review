package com.xiaobu.finalreview;

import android.content.Context;

import com.xiaobu.finalreview.core.Json;
import com.xiaobu.finalreview.core.Model;
import com.xiaobu.finalreview.core.Srs;
import com.xiaobu.finalreview.core.Stats;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * 本地状态存储：题库（assets 随包分发）+ 进度/错题（内部存储 JSON 持久化，无服务器）。
 * 全部改动即时落盘，崩溃也不丢。
 */
public class Store {

    private final Context ctx;
    private final List<Model.Subject> bank = new ArrayList<Model.Subject>();

    /** 已掌握知识点 id */
    private final Set<String> mastered = new HashSet<String>();
    /** 公式卡 id → 记住次数（>0 视为已记住） */
    private final Map<String, Integer> cards = new LinkedHashMap<String, Integer>();
    /** 题目 id → [答对次数, 答错次数] */
    private final Map<String, int[]> answered = new LinkedHashMap<String, int[]>();

    /** 错题记录 */
    public static class WrongRec {
        public String qid;
        public int count;
        public int streak;
        public long lastWrongAt;
        public long dueAt;
        public boolean mastered;
    }

    private final Map<String, WrongRec> wrong = new LinkedHashMap<String, WrongRec>();

    /** 用户自定义考试日期（subjectId → YYYY-MM-DD），覆盖题库默认值 */
    private final Map<String, String> examDates = new LinkedHashMap<String, String>();

    public Store(Context c) {
        ctx = c.getApplicationContext();
        loadBank();
        loadProgress();
        loadWrong();
    }

    // ---------------- 加载 ----------------

    private void loadBank() {
        try {
            InputStream in = ctx.getAssets().open("bank.json");
            ByteArrayOutputStream bo = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) {
                bo.write(buf, 0, n);
            }
            in.close();
            bank.addAll(Model.loadBank(new String(bo.toByteArray(), "UTF-8")));
        } catch (Exception e) {
            // 题库损坏时保留空库，UI 可见但无内容
        }
    }

    private static String readText(File f) {
        try {
            FileInputStream in = new FileInputStream(f);
            ByteArrayOutputStream bo = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) {
                bo.write(buf, 0, n);
            }
            in.close();
            return new String(bo.toByteArray(), "UTF-8");
        } catch (Exception e) {
            return null;
        }
    }

    private void writeText(File f, String s) {
        try {
            FileOutputStream out = new FileOutputStream(f);
            out.write(s.getBytes("UTF-8"));
            out.close();
        } catch (Exception ignored) {
        }
    }

    @SuppressWarnings("unchecked")
    private void loadProgress() {
        String s = readText(new File(ctx.getFilesDir(), "progress.json"));
        if (s == null) {
            return;
        }
        try {
            Map<String, Object> root = (Map<String, Object>) Json.parse(s);
            List<Object> ms = (List<Object>) root.get("mastered");
            if (ms != null) {
                for (Object o : ms) {
                    mastered.add(String.valueOf(o));
                }
            }
            Map<String, Object> cs = (Map<String, Object>) root.get("cards");
            if (cs != null) {
                for (Map.Entry<String, Object> e : cs.entrySet()) {
                    cards.put(e.getKey(), (int) Math.round((Double) e.getValue()));
                }
            }
            Map<String, Object> as = (Map<String, Object>) root.get("answered");
            if (as != null) {
                for (Map.Entry<String, Object> e : as.entrySet()) {
                    List<Object> ab = (List<Object>) e.getValue();
                    answered.put(e.getKey(), new int[]{
                            (int) Math.round((Double) ab.get(0)),
                            (int) Math.round((Double) ab.get(1))});
                }
            }
            Map<String, Object> ex = (Map<String, Object>) root.get("exams");
            if (ex != null) {
                for (Map.Entry<String, Object> e : ex.entrySet()) {
                    setExamDate(e.getKey(), String.valueOf(e.getValue()));
                }
            }
        } catch (Exception ignored) {
        }
    }

    @SuppressWarnings("unchecked")
    private void loadWrong() {
        String s = readText(new File(ctx.getFilesDir(), "wrongbook.json"));
        if (s == null) {
            return;
        }
        try {
            Map<String, Object> root = (Map<String, Object>) Json.parse(s);
            for (Map.Entry<String, Object> e : root.entrySet()) {
                Map<String, Object> m = (Map<String, Object>) e.getValue();
                WrongRec r = new WrongRec();
                r.qid = e.getKey();
                r.count = num(m.get("count"));
                r.streak = num(m.get("streak"));
                r.lastWrongAt = (long) (double) numD(m.get("lastWrongAt"));
                r.dueAt = (long) (double) numD(m.get("dueAt"));
                r.mastered = Boolean.TRUE.equals(m.get("mastered"));
                wrong.put(e.getKey(), r);
            }
        } catch (Exception ignored) {
        }
    }

    private static int num(Object o) {
        return o == null ? 0 : (int) Math.round((Double) o);
    }

    private static double numD(Object o) {
        return o == null ? 0.0 : (Double) o;
    }

    // ---------------- 落盘 ----------------

    public void saveProgress() {
        Map<String, Object> root = new LinkedHashMap<String, Object>();
        root.put("mastered", new ArrayList<String>(mastered));
        Map<String, Object> cs = new LinkedHashMap<String, Object>();
        for (Map.Entry<String, Integer> e : cards.entrySet()) {
            cs.put(e.getKey(), (double) e.getValue());
        }
        root.put("cards", cs);
        Map<String, Object> as = new LinkedHashMap<String, Object>();
        for (Map.Entry<String, int[]> e : answered.entrySet()) {
            List<Object> ab = new ArrayList<Object>();
            ab.add((double) e.getValue()[0]);
            ab.add((double) e.getValue()[1]);
            as.put(e.getKey(), ab);
        }
        root.put("answered", as);
        Map<String, Object> ex = new LinkedHashMap<String, Object>();
        for (Map.Entry<String, String> e : examDates.entrySet()) {
            ex.put(e.getKey(), e.getValue());
        }
        root.put("exams", ex);
        writeText(new File(ctx.getFilesDir(), "progress.json"), Json.write(root));
    }

    /** 当前生效的考试日期（自定义优先） */
    public String examDateOf(Model.Subject s) {
        String v = examDates.get(s.id);
        return v != null ? v : s.examDate;
    }

    /** 修改考试日期并落盘 */
    public void setExamDate(String subjectId, String date) {
        examDates.put(subjectId, date);
        Model.Subject s = Model.subject(bank, subjectId);
        if (s != null) {
            s.examDate = date;
        }
        saveProgress();
    }

    public void saveWrong() {
        Map<String, Object> root = new LinkedHashMap<String, Object>();
        for (Map.Entry<String, WrongRec> e : wrong.entrySet()) {
            WrongRec r = e.getValue();
            Map<String, Object> m = new LinkedHashMap<String, Object>();
            m.put("count", (double) r.count);
            m.put("streak", (double) r.streak);
            m.put("lastWrongAt", (double) r.lastWrongAt);
            m.put("dueAt", (double) r.dueAt);
            m.put("mastered", r.mastered);
            root.put(e.getKey(), m);
        }
        writeText(new File(ctx.getFilesDir(), "wrongbook.json"), Json.write(root));
    }

    // ---------------- 访问 ----------------

    public List<Model.Subject> bank() {
        return bank;
    }

    public Set<String> masteredSet() {
        return mastered;
    }

    public Set<String> rememberedSet() {
        Set<String> out = new HashSet<String>();
        for (Map.Entry<String, Integer> e : cards.entrySet()) {
            if (e.getValue() > 0) {
                out.add(e.getKey());
            }
        }
        return out;
    }

    public int cardCount(String id) {
        Integer v = cards.get(id);
        return v == null ? 0 : v;
    }

    public void togglePoint(String id) {
        if (!mastered.remove(id)) {
            mastered.add(id);
        }
        saveProgress();
    }

    /** 公式卡：记住 → 计数+1；忘了 → 清零 */
    public void recordCard(String id, boolean remember) {
        if (remember) {
            cards.put(id, cardCount(id) + 1);
        } else {
            cards.put(id, 0);
        }
        saveProgress();
    }

    public int[] answeredOf(String qid) {
        int[] v = answered.get(qid);
        return v == null ? new int[]{0, 0} : v;
    }

    /** 判分后记录：更新答题统计 + 维护错题本（Srs 调度） */
    public void recordAnswer(Model.Question q, boolean ok, long now) {
        int[] ab = answered.get(q.id);
        if (ab == null) {
            ab = new int[]{0, 0};
            answered.put(q.id, ab);
        }
        if (ok) {
            ab[0]++;
        } else {
            ab[1]++;
        }

        WrongRec r = wrong.get(q.id);
        if (!ok) {
            if (r == null) {
                r = new WrongRec();
                r.qid = q.id;
                wrong.put(q.id, r);
            }
            r.count++;
            r.streak = 0;
            r.lastWrongAt = now;
            r.dueAt = Srs.nextDue(now, 0);
            r.mastered = false;
        } else if (r != null && !r.mastered) {
            r.streak++;
            if (r.streak >= Srs.GRADUATE_STREAK) {
                r.mastered = true;
            }
            long base = r.lastWrongAt > 0 ? r.lastWrongAt : now;
            r.dueAt = Srs.nextDue(base, r.streak);
        }
        saveProgress();
        saveWrong();
    }

    /** 未掌握的错题里，今天该练的 */
    public List<Model.Question> dueWrongQuestions(long now) {
        List<Model.Question> out = new ArrayList<Model.Question>();
        for (Map.Entry<String, WrongRec> e : wrong.entrySet()) {
            WrongRec r = e.getValue();
            if (!r.mastered && Srs.isDue(r.dueAt, now)) {
                Model.Question q = Model.question(bank, e.getKey());
                if (q != null) {
                    out.add(q);
                }
            }
        }
        return out;
    }

    /** 错题本行数据：未掌握的记录 */
    public List<WrongRec> activeWrongRecs() {
        List<WrongRec> out = new ArrayList<WrongRec>();
        for (WrongRec r : wrong.values()) {
            if (!r.mastered) {
                out.add(r);
            }
        }
        return out;
    }

    public WrongRec wrongRec(String qid) {
        return wrong.get(qid);
    }

    public void setWrongMastered(String qid, boolean m) {
        WrongRec r = wrong.get(qid);
        if (r != null) {
            r.mastered = m;
            if (m) {
                r.dueAt = Long.MAX_VALUE / 4;
            }
            saveWrong();
        }
    }

    /** 错题到期表（供统计） */
    public Map<String, Boolean> wrongDueMap(long now) {
        Map<String, Boolean> out = new HashMap<String, Boolean>();
        for (Map.Entry<String, WrongRec> e : wrong.entrySet()) {
            WrongRec r = e.getValue();
            if (!r.mastered) {
                out.put(e.getKey(), Srs.isDue(r.dueAt, now));
            }
        }
        return out;
    }

    /** 科目统计快照 */
    public List<Stats.SubjectStat> stats() {
        return Stats.compute(bank, mastered, rememberedSet(), answered, wrongDueMap(
                System.currentTimeMillis()));
    }

    /** 某科目的所有题目（按章顺序） */
    public List<Model.Question> subjectQuestions(String subjectId) {
        return Model.questionsOf(Model.subject(bank, subjectId));
    }
}
