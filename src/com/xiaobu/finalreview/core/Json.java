package com.xiaobu.finalreview.core;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * 迷你 JSON 解析/序列化器（纯 Java，无 Android 依赖）。
 * 解析产物：Map&lt;String,Object&gt; / List&lt;Object&gt; / String / Double / Boolean / null。
 * 之所以自己写：core 包要在桌面 JDK 上跑单测，Android 的 org.json 在桌面上没有。
 */
public final class Json {

    private Json() {
    }

    // ---------------- 解析 ----------------

    public static Object parse(String s) {
        P p = new P(s);
        p.ws();
        Object v = p.value();
        p.ws();
        if (p.i < p.n) {
            throw err(p, "解析结束后仍有剩余字符");
        }
        return v;
    }

    private static RuntimeException err(P p, String msg) {
        return new IllegalArgumentException("JSON 错误(位置 " + p.i + "): " + msg);
    }

    private static final class P {
        final String s;
        final int n;
        int i = 0;

        P(String s) {
            this.s = s;
            this.n = s == null ? 0 : s.length();
        }

        void ws() {
            while (i < n) {
                char c = s.charAt(i);
                if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
                    i++;
                } else {
                    break;
                }
            }
        }

        char peek() {
            if (i >= n) {
                throw err(this, "意外的输入结束");
            }
            return s.charAt(i);
        }

        Object value() {
            char c = peek();
            switch (c) {
                case '{':
                    return obj();
                case '[':
                    return arr();
                case '"':
                    return str();
                case 't':
                    lit("true");
                    return Boolean.TRUE;
                case 'f':
                    lit("false");
                    return Boolean.FALSE;
                case 'n':
                    lit("null");
                    return null;
                default:
                    return num();
            }
        }

        void lit(String word) {
            if (i + word.length() > n || !s.regionMatches(i, word, 0, word.length())) {
                throw err(this, "非法字面量");
            }
            i += word.length();
        }

        Map<String, Object> obj() {
            Map<String, Object> m = new LinkedHashMap<String, Object>();
            i++; // {
            ws();
            if (peek() == '}') {
                i++;
                return m;
            }
            while (true) {
                ws();
                if (peek() != '"') {
                    throw err(this, "对象键必须是字符串");
                }
                String k = str();
                ws();
                if (peek() != ':') {
                    throw err(this, "缺少冒号");
                }
                i++;
                ws();
                m.put(k, value());
                ws();
                char c = peek();
                if (c == ',') {
                    i++;
                    continue;
                }
                if (c == '}') {
                    i++;
                    return m;
                }
                throw err(this, "对象中缺少 , 或 }");
            }
        }

        List<Object> arr() {
            List<Object> l = new ArrayList<Object>();
            i++; // [
            ws();
            if (peek() == ']') {
                i++;
                return l;
            }
            while (true) {
                ws();
                l.add(value());
                ws();
                char c = peek();
                if (c == ',') {
                    i++;
                    continue;
                }
                if (c == ']') {
                    i++;
                    return l;
                }
                throw err(this, "数组中缺少 , 或 ]");
            }
        }

        String str() {
            StringBuilder b = new StringBuilder();
            i++; // "
            while (i < n) {
                char c = s.charAt(i++);
                if (c == '"') {
                    return b.toString();
                }
                if (c == '\\') {
                    if (i >= n) {
                        throw err(this, "转义符后意外结束");
                    }
                    char e = s.charAt(i++);
                    switch (e) {
                        case '"': b.append('"'); break;
                        case '\\': b.append('\\'); break;
                        case '/': b.append('/'); break;
                        case 'n': b.append('\n'); break;
                        case 't': b.append('\t'); break;
                        case 'r': b.append('\r'); break;
                        case 'b': b.append('\b'); break;
                        case 'f': b.append('\f'); break;
                        case 'u':
                            if (i + 4 > n) {
                                throw err(this, "\\u 后意外结束");
                            }
                            b.append((char) Integer.parseInt(s.substring(i, i + 4), 16));
                            i += 4;
                            break;
                        default:
                            throw err(this, "未知转义 \\" + e);
                    }
                } else {
                    b.append(c);
                }
            }
            throw err(this, "字符串未闭合");
        }

        Object num() {
            int start = i;
            if (i < n && (s.charAt(i) == '-' || s.charAt(i) == '+')) {
                i++;
            }
            boolean dot = false;
            while (i < n) {
                char c = s.charAt(i);
                if (c >= '0' && c <= '9') {
                    i++;
                } else if (c == '.' && !dot) {
                    dot = true;
                    i++;
                } else {
                    break;
                }
            }
            if (i == start) {
                throw err(this, "非法字符 '" + peek() + "'");
            }
            String t = s.substring(start, i);
            try {
                if (dot) {
                    return Double.parseDouble(t);
                }
                return Double.parseDouble(t);
            } catch (NumberFormatException e) {
                throw err(this, "非法数字 " + t);
            }
        }
    }

    // ---------------- 序列化 ----------------

    public static String write(Object v) {
        StringBuilder b = new StringBuilder();
        w(v, b);
        return b.toString();
    }

    private static void w(Object v, StringBuilder b) {
        if (v == null) {
            b.append("null");
        } else if (v instanceof String) {
            wStr((String) v, b);
        } else if (v instanceof Boolean) {
            b.append(v.toString());
        } else if (v instanceof Number) {
            double d = ((Number) v).doubleValue();
            if (d == Math.rint(d) && !Double.isInfinite(d) && Math.abs(d) < 1e15) {
                b.append((long) d);
            } else {
                b.append(d);
            }
        } else if (v instanceof Map) {
            b.append('{');
            boolean first = true;
            for (Map.Entry<?, ?> e : ((Map<?, ?>) v).entrySet()) {
                if (!first) {
                    b.append(',');
                }
                first = false;
                wStr(String.valueOf(e.getKey()), b);
                b.append(':');
                w(e.getValue(), b);
            }
            b.append('}');
        } else if (v instanceof List) {
            b.append('[');
            boolean first = true;
            for (Object o : (List<?>) v) {
                if (!first) {
                    b.append(',');
                }
                first = false;
                w(o, b);
            }
            b.append(']');
        } else {
            wStr(v.toString(), b);
        }
    }

    private static void wStr(String s, StringBuilder b) {
        b.append('"');
        for (int k = 0; k < s.length(); k++) {
            char c = s.charAt(k);
            switch (c) {
                case '"': b.append("\\\""); break;
                case '\\': b.append("\\\\"); break;
                case '\n': b.append("\\n"); break;
                case '\r': b.append("\\r"); break;
                case '\t': b.append("\\t"); break;
                default:
                    if (c < 0x20) {
                        b.append(String.format("\\u%04x", (int) c));
                    } else {
                        b.append(c);
                    }
            }
        }
        b.append('"');
    }
}
