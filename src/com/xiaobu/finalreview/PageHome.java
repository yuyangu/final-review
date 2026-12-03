package com.xiaobu.finalreview;

import android.app.AlertDialog;
import android.content.Context;
import android.graphics.Color;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import com.xiaobu.finalreview.core.Model;
import com.xiaobu.finalreview.core.Stats;

import java.io.File;
import java.util.List;

/**
 * 首页：三科倒计时（可改日期）+ 掌握度进度 + 刷题正确率 + 错题待练。
 */
public class PageHome {

    private final MainActivity act;
    private final Store store;
    private final ScrollView scroll;
    private final LinearLayout content;

    public PageHome(MainActivity act, Store store) {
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

        LinearLayout headRow = Ui.row(act);
        TextView title = Ui.label(act, "期末冲刺", 20, Color.parseColor("#1A2233"), true);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        headRow.addView(title, tlp);
        Button upd = Ui.button(act, "检查更新", Color.parseColor("#EDF1F8"),
                Color.parseColor("#33415C"));
        upd.setTextSize(12);
        upd.setPadding(Ui.dp(act, 12), Ui.dp(act, 6), Ui.dp(act, 12), Ui.dp(act, 6));
        upd.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                checkUpdate();
            }
        });
        headRow.addView(upd);
        content.addView(headRow);
        content.addView(Ui.label(act, "离考试越来越近啦，今天也冲一把", 12,
                Color.parseColor("#7A8399"), false));
        content.addView(gap(6));

        List<Stats.SubjectStat> stats = store.stats();
        int dueTotal = 0;
        for (Stats.SubjectStat st : stats) {
            dueTotal += st.wrongDue;
        }
        if (dueTotal > 0) {
            LinearLayout tip = Ui.card(act, Color.parseColor("#FFF3D6"));
            tip.addView(Ui.label(act, "今日待办：错题本有 " + dueTotal + " 道到期错题等你重练",
                    14, Color.parseColor("#8A6100"), true));
            content.addView(tip);
        }

        for (final Stats.SubjectStat st : stats) {
            content.addView(subjectCard(st));
        }

        LinearLayout about = Ui.card(act, Color.WHITE);
        about.addView(Ui.label(act, "小贴士", 14, Color.parseColor("#1A2233"), true));
        about.addView(Ui.label(act,
                "· 点「距考试 N 天」可以修改考试日期\n"
                        + "· 刷题答错自动进错题本，连对 3 次自动毕业\n"
                        + "· 速查页可勾选掌握知识点、翻公式卡",
                13, Color.parseColor("#5A6377"), false));
        content.addView(about);
    }

    private LinearLayout subjectCard(final Stats.SubjectStat st) {
        final Context c = act;
        int accent = safeColor(st.color);
        LinearLayout card = Ui.card(c, Color.WHITE);

        LinearLayout head = Ui.row(c);
        View dot = new View(c);
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(Ui.dp(c, 12), Ui.dp(c, 12));
        dlp.rightMargin = Ui.dp(c, 8);
        dot.setLayoutParams(dlp);
        dot.setBackground(Ui.round(accent, Ui.dp(c, 6)));
        head.addView(dot);
        head.addView(Ui.label(c, st.name, 17, Color.parseColor("#1A2233"), true));

        LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        head.setLayoutParams(hlp);

        LinearLayout countBox = Ui.row(c);
        LinearLayout.LayoutParams cb = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        countBox.addView(Ui.label(c, "", 1, 0, false), cb);
        TextView days = Ui.label(c, st.daysLeft > 0 ? "距考试 " + st.daysLeft + " 天"
                : "考试日到了", 13, Color.parseColor("#5A6377"), true);
        days.setGravity(Gravity.RIGHT);
        days.setClickable(true);
        days.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                editExamDate(st.id, st.name);
            }
        });
        LinearLayout.LayoutParams d2 = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        days.setLayoutParams(d2);
        countBox.addView(days);
        card.addView(head);
        card.addView(countBox);

        card.addView(gap(10));
        card.addView(Ui.progressBar(c, Color.parseColor("#E7EAF2"), accent,
                st.masteredPct() / 100f));
        card.addView(gap(6));
        card.addView(Ui.label(c, "知识点掌握 " + st.pointsMastered + "/" + st.pointsTotal
                        + " · 公式卡 " + st.formulasRemembered + "/" + st.formulasTotal,
                12, Color.parseColor("#5A6377"), false));
        card.addView(gap(4));
        card.addView(Ui.label(c, "刷题 " + st.answered + "/" + st.qTotal
                        + " 题，正确率 " + st.accuracyPct() + "%",
                12, Color.parseColor("#5A6377"), false));

        if (st.wrongActive > 0) {
            card.addView(gap(4));
            card.addView(Ui.label(c, "错题在册 " + st.wrongActive + " 道，到期待练 "
                    + st.wrongDue + " 道", 12, Color.parseColor("#C0392B"), false));
        }

        card.addView(gap(10));
        Button quiz = Ui.button(c, "去刷题", accent, Color.WHITE);
        quiz.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                act.openQuiz(st.id);
            }
        });
        Button wrongBtn = Ui.button(c, "错题本(" + st.wrongDue + ")",
                Color.parseColor("#EAF0FA"), Color.parseColor("#33415C"));
        wrongBtn.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                act.openWrong();
            }
        });
        card.addView(Ui.buttonRow(c, new Button[]{quiz, wrongBtn}, 10));
        return card;
    }

    private void editExamDate(final String subjectId, final String subjectName) {
        final EditText input = new EditText(act);
        input.setSingleLine(true);
        input.setHint("YYYY-MM-DD，如 2026-12-15");
        for (Model.Subject s : store.bank()) {
            if (s.id.equals(subjectId)) {
                input.setText(store.examDateOf(s));
            }
        }
        new AlertDialog.Builder(act)
                .setTitle("设置「" + subjectName + "」考试日期")
                .setView(input)
                .setPositiveButton("保存", new android.content.DialogInterface.OnClickListener() {
                    public void onClick(android.content.DialogInterface d, int w) {
                        String v = input.getText().toString().trim();
                        if (Stats.parseDate(v) != Long.MIN_VALUE) {
                            store.setExamDate(subjectId, v);
                            refresh();
                        } else {
                            Toast.makeText(act, "日期格式应为 YYYY-MM-DD", Toast.LENGTH_SHORT).show();
                        }
                    }
                })
                .setNegativeButton("取消", null)
                .show();
    }

    private static int safeColor(String hex) {
        try {
            return Color.parseColor(hex);
        } catch (Exception e) {
            return Color.parseColor("#4F8EF7");
        }
    }

    // ---------------- 检查更新 ----------------

    private void checkUpdate() {
        Toast.makeText(act, "正在检查更新…", Toast.LENGTH_SHORT).show();
        new Thread(new Runnable() {
            public void run() {
                final UpdateChecker.Info info;
                try {
                    info = UpdateChecker.fetch();
                } catch (final Exception e) {
                    act.runOnUiThread(new Runnable() {
                        public void run() {
                            Toast.makeText(act, "检查更新失败：" + e.getMessage(),
                                    Toast.LENGTH_LONG).show();
                        }
                    });
                    return;
                }
                act.runOnUiThread(new Runnable() {
                    public void run() {
                        int cur = UpdateChecker.currentCode(act);
                        String curName = UpdateChecker.currentName(act);
                        if (info.versionCode > cur) {
                            showUpdateDialog(info, curName);
                        } else {
                            Toast.makeText(act, "已是最新版本（" + curName + "）",
                                    Toast.LENGTH_SHORT).show();
                        }
                    }
                });
            }
        }).start();
    }

    private void showUpdateDialog(final UpdateChecker.Info info, String curName) {
        String note = info.note == null || info.note.trim().length() == 0
                ? "（本次未附更新说明）" : info.note;
        String msg = note + "\n\n当前版本：" + curName + " → 新版本：" + info.versionName
                + (info.size > 0 ? "\n安装包大小：" + fmtSize(info.size) : "");
        new AlertDialog.Builder(act)
                .setTitle("发现新版本 " + info.versionName)
                .setMessage(msg)
                .setPositiveButton("立即更新", new android.content.DialogInterface.OnClickListener() {
                    public void onClick(android.content.DialogInterface d, int w) {
                        downloadAndInstall(info);
                    }
                })
                .setNegativeButton("以后再说", null)
                .show();
    }

    private void downloadAndInstall(final UpdateChecker.Info info) {
        if (info.apkUrl == null || info.apkUrl.length() == 0) {
            Toast.makeText(act, "更新清单缺少下载地址", Toast.LENGTH_LONG).show();
            return;
        }
        final File out = new File(act.getCacheDir(), "FinalReview.apk");
        if (out.exists()) {
            out.delete();
        }
        final boolean[] cancelled = {false};

        LinearLayout box = Ui.column(act);
        int p = Ui.dp(act, 18);
        box.setPadding(p, p, p, p);
        final TextView txt = Ui.label(act, "准备下载…", 13, Color.parseColor("#5A6377"), false);
        final ProgressBar bar = new ProgressBar(act, null,
                android.R.attr.progressBarStyleHorizontal);
        bar.setMax(100);
        bar.setProgress(0);
        box.addView(txt);
        box.addView(bar);

        final AlertDialog dlg = new AlertDialog.Builder(act)
                .setTitle("正在下载 " + info.versionName)
                .setView(box)
                .setNegativeButton("取消", new android.content.DialogInterface.OnClickListener() {
                    public void onClick(android.content.DialogInterface d, int w) {
                        cancelled[0] = true;
                    }
                })
                .setCancelable(false)
                .show();

        new Thread(new Runnable() {
            public void run() {
                String err = null;
                try {
                    UpdateChecker.download(info.apkUrl, out, info.size,
                            new UpdateChecker.Progress() {
                                public void onProgress(final long done, final long total) {
                                    act.runOnUiThread(new Runnable() {
                                        public void run() {
                                            if (total > 0) {
                                                int pct = (int) (done * 100 / total);
                                                bar.setProgress(pct);
                                                txt.setText(fmtSize(done) + " / " + fmtSize(total)
                                                        + " · " + pct + "%");
                                            } else {
                                                txt.setText(fmtSize(done));
                                            }
                                        }
                                    });
                                }
                            },
                            new UpdateChecker.CancelCheck() {
                                public boolean cancelled() {
                                    return cancelled[0];
                                }
                            });
                } catch (Exception e) {
                    err = e.toString();
                }
                final String fe = err;
                act.runOnUiThread(new Runnable() {
                    public void run() {
                        if (fe != null) {
                            dlg.dismiss();
                            if (out.exists()) {
                                out.delete();
                            }
                            Toast.makeText(act, fe.contains("已取消") ? "已取消下载"
                                    : ("下载失败：" + fe), Toast.LENGTH_LONG).show();
                            return;
                        }
                        bar.setProgress(100);
                        txt.setText("下载完成，正在打开安装器…");
                        act.getWindow().getDecorView().postDelayed(new Runnable() {
                            public void run() {
                                dlg.dismiss();
                                try {
                                    UpdateChecker.install(act, out);
                                } catch (Exception e) {
                                    Toast.makeText(act, "无法启动安装器：" + e.getMessage(),
                                            Toast.LENGTH_LONG).show();
                                }
                            }
                        }, 500);
                    }
                });
            }
        }).start();
    }

    private static String fmtSize(long b) {
        if (b < 1024) {
            return b + " B";
        }
        if (b < 1048576) {
            return String.format(java.util.Locale.CHINA, "%.0f KB", b / 1024.0);
        }
        return String.format(java.util.Locale.CHINA, "%.1f MB", b / 1048576.0);
    }

    private View gap(int dp) {
        View v = new View(act);
        v.setLayoutParams(new LinearLayout.LayoutParams(1, Ui.dp(act, dp)));
        return v;
    }
}
