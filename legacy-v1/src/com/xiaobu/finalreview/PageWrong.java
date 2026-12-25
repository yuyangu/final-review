package com.xiaobu.finalreview;

import android.graphics.Color;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import com.xiaobu.finalreview.core.Model;
import com.xiaobu.finalreview.core.Srs;
import com.xiaobu.finalreview.core.Stats;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

/**
 * 错题本：未掌握错题列表 + 到期重练 + 标记掌握。
 */
public class PageWrong {

    private final MainActivity act;
    private final Store store;
    private final ScrollView scroll;
    private final LinearLayout content;

    /** null = 全部科目 */
    private String filterSubjectId;

    public PageWrong(MainActivity act, Store store) {
        this.act = act;
        this.store = store;
        scroll = Ui.scroller(act);
        content = Ui.column(act);
        int p = Ui.dp(act, 16);
        scroll.addView(content);
        scroll.setPadding(p, p, p, Ui.dp(act, 20));
        scroll.setFillViewport(true);
    }

    public View view() {
        return scroll;
    }

    public void refresh() {
        content.removeAllViews();
        content.addView(Ui.label(act, "错题本", 22, Color.parseColor("#1A2233"), true));
        content.addView(gap(2));
        content.addView(Ui.label(act, "连对 3 次自动毕业；间隔 1 → 2 → 4 → 7 → 15 天重现",
                12, Color.parseColor("#7A8399"), false));
        content.addView(gap(8));

        // 科目过滤条
        LinearLayout chips = Ui.row(act);
        java.util.List<String> ids = new ArrayList<String>();
        java.util.List<String> names = new ArrayList<String>();
        ids.add(null);
        names.add("全部");
        for (Model.Subject s : store.bank()) {
            ids.add(s.id);
            names.add(s.name);
        }
        for (int i = 0; i < ids.size(); i++) {
            final String fid = ids.get(i);
            boolean active = fid == null ? filterSubjectId == null
                    : fid.equals(filterSubjectId);
            Button chip = Ui.button(act, names.get(i),
                    active ? Color.parseColor("#2E6BE6") : Color.WHITE,
                    active ? Color.WHITE : Color.parseColor("#33415C"));
            chip.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    filterSubjectId = fid;
                    refresh();
                }
            });
            LinearLayout.LayoutParams cl = new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            if (i > 0) {
                cl.leftMargin = Ui.dp(act, 8);
            }
            chips.addView(chip, cl);
        }
        content.addView(chips);
        content.addView(gap(4));

        long now = System.currentTimeMillis();
        List<Store.WrongRec> recs = store.activeWrongRecs();
        Collections.sort(recs, new Comparator<Store.WrongRec>() {
            public int compare(Store.WrongRec a, Store.WrongRec b) {
                return Long.compare(a.dueAt, b.dueAt);
            }
        });

        List<Model.Question> due = new ArrayList<Model.Question>();
        int shown = 0;
        for (Store.WrongRec r : recs) {
            Model.Question q = Model.question(store.bank(), r.qid);
            if (q == null) {
                continue;
            }
            if (filterSubjectId != null && !filterSubjectId.equals(q.subjectId)) {
                continue;
            }
            shown++;
            if (Srs.isDue(r.dueAt, now)) {
                due.add(q);
            }
        }

        if (recs.isEmpty()) {
            LinearLayout card = Ui.card(act, Color.WHITE);
            card.addView(Ui.label(act, "错题本是空的，去刷几题试试", 15,
                    Color.parseColor("#5A6377"), false));
            content.addView(card);
            return;
        }

        if (shown == 0) {
            LinearLayout card = Ui.card(act, Color.WHITE);
            card.addView(Ui.label(act, "该科目暂时没有在册错题", 15,
                    Color.parseColor("#5A6377"), false));
            content.addView(card);
            return;
        }

        if (!due.isEmpty()) {
            final List<Model.Question> fdue = due;
            String label = filterSubjectId == null
                    ? "重练全部到期待复习错题（" + due.size() + " 道）"
                    : "重练本科目到期错题（" + due.size() + " 道）";
            Button all = Ui.wide(act, label,
                    Color.parseColor("#E6533C"), Color.WHITE);
            all.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    act.openQuizSet(fdue, "错题重练 · " + fdue.size() + " 道");
                }
            });
            content.addView(all);
            content.addView(gap(4));
        }

        for (final Store.WrongRec r : recs) {
            final Model.Question q = Model.question(store.bank(), r.qid);
            if (q == null) {
                continue;
            }
            if (filterSubjectId != null && !filterSubjectId.equals(q.subjectId)) {
                continue;
            }
            content.addView(wrongCard(q, r, now, filterSubjectId == null));
        }
    }

    private LinearLayout wrongCard(final Model.Question q, final Store.WrongRec r, long now,
                                   boolean showSubjectTag) {
        LinearLayout card = Ui.card(act, Color.WHITE);
        boolean isDue = Srs.isDue(r.dueAt, now);
        String tag = typeTag(q.type) + (isDue ? " · 今天该练" : " · "
                + Srs.INTERVAL_DAYS[Math.max(0, Math.min(r.streak, Srs.INTERVAL_DAYS.length - 1))] + "天后重现");
        if (showSubjectTag) {
            Model.Subject s = Model.subject(store.bank(), q.subjectId);
            if (s != null) {
                tag = s.name + " · " + tag;
            }
        }
        card.addView(Ui.label(act, tag,
                11, isDue ? Color.parseColor("#E6533C") : Color.parseColor("#8892A6"), true));
        card.addView(gap(4));
        TextView stem = Ui.label(act, shortStem(q.stem), 14, Color.parseColor("#1A2233"), false);
        card.addView(stem);
        card.addView(gap(2));
        card.addView(Ui.label(act, "答错 " + r.count + " 次 · 连对 " + r.streak + "/" + Srs.GRADUATE_STREAK,
                11, Color.parseColor("#8892A6"), false));
        card.addView(gap(8));

        Button drill = Ui.button(act, "单独练", Color.parseColor("#EAF0FA"), Color.parseColor("#33415C"));
        drill.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                List<Model.Question> one = new ArrayList<Model.Question>();
                one.add(q);
                act.openQuizSet(one, "错题重练");
            }
        });
        Button mastered = Ui.button(act, r.mastered ? "取消掌握" : "标记掌握",
                Color.parseColor("#E8F6EC"), Color.parseColor("#1B5E20"));
        mastered.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                store.setWrongMastered(q.id, !r.mastered);
                Toast.makeText(act, r.mastered ? "已放回错题本" : "已标记掌握", Toast.LENGTH_SHORT).show();
                refresh();
            }
        });
        LinearLayout.LayoutParams dl = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        drill.setLayoutParams(dl);
        LinearLayout.LayoutParams ml = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        ml.leftMargin = Ui.dp(act, 10);
        mastered.setLayoutParams(ml);
        LinearLayout row = Ui.row(act);
        row.addView(drill);
        row.addView(mastered);
        card.addView(row);
        return card;
    }

    private static String shortStem(String s) {
        if (s == null) {
            return "";
        }
        String plain = com.xiaobu.finalreview.core.MathText.toPlain(s);
        return plain.length() > 42 ? plain.substring(0, 42) + "…" : plain;
    }

    private static String typeTag(String type) {
        if ("choice".equals(type)) {
            return "单选";
        }
        if ("tf".equals(type)) {
            return "判断";
        }
        return "填空";
    }

    private View gap(int dp) {
        View v = new View(act);
        v.setLayoutParams(new LinearLayout.LayoutParams(1, Ui.dp(act, dp)));
        return v;
    }
}
