package com.xiaobu.finalreview;

import android.app.Activity;
import android.graphics.Color;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.List;

/**
 * 期末冲刺主入口：四个 Tab（首页 / 刷题 / 错题 / 速查）。
 */
public class MainActivity extends Activity {

    private Store store;
    private FrameLayout body;
    private TextView[] tabLabels;
    private View[] tabDots;

    private PageHome home;
    private PageQuiz quiz;
    private PageWrong wrong;
    private PageBrowse browse;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        store = new Store(this);

        LinearLayout root = Ui.column(this);
        root.setBackgroundColor(Color.parseColor("#F2F4F8"));

        // Android 15 (targetSdk 35) 强制 edge-to-edge：手动避让状态栏与导航栏
        root.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public android.view.WindowInsets onApplyWindowInsets(View v, android.view.WindowInsets insets) {
                v.setPadding(0, insets.getSystemWindowInsetTop(), 0,
                        insets.getSystemWindowInsetBottom());
                return insets.consumeSystemWindowInsets();
            }
        });

        body = new FrameLayout(this);
        root.addView(body, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        root.addView(tabBar(), new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, Ui.dp(this, 56)));

        setContentView(root);

        home = new PageHome(this, store);
        quiz = new PageQuiz(this, store);
        wrong = new PageWrong(this, store);
        browse = new PageBrowse(this, store);

        showTab(0);
    }

    /** 标准 tab 栏：扁平文字 + 顶部小指示条，不是按钮 */
    private LinearLayout tabBar() {
        LinearLayout bar = Ui.column(this);
        bar.setBackgroundColor(Color.WHITE);

        View line = new View(this);
        line.setBackgroundColor(Color.parseColor("#E3E6EE"));
        bar.addView(line, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, Math.max(1, Ui.dp(this, 1))));

        LinearLayout row = Ui.row(this);
        row.setGravity(Gravity.CENTER);
        row.setPadding(0, Ui.dp(this, 6), 0, Ui.dp(this, 6));

        String[] names = {"首页", "刷题", "错题本", "速查"};
        tabLabels = new TextView[names.length];
        tabDots = new View[names.length];
        for (int i = 0; i < names.length; i++) {
            final int idx = i;
            LinearLayout tab = Ui.column(this);
            tab.setGravity(Gravity.CENTER);

            View dot = new View(this);
            dot.setBackground(Ui.round(Color.TRANSPARENT, Ui.dp(this, 2)));
            LinearLayout.LayoutParams dl = new LinearLayout.LayoutParams(
                    Ui.dp(this, 28), Ui.dp(this, 3));
            dl.bottomMargin = Ui.dp(this, 5);
            dot.setLayoutParams(dl);
            tab.addView(dot);

            TextView t = Ui.label(this, names[i], 13, Color.parseColor("#6B7383"), false);
            t.setGravity(Gravity.CENTER);
            tab.addView(t);

            tab.setOnClickListener(new View.OnClickListener() {
                public void onClick(View v) {
                    showTab(idx);
                }
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
            tab.setLayoutParams(lp);
            tabLabels[i] = t;
            tabDots[i] = dot;
            row.addView(tab);
        }
        bar.addView(row, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        return bar;
    }

    private void showTab(int i) {
        body.removeAllViews();
        View v;
        if (i == 0) {
            home.refresh();
            v = home.view();
        } else if (i == 1) {
            quiz.refresh();
            v = quiz.view();
        } else if (i == 2) {
            wrong.refresh();
            v = wrong.view();
        } else {
            browse.refresh();
            v = browse.view();
        }
        body.addView(v, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        for (int k = 0; k < tabLabels.length; k++) {
            boolean active = k == i;
            tabLabels[k].setTextColor(active ? Color.parseColor("#2E6BE6")
                    : Color.parseColor("#6B7383"));
            tabLabels[k].setTypeface(active
                    ? android.graphics.Typeface.DEFAULT_BOLD : android.graphics.Typeface.DEFAULT);
            tabDots[k].setBackgroundColor(active ? Color.parseColor("#2E6BE6")
                    : Color.TRANSPARENT);
        }
    }

    /** 首页 → 指定科目刷题 */
    public void openQuiz(String subjectId) {
        showTab(1);
        quiz.openSubject(subjectId);
    }

    /** 首页 → 错题本 */
    public void openWrong() {
        showTab(2);
    }

    /** 错题本 → 重练指定题组 */
    public void openQuizSet(List<com.xiaobu.finalreview.core.Model.Question> qs, String title) {
        showTab(1);
        quiz.openSet(qs, title);
    }
}
