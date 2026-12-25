package com.xiaobu.finalreview.core;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * 题库数据模型（纯 Java）：科目 → 章节 → {知识点, 公式卡} + 题目。
 * 题库 JSON 结构见 assets/bank.json。
 */
public final class Model {

    private Model() {
    }

    public static class Subject {
        public String id;
        public String name;
        public String examDate; // YYYY-MM-DD
        public String color;    // #RRGGBB
        public final List<Chapter> chapters = new ArrayList<Chapter>();
        public final List<Question> questions = new ArrayList<Question>();
    }

    public static class Chapter {
        public String id;
        public String subjectId;
        public String name;
        public final List<Point> points = new ArrayList<Point>();
        public final List<Formula> formulas = new ArrayList<Formula>();
    }

    public static class Point {
        public String id;
        public String title;
        public String body;
    }

    public static class Formula {
        public String id;
        public String name;
        public String body;
    }

    public static class Question {
        public String id;
        public String subjectId;
        public String chapterId;
        /** choice / tf / blank / short（简答自评） */
        public String type;
        public String stem;
        public final List<String> opts = new ArrayList<String>();
        /** choice：正确选项下标（0 起） */
        public int ans = -1;
        /** tf：\"对\"/\"错\"；blank：正确答案，多答案用 | 分隔 */
        public String ansText;
        public String exp;

        public String correctText() {
            if ("choice".equals(type)) {
                return opts.get(ans);
            }
            return ansText;
        }
    }

    // ---------------- 加载 ----------------

    @SuppressWarnings("unchecked")
    public static List<Subject> loadBank(String json) {
        Map<String, Object> root = (Map<String, Object>) Json.parse(json);
        List<Subject> subjects = new ArrayList<Subject>();
        Map<String, Chapter> chapterById = new LinkedHashMap<String, Chapter>();

        List<Object> subs = (List<Object>) root.get("subjects");
        for (Object o : subs) {
            Map<String, Object> m = (Map<String, Object>) o;
            Subject s = new Subject();
            s.id = (String) m.get("id");
            s.name = (String) m.get("name");
            s.examDate = str(m.get("exam"));
            s.color = str(m.get("color"));
            subjects.add(s);
        }

        List<Object> chapters = (List<Object>) root.get("chapters");
        for (Object o : chapters) {
            Map<String, Object> m = (Map<String, Object>) o;
            Chapter c = new Chapter();
            c.id = (String) m.get("id");
            c.subjectId = (String) m.get("subject");
            c.name = (String) m.get("name");
            List<Object> pts = (List<Object>) m.get("points");
            if (pts != null) {
                for (Object p : pts) {
                    Map<String, Object> pm = (Map<String, Object>) p;
                    Point pt = new Point();
                    pt.id = (String) pm.get("id");
                    pt.title = (String) pm.get("title");
                    pt.body = str(pm.get("body"));
                    c.points.add(pt);
                }
            }
            List<Object> fs = (List<Object>) m.get("formulas");
            if (fs != null) {
                for (Object p : fs) {
                    Map<String, Object> pm = (Map<String, Object>) p;
                    Formula f = new Formula();
                    f.id = (String) pm.get("id");
                    f.name = (String) pm.get("name");
                    f.body = str(pm.get("body"));
                    c.formulas.add(f);
                }
            }
            chapterById.put(c.id, c);
        }

        List<Object> qs = (List<Object>) root.get("questions");
        for (Object o : qs) {
            Map<String, Object> m = (Map<String, Object>) o;
            Question q = new Question();
            q.id = (String) m.get("id");
            q.chapterId = (String) m.get("ch");
            q.type = (String) m.get("type");
            q.stem = (String) m.get("stem");
            q.exp = str(m.get("exp"));
            List<Object> opts = (List<Object>) m.get("opts");
            if (opts != null) {
                for (Object t : opts) {
                    q.opts.add((String) t);
                }
            }
            Object ans = m.get("ans");
            if (ans instanceof Double) {
                q.ans = (int) Math.round((Double) ans);
            }
            q.ansText = str(m.get("ansText"));
            Chapter c = chapterById.get(q.chapterId);
            if (c != null) {
                q.subjectId = c.subjectId;
                for (Subject s : subjects) {
                    if (s.id.equals(c.subjectId)) {
                        s.questions.add(q);
                        break;
                    }
                }
                c.points.size(); // no-op，保持结构清晰
            }
        }

        // 把章节挂到科目下（保持 JSON 顺序）
        for (Chapter c : chapterById.values()) {
            for (Subject s : subjects) {
                if (s.id.equals(c.subjectId)) {
                    s.chapters.add(c);
                    break;
                }
            }
        }
        return subjects;
    }

    private static String str(Object o) {
        return o == null ? "" : (String) o;
    }

    // ---------------- 查询 ----------------

    public static Subject subject(List<Subject> bank, String id) {
        for (Subject s : bank) {
            if (s.id.equals(id)) {
                return s;
            }
        }
        return null;
    }

    public static Question question(List<Subject> bank, String qid) {
        for (Subject s : bank) {
            for (Question q : s.questions) {
                if (q.id.equals(qid)) {
                    return q;
                }
            }
        }
        return null;
    }

    /** 某科目某章的题目列表 */
    public static List<Question> questionsOf(Subject s, String chapterId) {
        List<Question> out = new ArrayList<Question>();
        for (Question q : s.questions) {
            if (q.chapterId.equals(chapterId)) {
                out.add(q);
            }
        }
        return out;
    }

    /** 科目全部题目 */
    public static List<Question> questionsOf(Subject s) {
        return new ArrayList<Question>(s.questions);
    }
}
