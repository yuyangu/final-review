package com.xiaobu.finalreview;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.text.Layout;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.text.style.ReplacementSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.SubscriptSpan;
import android.text.style.SuperscriptSpan;
import android.widget.TextView;

import com.xiaobu.finalreview.core.MathText;

import java.util.List;

/**
 * 把 LaTeX 子集渲染成 TextView 可显示的 Spannable：
 * 上下标用 Superscript/SubscriptSpan，真分数用自定义 ReplacementSpan（分子/分母各一个 StaticLayout，
 * 中间画分数线），因此 \frac{x^{2}}{2} 这种嵌套也能正确排版。
 */
public final class MathView {

    private MathView() {
    }

    public static void render(TextView tv, String latex) {
        float size = tv.getTextSize();
        tv.setText(build(latex, size));
        tv.setLineSpacing(0, 1.15f);
    }

    public static CharSequence build(String latex, float textSize) {
        SpannableStringBuilder sb = new SpannableStringBuilder();
        append(sb, MathText.parse(latex), textSize);
        return sb;
    }

    private static void append(SpannableStringBuilder sb, List<MathText.Node> nodes, float size) {
        for (MathText.Node n : nodes) {
            if (n instanceof MathText.Text) {
                sb.append(((MathText.Text) n).s);
            } else if (n instanceof MathText.Script) {
                MathText.Script sc = (MathText.Script) n;
                int start = sb.length();
                append(sb, sc.kids, size);
                int end = sb.length();
                if (end > start) {
                    sb.setSpan(sc.sup ? new SuperscriptSpan() : new SubscriptSpan(),
                            start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
                    sb.setSpan(new RelativeSizeSpan(0.72f), start, end,
                            Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
                }
            } else if (n instanceof MathText.Frac) {
                MathText.Frac f = (MathText.Frac) n;
                CharSequence num = flatten(f.num, size);
                CharSequence den = flatten(f.den, size);
                int start = sb.length();
                sb.append('\u200B'); // 零宽占位字符，由 FractionSpan 接管绘制
                sb.setSpan(new FractionSpan(num, den, size), start, start + 1,
                        Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            } else if (n instanceof MathText.Sqrt) {
                sb.append("√(");
                append(sb, ((MathText.Sqrt) n).body, size);
                sb.append(")");
            }
        }
    }

    private static CharSequence flatten(List<MathText.Node> nodes, float size) {
        SpannableStringBuilder b = new SpannableStringBuilder();
        append(b, nodes, size);
        return b;
    }

    /** 真分数：分子在上、分母在下、中间一条线。 */
    static final class FractionSpan extends ReplacementSpan {

        private final CharSequence num;
        private final CharSequence den;
        private final TextPaint paint = new TextPaint(Paint.ANTI_ALIAS_FLAG);
        private final float pad;

        private StaticLayout numLayout;
        private StaticLayout denLayout;

        FractionSpan(CharSequence num, CharSequence den, float textSize) {
            this.num = num;
            this.den = den;
            paint.setTextSize(textSize * 0.76f);
            pad = paint.getTextSize() * 0.14f;
        }

        private void ensure() {
            if (numLayout == null) {
                numLayout = make(num);
                denLayout = make(den);
            }
        }

        private StaticLayout make(CharSequence cs) {
            return StaticLayout.Builder
                    .obtain(cs, 0, cs.length(), paint, 10000)
                    .setIncludePad(false)
                    .setLineSpacing(0f, 1f)
                    .build();
        }

        private float contentWidth(StaticLayout l) {
            return l == null ? 0f : l.getLineWidth(0);
        }

        private float totalWidth() {
            ensure();
            return Math.max(contentWidth(numLayout), contentWidth(denLayout)) + pad * 2;
        }

        private float totalHeight() {
            ensure();
            return numLayout.getHeight() + denLayout.getHeight() + pad * 2;
        }

        @Override
        public int getSize(Paint host, CharSequence text, int start, int end, Paint.FontMetricsInt fm) {
            paint.setColor(host.getColor());
            int w = (int) Math.ceil(totalWidth());
            if (fm != null) {
                float h = totalHeight();
                fm.ascent = -(int) Math.ceil(h * 0.78f);
                fm.descent = (int) Math.ceil(h * 0.32f);
                fm.top = fm.ascent;
                fm.bottom = fm.descent;
            }
            return w;
        }

        @Override
        public void draw(Canvas canvas, CharSequence text, int start, int end, float x,
                         int top, int y, int bottom, Paint host) {
            ensure();
            paint.setColor(host.getColor());
            float w = totalWidth();
            float cx = x + w / 2f;
            // 分数整体垂直居中于文本行
            float mid = y - (host.ascent() + host.descent()) / 2f;
            float blockTop = mid - totalHeight() / 2f;

            canvas.save();
            canvas.translate(cx - contentWidth(numLayout) / 2f, blockTop);
            numLayout.getPaint().setColor(host.getColor());
            numLayout.draw(canvas);
            canvas.restore();

            float lineY = blockTop + numLayout.getHeight() + pad;
            Paint rule = new Paint(host);
            rule.setStrokeWidth(Math.max(1f, paint.getTextSize() * 0.075f));
            canvas.drawLine(x + w * 0.05f, lineY, x + w * 0.95f, lineY, rule);

            canvas.save();
            canvas.translate(cx - contentWidth(denLayout) / 2f, lineY + pad);
            denLayout.getPaint().setColor(host.getColor());
            denLayout.draw(canvas);
            canvas.restore();
        }
    }
}
