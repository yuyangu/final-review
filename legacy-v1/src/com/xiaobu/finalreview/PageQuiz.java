package com.xiaobu.finalreview;

import android.content.Context;
import android.graphics.Color;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import com.xiaobu.finalreview.core.Judge;
import com.xiaobu.finalreview.core.Model;

import java.util.ArrayList;
import java.util.List;

/**
 * 刷题页：选科目 → 选章节 → 逐题作答自动判分 → 错题自动入错题本 → 总结。
 * 也承接错题本发起的重练模式。
 */
public class PageQuiz {

    private final MainActivity act;
    private final Store store;
    private final ScrollView scroll;
    private final LinearLayout content;

    /** 当前状态 */
    private String pickSubjectId;
    private List<Model.Question> set;
    private String setTitle;
    private int idx;
    private int got;
    private Model.Question cur;
    private boolean solved;

    public PageQuiz(MainActivity act, Store store) {
        this.act = act;
        this.store = store;
        scroll = Ui.scroller(act);
        content = Ui.column(act);
        int p = Ui.dp(act, 16);
        scroll.addView(content);
        scroll.setPadding(p, p, p, Ui.dp(act, 20));
        scroll.setFillViewport(true);
        reset();
    }

    public View view() {
        return scroll;
    }

    public void refresh() {
        if (cur != null) {
            renderQuestion();
        } else if (pickSubjectId != null) {
            renderChapters();
        } else {
            renderSubjects();
        }
    }

    /** 首页「去刷题」入口 */
    public void openSubject(String subjectId) {
        reset();
        pickSubjectId = subjectId;
        renderChapters();
    }

    /** 错题本入口：直接重练这批题 */
    public void openSet(List<Model.Question> qs, String title) {
        reset();
        if (qs.isEmpty()) {
            Toast.makeText(act, "没有需要重练的错题", Toast.LENGTH_SHORT).show();
            renderSubjects();
            return;
        }
        set = qs;
        setTitle = title;
        idx = 0;
        got = 0;
        renderQuestion();
    }

    private void reset() {
        pickSubjectId = null;
        set = null;
        setTitle = null;
        idx = 0;
        got = 0;
        cur = null;
        solved = false;
    }

    // ---------------- 选科目 ----------------

    private void renderSubjects() {
        content.removeAllViews();
        content.addView(Ui.label(act, "选择科目开始刷题", 20, Color.parseColor("#1A2233"), true));
        content.addView(gap(6));
        for (final Model.Subject s : store.bank()) {
            LinearLayout card = Ui.card(act, Color.WHITE);
            int accent = safeColor(s.color);
            card.addView(Ui.label(act, s.name, 17, Color.parseColor("#1A2233"), true));
            card.addView(gap(2));
            card.addView(Ui.label(act, s.questions.size() + " 道题 · " + s.chapters.size() + " 章 · 考试 "
                    + store.examDateOf(s), 12, Color.parseColor("#5A6377"), false));
            card.addView(gap(8));
            Button go = Ui.wide(act, "进入 " + s.name, accent, Color.WHITE);
            go.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    pickSubjectId = s.id;
                    renderChapters();
                }
            });
            card.addView(go);
            content.addView(card);
        }
    }

    // ---------------- 选章节 ----------------

    private void renderChapters() {
        content.removeAllViews();
        final Model.Subject s = Model.subject(store.bank(), pickSubjectId);
        if (s == null) {
            renderSubjects();
            return;
        }
        content.addView(headerRow(s.name + " · 选择章节", new View.OnClickListener() {
            public void onClick(View v) {
                pickSubjectId = null;
                renderSubjects();
            }
        }));
        content.addView(gap(4));

        Button all = Ui.wide(act, "整科连刷（" + s.questions.size() + " 题）", safeColor(s.color), Color.WHITE);
        all.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                startQuiz(Model.questionsOf(s), s.name + " · 整科连刷");
            }
        });
        content.addView(all);
        content.addView(gap(4));

        for (final Model.Chapter ch : s.chapters) {
            LinearLayout card = Ui.card(act, Color.WHITE);
            card.addView(Ui.label(act, ch.name, 15, Color.parseColor("#1A2233"), true));
            int pts = 0;
            for (Model.Point pt : ch.points) {
                if (store.masteredSet().contains(pt.id)) {
                    pts++;
                }
            }
            card.addView(gap(2));
            card.addView(Ui.label(act, ch.points.size() + " 个知识点（已掌握 " + pts + "） · "
                    + Model.questionsOf(s, ch.id).size() + " 道题", 12,
                    Color.parseColor("#5A6377"), false));
            card.addView(gap(6));
            Button go = Ui.wide(act, "刷这一章", Color.parseColor("#EAF0FA"), Color.parseColor("#33415C"));
            go.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    startQuiz(Model.questionsOf(s, ch.id), s.name + " · " + ch.name);
                }
            });
            card.addView(go);
            content.addView(card);
        }
    }

    // ---------------- 答题 ----------------

    private void startQuiz(List<Model.Question> qs, String title) {
        set = qs;
        setTitle = title;
        idx = 0;
        got = 0;
        cur = null;
        solved = false;
        if (qs.isEmpty()) {
            Toast.makeText(act, "这一章暂时没有题目", Toast.LENGTH_SHORT).show();
            return;
        }
        renderQuestion();
    }

    private void renderQuestion() {
        content.removeAllViews();
        if (set == null || idx >= set.size()) {
            renderSummary();
            return;
        }
        cur = set.get(idx);
        solved = false;

        content.addView(headerRow(setTitle + "（" + (idx + 1) + "/" + set.size() + "）",
                new View.OnClickListener() {
                    public void onClick(View v) {
                        reset();
                        renderSubjects();
                    }
                }));
        content.addView(gap(8));

        LinearLayout card = Ui.card(act, Color.WHITE);
        card.addView(Ui.label(act, typeTag(cur.type), 11, Color.parseColor("#8892A6"), false));
        card.addView(gap(4));
        TextView stem = Ui.label(act, "", 16, Color.parseColor("#1A2233"), true);
        MathView.render(stem, cur.stem);
        card.addView(stem);
        card.addView(gap(10));

        final String type = cur.type;
        if ("choice".equals(type)) {
            final String[] labels = {"A", "B", "C", "D", "E"};
            for (int i = 0; i < cur.opts.size(); i++) {
                final int fi = i;
                Button opt = Ui.wide(act, "", Color.parseColor("#EDF1F8"), Color.parseColor("#1A2233"));
                MathView.render(opt, labels[i] + ". " + cur.opts.get(i));
                opt.setOnClickListener(new View.OnClickListener() {
                    public void onClick(View v) {
                        // 提交字母（与 Judge 的 1 起始数字约定一致：字母按 A=0 映射）
                        submit(labels[fi], opt);
                    }
                });
                card.addView(opt);
            }
        } else if ("tf".equals(type)) {
            Button yes = Ui.button(act, "对 (√)", Color.parseColor("#E8F6EC"), Color.parseColor("#1B5E20"));
            yes.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    submit("对", yes);
                }
            });
            Button no = Ui.button(act, "错 (×)", Color.parseColor("#FDECEA"), Color.parseColor("#8E1B12"));
            no.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    submit("错", no);
                }
            });
            LinearLayout row = Ui.row(act);
            LinearLayout.LayoutParams yl = new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            yes.setLayoutParams(yl);
            row.addView(yes);
            LinearLayout.LayoutParams nl = new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            nl.leftMargin = Ui.dp(act, 10);
            no.setLayoutParams(nl);
            row.addView(no);
            card.addView(row);
        } else if ("short".equals(type)) {
            // 简答题：可展开参考答案，由用户对照后自评对错
            final TextView ref = Ui.label(act, "", 13, Color.parseColor("#5A6377"), false);
            ref.setVisibility(View.GONE);
            MathView.render(ref, "参考答案：\n" + (cur.ansText == null ? "" : cur.ansText));
            Button reveal = Ui.wide(act, "查看参考答案", Color.parseColor("#EDF1F8"), Color.parseColor("#33415C"));
            reveal.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    ref.setVisibility(View.VISIBLE);
                }
            });
            card.addView(reveal);
            card.addView(gap(6));
            card.addView(ref);
            card.addView(gap(10));
            card.addView(Ui.label(act, "对照参考答案后自评：", 12, Color.parseColor("#5A6377"), false));
            Button yes = Ui.button(act, "✓ 我答对了", Color.parseColor("#E8F6EC"), Color.parseColor("#1B5E20"));
            Button no = Ui.button(act, "✗ 没答对", Color.parseColor("#FDECEA"), Color.parseColor("#8E1B12"));
            yes.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    submitSelf(true);
                }
            });
            no.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    submitSelf(false);
                }
            });
            LinearLayout row = Ui.row(act);
            LinearLayout.LayoutParams yl = new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            row.addView(yes, yl);
            LinearLayout.LayoutParams nl = new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            nl.leftMargin = Ui.dp(act, 10);
            row.addView(no, nl);
            card.addView(row);
        } else {
            final EditText input = new EditText(act);
            input.setSingleLine(true);
            input.setHint("在此输入答案");
            input.setTextSize(15);
            card.addView(input);
            card.addView(gap(6));
            Button go = Ui.wide(act, "提交", safeColor("#4F8EF7"), Color.WHITE);
            go.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    submit(input.getText().toString(), go);
                }
            });
            card.addView(go);
        }
        content.addView(card);
    }

    private void submit(String input, View tapped) {
        if (solved || cur == null) {
            return;
        }
        boolean ok = Judge.judge(cur, input);
        solved = true;
        store.recordAnswer(cur, ok, System.currentTimeMillis());
        if (ok) {
            got++;
        }
        renderFeedback(ok, input);
    }

    private void submitSelf(boolean ok) {
        if (solved || cur == null) {
            return;
        }
        solved = true;
        store.recordAnswer(cur, ok, System.currentTimeMillis());
        if (ok) {
            got++;
        }
        renderFeedback(ok, "");
    }

    private void renderFeedback(boolean ok, String input) {
        content.removeAllViews();
        content.addView(headerRow(setTitle + "（" + (idx + 1) + "/" + set.size() + "）",
                new View.OnClickListener() {
                    public void onClick(View v) {
                        reset();
                        renderSubjects();
                    }
                }));
        content.addView(gap(8));

        LinearLayout card = Ui.card(act, ok ? Color.parseColor("#E8F6EC") : Color.parseColor("#FDECEA"));
        card.addView(Ui.label(act, ok ? "✔ 答对了" : "✘ 答错了", 18,
                ok ? Color.parseColor("#1B5E20") : Color.parseColor("#8E1B12"), true));
        card.addView(gap(6));
        TextView ansTv = Ui.label(act, "", 14, Color.parseColor("#1A2233"), true);
        String ansLabel = "short".equals(cur.type) ? "参考答案：" : "正确答案：";
        MathView.render(ansTv, ansLabel + cur.correctText());
        card.addView(ansTv);
        if (cur.exp != null && cur.exp.length() > 0) {
            card.addView(gap(4));
            TextView expTv = Ui.label(act, "", 13, Color.parseColor("#5A6377"), false);
            MathView.render(expTv, "解析：" + cur.exp);
            card.addView(expTv);
        }
        if (!ok) {
            card.addView(gap(4));
            card.addView(Ui.label(act, "已自动收入错题本，连对 3 次自动毕业", 12,
                    Color.parseColor("#8E1B12"), false));
        }
        content.addView(card);

        boolean last = idx + 1 >= set.size();
        Button next = Ui.wide(act, last ? "完成，看总结" : "下一题",
                safeColor("#4F8EF7"), Color.WHITE);
        next.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                idx++;
                renderQuestion();
            }
        });
        content.addView(next);
        content.addView(gap(6));
    }

    // ---------------- 总结 ----------------

    private void renderSummary() {
        content.removeAllViews();
        cur = null;
        LinearLayout card = Ui.card(act, Color.WHITE);
        card.addView(Ui.label(act, "本轮总结", 20, Color.parseColor("#1A2233"), true));
        card.addView(gap(8));
        card.addView(Ui.label(act, setTitle, 14, Color.parseColor("#5A6377"), false));
        card.addView(gap(8));
        card.addView(Ui.label(act, "答对 " + got + " / 共 " + set.size() + " 题", 22,
                Color.parseColor("#1A2233"), true));
        int pct = set.isEmpty() ? 0 : got * 100 / set.size();
        card.addView(gap(10));
        card.addView(Ui.progressBar(act, Color.parseColor("#E7EAF2"), Color.parseColor("#34B76F"), pct / 100f));
        card.addView(gap(4));
        card.addView(Ui.label(act, "正确率 " + pct + "%，答错的题已进入错题本", 12,
                Color.parseColor("#5A6377"), false));
        content.addView(card);

        Button again = Ui.wide(act, "再刷一轮", safeColor("#4F8EF7"), Color.WHITE);
        again.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                startQuiz(set, setTitle);
            }
        });
        content.addView(again);
        Button back = Ui.wide(act, "返回选择", Color.parseColor("#EAF0FA"), Color.parseColor("#33415C"));
        back.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                reset();
                renderSubjects();
            }
        });
        content.addView(back);
    }

    // ---------------- 工具 ----------------

    private LinearLayout headerRow(String title, View.OnClickListener onBack) {
        LinearLayout row = Ui.row(act);
        Button back = Ui.button(act, "‹", Color.parseColor("#EAF0FA"), Color.parseColor("#33415C"));
        back.setOnClickListener(onBack);
        LinearLayout.LayoutParams bl = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        back.setLayoutParams(bl);
        row.addView(back);
        TextView t = Ui.label(act, title, 16, Color.parseColor("#1A2233"), true);
        LinearLayout.LayoutParams tl = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        t.setLayoutParams(tl);
        t.setPadding(Ui.dp(act, 10), 0, 0, 0);
        row.addView(t);
        return row;
    }

    private static String typeTag(String type) {
        if ("choice".equals(type)) {
            return "单选题";
        }
        if ("tf".equals(type)) {
            return "判断题";
        }
        if ("short".equals(type)) {
            return "简答题";
        }
        return "填空题";
    }

    private static int safeColor(String hex) {
        try {
            return Color.parseColor(hex);
        } catch (Exception e) {
            return Color.parseColor("#4F8EF7");
        }
    }

    private View gap(int dp) {
        View v = new View(act);
        v.setLayoutParams(new LinearLayout.LayoutParams(1, Ui.dp(act, dp)));
        return v;
    }
}
