package com.xiaobu.finalreview.core;

/**
 * 答案判定（纯函数）。所有比较前先做归一化：
 * 去空白、全角转半角、小写；填空题支持多可接受答案（| 分隔）。
 */
public final class Judge {

    private Judge() {
    }

    /** 归一化：全角→半角、去所有空白、转小写。 */
    public static String normalize(String s) {
        if (s == null) {
            return "";
        }
        StringBuilder b = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == 0x3000) {
                c = ' '; // 全角空格
            } else if (c >= 0xFF01 && c <= 0xFF5E) {
                c = (char) (c - 0xFEE0); // 全角 ASCII 区
            }
            if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
                continue;
            }
            b.append(Character.toLowerCase(c));
        }
        return b.toString();
    }

    /** 判定用户作答是否正确。input 为用户输入；choice 传选项下标的字符串形式（\"0\"..）。 */
    public static boolean judge(Model.Question q, String input) {
        if (q == null) {
            return false;
        }
        String t = input == null ? "" : input.trim();
        if (t.length() == 0) {
            return false;
        }
        String type = q.type;
        if ("short".equals(type)) {
            // 主观简答题由用户「自评」，不自动判分
            return false;
        }
        if ("choice".equals(type)) {
            int idx = optionIndex(t, q.opts.size());
            return idx == q.ans;
        }
        if ("tf".equals(type)) {
            Boolean user = toBool(t);
            Boolean truth = toBool(q.ansText);
            return user != null && truth != null && user.equals(truth);
        }
        // blank：多可接受答案
        String n = normalize(t);
        if (n.length() == 0) {
            return false;
        }
        String[] alts = q.ansText.split("\\|");
        for (String a : alts) {
            if (normalize(a).equals(n)) {
                return true;
            }
        }
        return false;
    }

    /** 用户输入 \"A\"/\"a\"/\"1\"/\"3\" → 选项下标；非法返回 -1。 */
    public static int optionIndex(String input, int size) {
        String t = normalize(input);
        if (t.length() == 0) {
            return -1;
        }
        char c = t.charAt(0);
        if (c >= 'a' && c < 'a' + size) {
            return c - 'a';
        }
        if (c >= '1' && c <= '9') {
            int idx = c - '1';
            return idx < size ? idx : -1;
        }
        return -1;
    }

    /** 判断题语义归一：对/正确/是/√/t/true/y → true；错/错误/否/×/f/false/n → false。 */
    public static Boolean toBool(String s) {
        String t = normalize(s);
        if (t.length() == 0) {
            return null;
        }
        char c = t.charAt(0);
        if ("对正确是yt√".indexOf(c) >= 0 || t.equals("true") || t.equals("yes")) {
            return Boolean.TRUE;
        }
        if ("错误否xf×".indexOf(c) >= 0 || t.equals("false") || t.equals("no")) {
            return Boolean.FALSE;
        }
        return null;
    }
}
