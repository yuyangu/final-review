import com.xiaobu.finalreview.core.Judge;
import com.xiaobu.finalreview.core.Json;
import com.xiaobu.finalreview.core.MathText;
import com.xiaobu.finalreview.core.Model;
import com.xiaobu.finalreview.core.UpdatePolicy;
import com.xiaobu.finalreview.core.Srs;
import com.xiaobu.finalreview.core.Stats;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * 桌面单测：只用 core 纯函数，不依赖 Android。
 * 运行：javac + java SelfTest（见 run_tests.py）。
 */
public class SelfTest {

    static int passed = 0;
    static int failed = 0;

    static void eq(Object expect, Object actual, String name) {
        boolean ok = expect == null ? actual == null : expect.equals(actual);
        if (ok) {
            passed++;
        } else {
            failed++;
            System.out.println("[FAIL] " + name + "  期望=" + expect + "  实际=" + actual);
        }
    }

    static void ok(boolean cond, String name) {
        if (cond) {
            passed++;
        } else {
            failed++;
            System.out.println("[FAIL] " + name);
        }
    }

    public static void main(String[] args) {
        testJson();
        testJudge();
        testSrs();
        testStats();
        testModel();
        testMathText();
        testUpdatePolicy();

        System.out.println("通过 " + passed + "，失败 " + failed);
        if (failed > 0) {
            System.exit(1);
        }
    }

    // ---------------- LaTeX 子集解析 ----------------

    static void testMathText() {
        eq("(sin 3x)/x", MathText.toPlain("\\frac{\\sin 3x}{x}"), "math 分数与空格加括号");
        eq("FRAC[TEXT(a)|TEXT(b)]", MathText.toDebug("\\frac{a}{b}"), "math 分数结构");
        eq("√(a2-x2)", MathText.toPlain("\\sqrt{a^{2}-x^{2}}"), "math 根号与上标");
        String lim = MathText.toPlain("\\lim_{x\\to 0}f(x)");
        ok(lim.startsWith("lim") && lim.contains("→"), "math lim 与箭头");
        eq("A⊕ B", MathText.toPlain("A\\oplus B"), "math 异或符号");
        eq("\\0", MathText.toPlain("\\0"), "math C 转义原样保留");
        eq("x\u2009dx", MathText.toPlain("x\\,\\mathrm{d}x"), "math 细空格与直立体");
        eq("普通 ABC 100%", MathText.toPlain("普通 ABC 100%"), "math 普通文本不变");
        eq("C\u0305R\u0305", MathText.toPlain("\\overline{CR}"), "math 上划线");
        eq("Q2", MathText.toPlain("Q^{2}"), "math 单层上标");
        eq("∫01x2\u2009dx", MathText.toPlain("\\int_{0}^{1}x^{2}\\,\\mathrm{d}x"), "math 积分上下限");
        eq("e-x", MathText.toPlain("e^{-x}"), "math 负指数");
        eq("TEXT(正确答案：)|FRAC[TEXT(1)|TEXT(3)]",
                MathText.toDebug("正确答案：\\frac{1}{3}"), "math 中文与公式混排");
        // 空串与 null 不抛异常
        eq("", MathText.toPlain(""), "math 空串");
        eq("", MathText.toPlain(null), "math null");
    }

    // ---------------- JSON ----------------

    @SuppressWarnings("unchecked")
    static void testJson() {
        // 注意：反斜杠u写进 Java 字符串/注释会被预处理成中文字符，所以用拼接构造 JSON 的转义
        Map<String, Object> o = (Map<String, Object>) Json.parse(
                "{\"a\":1,\"b\":\"x\\ny" + "\\" + "u4e2d\",\"c\":[true,null,2.5],\"d\":{\"e\":\"\\\"q\\\"\"}}");
        eq(1.0, o.get("a"), "json 数值");
        eq("x\ny中", o.get("b"), "json 转义+unicode");
        List<Object> c = (List<Object>) o.get("c");
        eq(3, c.size(), "json 数组长度");
        eq(Boolean.TRUE, c.get(0), "json 布尔");
        eq(null, c.get(1), "json null");
        eq(2.5, c.get(2), "json 小数");
        Map<String, Object> d = (Map<String, Object>) o.get("d");
        eq("\"q\"", d.get("e"), "json 引号转义");

        // 往返
        String w = Json.write(o);
        Map<String, Object> o2 = (Map<String, Object>) Json.parse(w);
        eq(Json.write(o2), w, "json 往返一致");

        // 非法输入要抛异常
        boolean threw = false;
        try {
            Json.parse("{\"a\":}");
        } catch (IllegalArgumentException e) {
            threw = true;
        }
        ok(threw, "json 非法输入抛异常");
    }

    // ---------------- 判定 ----------------

    static Model.Question choice(String ansText, int ans) {
        Model.Question q = new Model.Question();
        q.type = "choice";
        q.opts.add("甲");
        q.opts.add("乙");
        q.opts.add("丙");
        q.opts.add("丁");
        q.ans = ans;
        q.ansText = ansText;
        return q;
    }

    static void testJudge() {
        Model.Question c = choice(null, 2);
        eq(2, Judge.optionIndex("C", 4), "optionIndex 字母0起");
        eq(0, Judge.optionIndex("1", 4), "optionIndex 数字1起");
        eq(-1, Judge.optionIndex("z", 4), "optionIndex 越界");
        ok(Judge.judge(c, "C"), "choice 大写字母");
        ok(Judge.judge(c, "ｃ"), "choice 全角字母");
        ok(Judge.judge(c, "3"), "choice 数字从1起");
        ok(!Judge.judge(c, "a"), "choice 答错");
        ok(!Judge.judge(c, "e"), "choice 越界字母");
        ok(!Judge.judge(c, ""), "choice 空输入");
        ok(!Judge.judge(c, null), "choice null");

        Model.Question tf = new Model.Question();
        tf.type = "tf";
        tf.ansText = "错";
        ok(Judge.judge(tf, "×"), "tf × 判错");
        ok(Judge.judge(tf, "F"), "tf F");
        ok(Judge.judge(tf, "错误"), "tf 错误");
        ok(!Judge.judge(tf, "对"), "tf 对应判错");
        ok(!Judge.judge(tf, "哈哈"), "tf 非法输入");

        Model.Question fb = new Model.Question();
        fb.type = "blank";
        fb.ansText = "e^x - 1|e^x-1";
        ok(Judge.judge(fb, "E^X-1"), "blank 大小写+去空格");
        ok(Judge.judge(fb, "Ｅ^Ｘ －１"), "blank 全角+全角空格");
        ok(!Judge.judge(fb, "x^2"), "blank 答错");
        ok(!Judge.judge(fb, "  "), "blank 全空格");

        Model.Question sh = new Model.Question();
        sh.type = "short";
        sh.ansText = "要点一\n要点二\n要点三";
        ok(!Judge.judge(sh, "随便写点"), "short 主观题不自动判分");
        eq("要点一\n要点二\n要点三", sh.correctText(), "short 参考答案取 ansText");
    }

    // ---------------- 间隔重现 ----------------

    static void testSrs() {
        long t0 = 1000000000000L;
        eq(t0 + 1 * Srs.DAY_MS, Srs.nextDue(t0, 0), "srs 首错隔1天");
        eq(t0 + 2 * Srs.DAY_MS, Srs.nextDue(t0, 1), "srs 对1次隔2天");
        eq(t0 + 4 * Srs.DAY_MS, Srs.nextDue(t0, 2), "srs 对2次隔4天");
        eq(t0 + 7 * Srs.DAY_MS, Srs.nextDue(t0, 3), "srs 对3次隔7天");
        eq(t0 + 15 * Srs.DAY_MS, Srs.nextDue(t0, 99), "srs 封顶15天");
        ok(Srs.isDue(t0 + 1 * Srs.DAY_MS, t0 + 2 * Srs.DAY_MS), "srs 到期");
        ok(!Srs.isDue(t0 + 2 * Srs.DAY_MS, t0 + 1 * Srs.DAY_MS), "srs 未到期");
        ok(Srs.promotedAfterCorrect(2), "srs 连对3次毕业");
        ok(!Srs.promotedAfterCorrect(1), "srs 连对2次未毕业");
    }

    // ---------------- 统计与倒计时 ----------------

    static void testStats() {
        long now = Stats.parseDate("2026-12-01") + 10 * 60 * 60 * 1000; // 12-01 上午10点
        eq(1, Stats.daysUntil("2026-12-02", now), "倒计时 明天=1");
        eq(14, Stats.daysUntil("2026-12-15", now), "倒计时 半月");
        eq(0, Stats.daysUntil("2026-12-01", now), "倒计时 当天=0");
        eq(0, Stats.daysUntil("2026-11-01", now), "倒计时 已过=0");
        eq(0, Stats.daysUntil("垃圾输入", now), "倒计时 非法=0");

        // compute 汇总
        String bank = "{\"subjects\":[{\"id\":\"m\",\"name\":\"高数\",\"exam\":\"2099-01-01\",\"color\":\"#111111\"}],"
                + "\"chapters\":[{\"id\":\"m1\",\"subject\":\"m\",\"name\":\"极限\","
                + "\"points\":[{\"id\":\"p1\",\"title\":\"a\"},{\"id\":\"p2\",\"title\":\"b\"}],"
                + "\"formulas\":[{\"id\":\"f1\",\"name\":\"g\"}]}],"
                + "\"questions\":[{\"id\":\"q1\",\"ch\":\"m1\",\"type\":\"choice\",\"stem\":\"?\","
                + "\"opts\":[\"a\",\"b\"],\"ans\":0}]}";
        List<Model.Subject> subjects = Model.loadBank(bank);
        Set<String> mastered = new HashSet<String>();
        mastered.add("p1");
        Set<String> remembered = new HashSet<String>();
        remembered.add("f1");
        Map<String, int[]> answered = new HashMap<String, int[]>();
        answered.put("q1", new int[]{1, 2}); // 答错居多
        Map<String, Boolean> wrongDue = new HashMap<String, Boolean>();
        wrongDue.put("q1", Boolean.TRUE);

        List<Stats.SubjectStat> stats = Stats.compute(subjects, mastered, remembered, answered, wrongDue);
        eq(1, stats.size(), "stats 单科");
        Stats.SubjectStat st = stats.get(0);
        eq(2, st.pointsTotal, "stats 知识点总数");
        eq(1, st.pointsMastered, "stats 已掌握");
        eq(50, st.masteredPct(), "stats 掌握率");
        eq(1, st.formulasTotal, "stats 公式总数");
        eq(1, st.formulasRemembered, "stats 公式已记");
        eq(1, st.qTotal, "stats 题目总数");
        eq(1, st.answered, "stats 已答题数");
        eq(0, st.correctDistinct, "stats 答错不通过");
        eq(1, st.wrongActive, "stats 错题在册");
        eq(1, st.wrongDue, "stats 错题到期");
        ok(st.daysLeft > 0, "stats 远期倒计时>0");
    }

    // ---------------- 更新判定 ----------------

    static void testUpdatePolicy() {
        ok(UpdatePolicy.isNewer(100, 99), "update 远端更新");
        ok(!UpdatePolicy.isNewer(100, 100), "update 同版本不提示");
        ok(!UpdatePolicy.isNewer(99, 100), "update 远端更旧不提示");
        ok(!UpdatePolicy.isNewer(0, 0), "update 缺 code 不提示");
        ok(UpdatePolicy.shouldUpdate(100, "", 99, ""), "update code 优先");
        ok(UpdatePolicy.shouldUpdate(0, "1.2.0", 0, "1.1.9"), "update 名字兜底");
        ok(!UpdatePolicy.shouldUpdate(0, "1.1.0", 0, "1.1.0"), "update 同名不提示");
        eq(0, UpdatePolicy.compareNames("1.1.0", "1.1.0"), "update 名字相等");
        ok(UpdatePolicy.compareNames("1.10.0", "1.9.9") > 0, "update 数字段按数值比");
        ok(UpdatePolicy.compareNames("1.1.20261203.1243", "1.1.20261203.1242") > 0,
                "update 时间戳版本比较");
    }

    // ---------------- 模型 ----------------

    static void testModel() {
        String bank = "{\"subjects\":[{\"id\":\"m\",\"name\":\"高数1\",\"exam\":\"2026-12-12\",\"color\":\"#4F8EF7\"},"
                + "{\"id\":\"d\",\"name\":\"数电\",\"exam\":\"2026-12-14\",\"color\":\"#7BE38B\"}],"
                + "\"chapters\":[{\"id\":\"m1\",\"subject\":\"m\",\"name\":\"极限\",\"points\":[]},"
                + "{\"id\":\"d1\",\"subject\":\"d\",\"name\":\"数制\",\"points\":[]}],"
                + "\"questions\":[{\"id\":\"q1\",\"ch\":\"m1\",\"type\":\"blank\",\"stem\":\"?\",\"ansText\":\"x\"},"
                + "{\"id\":\"q2\",\"ch\":\"d1\",\"type\":\"tf\",\"stem\":\"?\",\"ansText\":\"对\"}]}";
        List<Model.Subject> subjects = Model.loadBank(bank);
        eq(2, subjects.size(), "model 科目数");
        Model.Subject m = Model.subject(subjects, "m");
        eq("高数1", m.name, "model 科目名");
        eq(1, m.chapters.size(), "model 章节归属");
        eq("极限", m.chapters.get(0).name, "model 章节名");
        eq(1, m.questions.size(), "model 题目归属科目");
        eq(2026, Integer.parseInt(m.examDate.substring(0, 4)), "model 考试日期");
        Model.Question q = Model.question(subjects, "q2");
        eq("对", q.correctText(), "model 判断题正确文本");
        eq(0, Model.questionsOf(m, "d1").size(), "model 章节过滤");
    }
}
