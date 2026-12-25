package com.xiaobu.finalreview;

import android.graphics.Color;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import com.xiaobu.finalreview.core.Model;

import java.util.HashSet;
import java.util.Set;

/**
 * 速查页：知识点展开阅读 + 一键标记掌握；公式卡翻转「记住/忘了」。
 */
public class PageBrowse {

    private final MainActivity act;
    private final Store store;
    private final ScrollView scroll;
    private final LinearLayout content;

    private String subjectId;
    private String expandedChapter;
    private final Set<String> revealedFormulas = new HashSet<String>();

    public PageBrowse(MainActivity act, Store store) {
        this.act = act;
        this.store = store;
        scroll = Ui.scroller(act);
        content = Ui.column(act);
        int p = Ui.dp(act, 16);
        scroll.addView(content);
        scroll.setPadding(p, p, p, Ui.dp(act, 20));
        scroll.setFillViewport(true);
        if (!store.bank().isEmpty()) {
            subjectId = store.bank().get(0).id;
        }
    }

    public View view() {
        return scroll;
    }

    public void refresh() {
        content.removeAllViews();
        content.addView(Ui.label(act, "知识点 & 速记卡", 22, Color.parseColor("#1A2233"), true));
        content.addView(gap(8));

        // 科目切换条（每行最多 2 个，自动换行，适配 5 科）
        final int cols = 2;
        LinearLayout lastRow = null;
        java.util.List<Model.Subject> subs = store.bank();
        for (int i = 0; i < subs.size(); i++) {
            final Model.Subject s = subs.get(i);
            if (i % cols == 0) {
                lastRow = Ui.row(act);
                LinearLayout.LayoutParams rl = new LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
                if (i > 0) {
                    rl.topMargin = Ui.dp(act, 8);
                }
                content.addView(lastRow, rl);
            }
            Button chip = Ui.button(act, s.name,
                    s.id.equals(subjectId) ? safeColor(s.color) : Color.WHITE,
                    s.id.equals(subjectId) ? Color.WHITE : Color.parseColor("#33415C"));
            chip.setTextSize(13);
            chip.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    subjectId = s.id;
                    expandedChapter = null;
                    refresh();
                }
            });
            LinearLayout.LayoutParams cl = new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            if (i % cols != 0) {
                cl.leftMargin = Ui.dp(act, 8);
            }
            lastRow.addView(chip, cl);
        }
        if (lastRow != null && subs.size() % cols != 0) {
            View pad = new View(act);
            lastRow.addView(pad, new LinearLayout.LayoutParams(0, 1, 1f));
        }
        content.addView(gap(8));

        final Model.Subject s = Model.subject(store.bank(), subjectId);
        if (s == null) {
            content.addView(Ui.card(act, Color.WHITE));
            return;
        }

        for (final Model.Chapter ch : s.chapters) {
            content.addView(chapterCard(s, ch));
        }
    }

    private LinearLayout chapterCard(final Model.Subject s, final Model.Chapter ch) {
        LinearLayout card = Ui.card(act, Color.WHITE);
        int mastered = 0;
        for (Model.Point p : ch.points) {
            if (store.masteredSet().contains(p.id)) {
                mastered++;
            }
        }

        LinearLayout head = Ui.row(act);
        LinearLayout.LayoutParams hl = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        TextView title = Ui.label(act, ch.name, 15, Color.parseColor("#1A2233"), true);
        title.setLayoutParams(hl);
        head.addView(title);
        TextView badge = Ui.label(act, mastered + "/" + ch.points.size(), 13,
                mastered == ch.points.size() && ch.points.size() > 0
                        ? Color.parseColor("#34B76F") : Color.parseColor("#8892A6"), true);
        head.addView(badge);
        card.addView(head);

        final boolean open = ch.id.equals(expandedChapter);
        final View.OnClickListener toggle = new View.OnClickListener() {
            public void onClick(View v) {
                expandedChapter = ch.id.equals(expandedChapter) ? null : ch.id;
                refresh();
            }
        };
        card.addView(gap(4));
        TextView hint = Ui.label(act, open ? "点收起 ▲" : "点展开 ▼", 11,
                Color.parseColor("#8892A6"), false);
        hint.setPadding(0, Ui.dp(act, 8), 0, Ui.dp(act, 8));
        hint.setOnClickListener(toggle);
        card.addView(hint);
        // 标题行也作为点击区域，展开/收起都有效
        head.setOnClickListener(toggle);
        head.setClickable(true);

        if (!open) {
            return card;
        }

        card.addView(gap(6));

        // 知识点
        for (final Model.Point pt : ch.points) {
            card.addView(pointRow(pt));
        }

        if (!ch.formulas.isEmpty()) {
            card.addView(gap(6));
            card.addView(Ui.label(act, "速记卡", 14, Color.parseColor("#1A2233"), true));
            card.addView(gap(4));
            for (final Model.Formula f : ch.formulas) {
                card.addView(formulaRow(f));
            }
        }
        // 展开内容很长时，底部留一个明确的收起入口
        card.addView(gap(8));
        Button collapse = Ui.wide(act, "收起本章 ▲", Color.parseColor("#EAF0FA"),
                Color.parseColor("#33415C"));
        collapse.setOnClickListener(toggle);
        card.addView(collapse);
        return card;
    }

    private View pointRow(final Model.Point pt) {
        LinearLayout box = Ui.column(act);
        box.setBackground(Ui.round(Color.parseColor("#F5F7FB"), Ui.dp(act, 10)));
        int p = Ui.dp(act, 10);
        box.setPadding(p, p, p, p);
        LinearLayout.LayoutParams bl = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        bl.topMargin = Ui.dp(act, 6);
        box.setLayoutParams(bl);

        boolean m = store.masteredSet().contains(pt.id);

        LinearLayout row = Ui.row(act);
        LinearLayout.LayoutParams tl = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        TextView title = Ui.label(act, (m ? "✔ " : "· ") + pt.title, 14,
                m ? Color.parseColor("#1B5E20") : Color.parseColor("#1A2233"), true);
        title.setLayoutParams(tl);
        row.addView(title);

        Button toggle = Ui.button(act, m ? "取消" : "掌握",
                m ? Color.parseColor("#EDF1F8") : Color.parseColor("#E8F6EC"),
                m ? Color.parseColor("#33415C") : Color.parseColor("#1B5E20"));
        toggle.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                store.togglePoint(pt.id);
                refresh();
            }
        });
        row.addView(toggle);
        box.addView(row);

        if (pt.body != null && pt.body.length() > 0) {
            box.addView(gap(4));
            TextView body = Ui.label(act, "", 13, Color.parseColor("#5A6377"), false);
            MathView.render(body, pt.body);
            box.addView(body);
        }
        return box;
    }

    private View formulaRow(final Model.Formula f) {
        LinearLayout box = Ui.column(act);
        box.setBackground(Ui.round(Color.parseColor("#FFF8E6"), Ui.dp(act, 10)));
        int p = Ui.dp(act, 10);
        box.setPadding(p, p, p, p);
        LinearLayout.LayoutParams bl = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        bl.topMargin = Ui.dp(act, 6);
        box.setLayoutParams(bl);

        boolean shown = revealedFormulas.contains(f.id);
        int remembered = store.cardCount(f.id);

        box.addView(Ui.label(act, f.name + (remembered > 0 ? " · 已记" + remembered + "次" : ""),
                13, Color.parseColor("#8A6100"), true));
        box.addView(gap(4));
        if (shown) {
            TextView fb = Ui.label(act, "", 13, Color.parseColor("#1A2233"), false);
            MathView.render(fb, f.body);
            box.addView(fb);
            box.addView(gap(6));
            Button yes = Ui.button(act, "记住了", Color.parseColor("#E8F6EC"), Color.parseColor("#1B5E20"));
            yes.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    store.recordCard(f.id, true);
                    revealedFormulas.remove(f.id);
                    refresh();
                }
            });
            Button no = Ui.button(act, "忘了", Color.parseColor("#FDECEA"), Color.parseColor("#8E1B12"));
            no.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    store.recordCard(f.id, false);
                    revealedFormulas.add(f.id);
                    refresh();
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
            box.addView(row);
        } else {
            Button show = Ui.button(act, "翻卡看内容", Color.WHITE, Color.parseColor("#8A6100"));
            show.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    revealedFormulas.add(f.id);
                    refresh();
                }
            });
            box.addView(show);
        }
        return box;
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
