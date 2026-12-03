package com.xiaobu.finalreview.core;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * 轻量 LaTeX 子集解析器（纯 Java，可桌面单测）。
 * 支持：\frac \dfrac \sqrt ^{\ } _{ } \mathrm \text \overline \lim \int \sum 希腊字母 \to \le \ge \oplus 等常用符号。
 * 产出节点树，交给 Android 层渲染成 Spannable（上下标 + 真分数排版）。
 * 无法识别的反斜杠序列按原样保留（例如 C 语言里的 \0、\n），保证把非数学文本传进来也不会坏。
 */
public final class MathText {

    private MathText() {
    }

    public interface Node {
    }

    public static final class Text implements Node {
        public final String s;

        public Text(String s) {
            this.s = s;
        }
    }

    /** 上标或下标 */
    public static final class Script implements Node {
        public final boolean sup;
        public final List<Node> kids;

        public Script(boolean sup, List<Node> kids) {
            this.sup = sup;
            this.kids = kids;
        }
    }

    public static final class Frac implements Node {
        public final List<Node> num;
        public final List<Node> den;

        public Frac(List<Node> num, List<Node> den) {
            this.num = num;
            this.den = den;
        }
    }

    public static final class Sqrt implements Node {
        public final List<Node> body;

        public Sqrt(List<Node> body) {
            this.body = body;
        }
    }

    private static final Map<String, String> SYM = new LinkedHashMap<String, String>();

    static {
        SYM.put("to", "→");
        SYM.put("rightarrow", "→");
        SYM.put("Rightarrow", "⇒");
        SYM.put("Leftrightarrow", "⇔");
        SYM.put("le", "≤");
        SYM.put("leq", "≤");
        SYM.put("ge", "≥");
        SYM.put("geq", "≥");
        SYM.put("ne", "≠");
        SYM.put("neq", "≠");
        SYM.put("infty", "∞");
        SYM.put("pi", "π");
        SYM.put("alpha", "α");
        SYM.put("beta", "β");
        SYM.put("gamma", "γ");
        SYM.put("delta", "δ");
        SYM.put("Delta", "Δ");
        SYM.put("theta", "θ");
        SYM.put("lambda", "λ");
        SYM.put("mu", "μ");
        SYM.put("sigma", "σ");
        SYM.put("Sigma", "Σ");
        SYM.put("xi", "ξ");
        SYM.put("eta", "η");
        SYM.put("omega", "ω");
        SYM.put("Omega", "Ω");
        SYM.put("times", "×");
        SYM.put("cdot", "·");
        SYM.put("pm", "±");
        SYM.put("div", "÷");
        SYM.put("int", "∫");
        SYM.put("sum", "Σ");
        SYM.put("prod", "Π");
        SYM.put("sim", "∼");
        SYM.put("approx", "≈");
        SYM.put("equiv", "≡");
        SYM.put("oplus", "⊕");
        SYM.put("cdots", "⋯");
        SYM.put("sin", "sin");
        SYM.put("cos", "cos");
        SYM.put("tan", "tan");
        SYM.put("sec", "sec");
        SYM.put("csc", "csc");
        SYM.put("cot", "cot");
        SYM.put("ln", "ln");
        SYM.put("log", "log");
        SYM.put("exp", "exp");
        SYM.put("lim", "lim");
        SYM.put("max", "max");
        SYM.put("min", "min");
        SYM.put("det", "det");
        SYM.put("gcd", "gcd");
        SYM.put("quad", " ");
        SYM.put("qquad", "  ");
    }

    // ---------------- 解析 ----------------

    public static List<Node> parse(String src) {
        if (src == null || src.length() == 0) {
            return new ArrayList<Node>();
        }
        int[] i = {0};
        return parseSeq(src, i, '\0');
    }

    private static List<Node> single(Node n) {
        List<Node> l = new ArrayList<Node>();
        l.add(n);
        return l;
    }

    private static boolean special(char c) {
        return c == '\\' || c == '^' || c == '_' || c == '{' || c == '}';
    }

    /** 解析一段序列，直到遇到 stop 字符（stop=0 表示到结尾）。stop 字符会被消费。 */
    private static List<Node> parseSeq(String s, int[] i, char stop) {
        List<Node> out = new ArrayList<Node>();
        int n = s.length();
        while (i[0] < n) {
            char c = s.charAt(i[0]);
            if (stop != 0 && c == stop) {
                i[0]++;
                return out;
            }
            if (c == '\\') {
                int start = i[0];
                i[0]++;
                if (i[0] < n && Character.isLetter(s.charAt(i[0]))) {
                    while (i[0] < n && Character.isLetter(s.charAt(i[0]))) {
                        i[0]++;
                    }
                    out.addAll(command(s, s.substring(start + 1, i[0]), i));
                } else if (i[0] < n) {
                    char e = s.charAt(i[0]);
                    i[0]++;
                    if (e == ',') {
                        out.add(new Text("\u2009"));
                    } else if (e == ';' || e == ':') {
                        out.add(new Text(" "));
                    } else if (e != '!') {
                        // 未知转义按原样保留，如 \0 \n
                        out.add(new Text("\\" + e));
                    }
                }
                continue;
            }
            if (c == '^' || c == '_') {
                boolean sup = c == '^';
                i[0]++;
                out.add(new Script(sup, atom(s, i)));
                continue;
            }
            if (c == '{') {
                i[0]++;
                out.addAll(parseSeq(s, i, '}'));
                continue;
            }
            if (c == '}') {
                i[0]++;
                continue;
            }
            // 普通文本：连续吃直到特殊字符
            int start = i[0];
            while (i[0] < n && !special(s.charAt(i[0]))) {
                i[0]++;
            }
            out.add(new Text(s.substring(start, i[0])));
        }
        return out;
    }

    /** 解析一个原子：{组}、单命令、或单字符 */
    private static List<Node> atom(String s, int[] i) {
        if (i[0] >= s.length()) {
            return new ArrayList<Node>();
        }
        char c = s.charAt(i[0]);
        if (c == '{') {
            i[0]++;
            return parseSeq(s, i, '}');
        }
        if (c == '\\') {
            int start = i[0];
            i[0]++;
            if (i[0] < s.length() && Character.isLetter(s.charAt(i[0]))) {
                while (i[0] < s.length() && Character.isLetter(s.charAt(i[0]))) {
                    i[0]++;
                }
                return command(s, s.substring(start + 1, i[0]), i);
            }
            if (i[0] < s.length()) {
                char e = s.charAt(i[0]);
                i[0]++;
                if (e == ',') {
                    return single(new Text("\u2009"));
                }
                if (e == ';' || e == ':') {
                    return single(new Text(" "));
                }
                if (e != '!') {
                    return single(new Text("\\" + e));
                }
                return new ArrayList<Node>();
            }
            return new ArrayList<Node>();
        }
        i[0]++;
        return single(new Text(String.valueOf(c)));
    }

    /** 处理一条命令，返回节点列表 */
    private static List<Node> command(String s, String word, int[] i) {
        if (word.equals("frac") || word.equals("dfrac") || word.equals("tfrac")) {
            List<Node> num = atom(s, i);
            List<Node> den = atom(s, i);
            return single(new Frac(num, den));
        }
        if (word.equals("sqrt")) {
            return single(new Sqrt(atom(s, i)));
        }
        if (word.equals("mathrm") || word.equals("text") || word.equals("textbf") || word.equals("mathit")) {
            return single(new Text(plain(atom(s, i))));
        }
        if (word.equals("overline")) {
            String inner = plain(atom(s, i));
            StringBuilder b = new StringBuilder();
            for (int k = 0; k < inner.length(); k++) {
                b.append(inner.charAt(k)).append('\u0305');
            }
            return single(new Text(b.toString()));
        }
        if (word.equals("left") || word.equals("right")) {
            return new ArrayList<Node>();
        }
        String sym = SYM.get(word);
        if (sym != null) {
            return single(new Text(sym));
        }
        // 未知命令：去掉反斜杠原样输出，保证不丢字
        return single(new Text(word));
    }

    // ---------------- 降级为纯文本（测试/无障碍用） ----------------

    public static String toPlain(String src) {
        return plain(parse(src));
    }

    private static String plain(List<Node> ns) {
        StringBuilder b = new StringBuilder();
        for (Node n : ns) {
            b.append(plain(n));
        }
        return b.toString();
    }

    private static String plain(Node n) {
        if (n instanceof Text) {
            return ((Text) n).s;
        }
        if (n instanceof Script) {
            return plain(((Script) n).kids);
        }
        if (n instanceof Sqrt) {
            return "√(" + plain(((Sqrt) n).body) + ")";
        }
        Frac f = (Frac) n;
        return wrap(plain(f.num)) + "/" + wrap(plain(f.den));
    }

    private static String wrap(String s) {
        if (s.length() == 0) {
            return s;
        }
        for (char c : " +-×·∼".toCharArray()) {
            if (s.indexOf(c) >= 0) {
                return "(" + s + ")";
            }
        }
        return s;
    }

    // ---------------- 结构调试输出（单测用） ----------------

    public static String toDebug(String src) {
        return debug(parse(src));
    }

    private static String debug(List<Node> ns) {
        StringBuilder b = new StringBuilder();
        for (int k = 0; k < ns.size(); k++) {
            if (k > 0) {
                b.append('|');
            }
            b.append(debug(ns.get(k)));
        }
        return b.toString();
    }

    private static String debug(Node n) {
        if (n instanceof Text) {
            return "TEXT(" + ((Text) n).s + ")";
        }
        if (n instanceof Script) {
            Script sc = (Script) n;
            return (sc.sup ? "SUP[" : "SUB[") + debug(sc.kids) + "]";
        }
        if (n instanceof Sqrt) {
            return "SQRT[" + debug(((Sqrt) n).body) + "]";
        }
        Frac f = (Frac) n;
        return "FRAC[" + debug(f.num) + "|" + debug(f.den) + "]";
    }
}
