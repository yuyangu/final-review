package com.xiaobu.finalreview;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** 程序化 UI 小工具（无 XML 布局）。 */
public final class Ui {

    private Ui() {
    }

    public static int dp(Context c, int v) {
        return (int) (v * c.getResources().getDisplayMetrics().density + 0.5f);
    }

    public static GradientDrawable round(int color, float radiusPx) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(radiusPx);
        return g;
    }

    public static LinearLayout column(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    public static LinearLayout row(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.HORIZONTAL);
        l.setGravity(Gravity.CENTER_VERTICAL);
        return l;
    }

    public static TextView label(Context c, String s, float sp, int color, boolean bold) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        if (bold) {
            t.setTypeface(Typeface.DEFAULT_BOLD);
        }
        return t;
    }

    /** 圆角卡片容器 */
    public static LinearLayout card(Context c, int bgColor) {
        LinearLayout l = column(c);
        GradientDrawable g = round(bgColor, dp(c, 14));
        l.setBackground(g);
        int p = dp(c, 14);
        l.setPadding(p, p, p, p);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.topMargin = dp(c, 10);
        l.setLayoutParams(lp);
        return l;
    }

    public static Button button(Context c, String text, int bgColor, int txtColor) {
        Button b = new Button(c);
        b.setText(text);
        b.setTextSize(15);
        b.setTextColor(txtColor);
        b.setAllCaps(false);
        b.setBackground(round(bgColor, dp(c, 10)));
        b.setPadding(dp(c, 16), dp(c, 10), dp(c, 16), dp(c, 10));
        return b;
    }

    /** 横向填充按钮 */
    public static Button wide(Context c, String text, int bgColor, int txtColor) {
        Button b = button(c, text, bgColor, txtColor);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.topMargin = dp(c, 8);
        b.setLayoutParams(lp);
        return b;
    }

    /** 横向等分的一排按钮 */
    public static LinearLayout buttonRow(Context c, Button[] buttons, int gapDp) {
        LinearLayout row = row(c);
        for (int i = 0; i < buttons.length; i++) {
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
            if (i > 0) {
                lp.leftMargin = dp(c, gapDp);
            }
            buttons[i].setLayoutParams(lp);
            row.addView(buttons[i]);
        }
        return row;
    }

    /** 简单进度条（自绘两层圆角矩形） */
    public static View progressBar(Context c, int trackColor, int fillColor, float ratio) {
        LinearLayout wrap = new LinearLayout(c);
        wrap.setBackground(round(trackColor, dp(c, 6)));
        int h = dp(c, 10);
        wrap.setPadding(dp(c, 2), dp(c, 2), dp(c, 2), dp(c, 2));
        View fill = new View(c);
        fill.setBackground(round(fillColor, dp(c, 5)));
        int max = Integer.MAX_VALUE;
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, h, Math.max(0.01f, ratio));
        LinearLayout.LayoutParams rest = new LinearLayout.LayoutParams(0, h, Math.max(0.01f, 1f - ratio));
        fill.setLayoutParams(lp);
        View restV = new View(c);
        restV.setLayoutParams(rest);
        wrap.addView(fill);
        wrap.addView(restV);
        return wrap;
    }

    /** 页面容器：竖向滚动的滚动视图 */
    public static ScrollView scroller(Context c) {
        ScrollView sv = new ScrollView(c);
        sv.setFillViewport(true);
        sv.setBackgroundColor(Color.parseColor("#F2F4F8"));
        return sv;
    }
}
