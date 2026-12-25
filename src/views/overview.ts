import { S, currentSubjectId } from "../state";
import { icon, esc } from "../ui";
import { bankCounts, examCountdown, examDateOf, formatWhen } from "../domain";

function ringStyle(pct: number): string {
  const p = Math.max(0, Math.min(100, Math.round(pct)));
  return `background:conic-gradient(var(--primary) ${p * 3.6}deg, var(--primary-soft) 0deg)`;
}

function focusCard(): string {
  const sh = S.shuyuan;
  const draft = sh.papers.find((p) => p.status !== "submitted");
  const totals = S.study?.overview?.totals || {};
  const due = Number(totals.wrongDue ?? S.study?.overview?.wrong?.due ?? 0) || 0;
  if (draft) {
    return `<section class="card focus-card">
      <div class="focus-top"><span class="focus-kicker">${icon("clock", 15)} 接着上次</span><span class="chip chip-soft">草稿</span></div>
      <h3>${esc(draft.templateName || "数苑自主训练")}</h3>
      <p class="focus-desc">上次的卷子还留着，回去把没写完的题接着做完。</p>
      <div class="focus-meta">
        <span>${icon("quiz", 15)} ${esc(draft.questionCount ?? "—")} 题</span>
        <span>${icon("target", 15)} ${esc(draft.totalScore ?? "—")} 分</span>
        <span>${icon("calendar", 15)} ${esc(formatWhen(draft.createdAt))}</span>
      </div>
      <a class="btn btn-primary focus-btn" href="#/shuyuan/paper/${encodeURIComponent(String(draft.logId))}">继续作答 ${icon("arrowRight", 17)}</a>
    </section>`;
  }
  if (due > 0) {
    return `<section class="card focus-card">
      <div class="focus-top"><span class="focus-kicker">${icon("target", 15)} 今日优先</span><span class="chip chip-amber">${due} 题待练</span></div>
      <h3>先把到期的错题清一清。</h3>
      <p class="focus-desc">间隔重现比反复刷新题更省时间，答对 3 次就能从错题本毕业。</p>
      <div class="focus-meta"><span>${icon("wrong", 15)} ${due} 道到期</span><span>${icon("refresh", 15)} 1 → 2 → 4 → 7 → 15 天</span></div>
      <a class="btn btn-primary focus-btn" href="#/finals/wrong">开始重练 ${icon("arrowRight", 17)}</a>
    </section>`;
  }
  const subject = S.study?.bank.subjects.find((s) => s.id === currentSubjectId());
  return `<section class="card focus-card">
    <div class="focus-top"><span class="focus-kicker">${icon("play", 15)} 现在开始</span><span class="chip chip-soft">${esc(subject?.name || "今日计划")}</span></div>
    <h3>用几道题，把状态找回来。</h3>
    <p class="focus-desc">按章节刷一轮，答错自动收入错题本；每个选项、每道解析都有公式渲染。</p>
    <div class="focus-meta"><span>${icon("quiz", 15)} 按科 / 按章</span><span>${icon("sparkles", 15)} 自动判分</span></div>
    <a class="btn btn-primary focus-btn" href="#/finals/quiz">去刷题 ${icon("arrowRight", 17)}</a>
  </section>`;
}

function statCards(): string {
  const totals = S.study?.overview?.totals || {};
  const pctMastered = Number(totals.masteredPct ?? 0) || 0;
  const pctAcc = Number(totals.accuracyPct ?? 0) || 0;
  const due = Number(totals.wrongDue ?? 0) || 0;
  const activeWrong = Number(totals.wrongActive ?? 0) || 0;
  const fTotal = Number(totals.formulasTotal ?? 0) || 0;
  const fRemembered = Number(totals.formulasRemembered ?? 0) || 0;
  const fPct = fTotal ? Math.round(fRemembered * 100 / fTotal) : 0;
  const cards = [
    {
      href: "#/finals/lookup", tone: "blue", ico: "target", label: "掌握进度", value: `${pctMastered}<small>%</small>`,
      foot: `${Number(totals.pointsMastered ?? 0)} / ${Number(totals.pointsTotal ?? 0)} 个知识点`, pct: pctMastered
    },
    {
      href: "#/finals/quiz", tone: "teal", ico: "chart", label: "刷题正确率", value: `${pctAcc}<small>%</small>`,
      foot: `${Number(totals.correctDistinct ?? 0)} / ${Number(totals.answered ?? 0)} 题最近答对`, pct: pctAcc
    },
    {
      href: "#/finals/wrong", tone: "amber", ico: "wrong", label: "错题待练", value: `${due}<small>题</small>`,
      foot: `共 ${activeWrong} 道未掌握错题`, pct: activeWrong ? Math.round(due * 100 / Math.max(1, activeWrong)) : 0
    },
    {
      href: "#/finals/cards", tone: "purple", ico: "cards", label: "速记进度", value: `${fRemembered}<small>/${fTotal}</small>`,
      foot: `公式卡已记住 ${fPct}%`, pct: fPct
    }
  ];
  return `<div class="stat-grid">` + cards.map((c) =>
    `<a class="stat-card card" href="${c.href}">
      <div class="stat-top"><span class="stat-ico tone-${c.tone}">${icon(c.ico, 20)}</span><span class="stat-link">${icon("arrowRight", 16)}</span></div>
      <span class="stat-label">${c.label}</span>
      <b class="stat-value">${c.value}</b>
      <div class="bar"><i style="width:${Math.max(0, Math.min(100, c.pct))}%"></i></div>
      <small class="stat-foot">${esc(c.foot)}</small>
    </a>`
  ).join("") + `</div>`;
}

function heroCard(): string {
  const bank = S.study!.bank;
  const ov = S.study!.overview;
  const rows = bank.subjects.map((sub) => {
    const date = examDateOf(ov, sub, sub.id);
    const cd = examCountdown(date);
    return { sub, date, cd };
  });
  const ordered = rows.slice().sort((a, b) => {
    const rank = (x: string) => (x === "future" ? 0 : x === "today" ? 1 : x === "past" ? 2 : 3);
    if (rank(a.cd.state) !== rank(b.cd.state)) return rank(a.cd.state) - rank(b.cd.state);
    if (a.cd.state === "future") return a.cd.days - b.cd.days;
    return String(b.date).localeCompare(String(a.date));
  });
  const near = ordered[0];
  const future = rows.filter((r) => r.cd.state === "future").sort((a, b) => a.cd.days - b.cd.days);
  const upcoming = future.length ? future : rows.filter((r) => r.cd.state === "today");
  const hasUpcoming = upcoming.length > 0;
  const cd = near?.cd || { state: "unknown", label: "待定", days: 0 };
  const label = cd.state === "future"
    ? `<span class="cd-prefix">D-</span>${cd.days}<span class="cd-unit">天</span>`
    : cd.state === "today" ? `今天<span class="cd-unit">考试</span>`
    : cd.state === "past" ? `已结束` : `待定`;
  const nextExams = ordered.slice(1, 4).map((r) =>
    `<span class="hero-mini"><i style="background:${esc(r.sub.color || "#fff")}"></i>${esc(r.sub.name)}<b>${esc(r.cd.label)}</b></span>`
  ).join("");
  return `<section class="hero-card">
    <div class="hero-orbit hero-orbit-a"></div>
    <div class="hero-orbit hero-orbit-b"></div>
    <div class="hero-content">
      <div class="hero-topline"><span class="hero-pulse"></span>${hasUpcoming ? "最近一场考试" : "考试安排"}</div>
      <div class="hero-main">
        <div class="hero-countdown ${cd.state === "past" || cd.state === "unknown" ? "is-small" : ""}">${label}</div>
        <div class="hero-subject">
          <span class="hero-eyebrow">${hasUpcoming ? "NEXT EXAM" : "EXAM SCHEDULE"}</span>
          <h2>${esc(near?.sub.name || "还没有科目")}</h2>
          <p>${near ? `${icon("calendar", 15)} ${esc(near.date || "待定")} · ${esc(({ future: "距离考试", today: "今天开考", past: "考试日已过", unknown: "日期待定" } as Record<string, string>)[cd.state] || "")}` : "在题库加载后显示考试倒计时"}</p>
        </div>
      </div>
      <div class="hero-bottom">
        <div class="hero-minis">${nextExams || `<span class="hero-mini">${icon("calendar", 14)} ${esc(bank.subjects.length)} 门课程</span>`}</div>
        <button type="button" class="hero-edit" data-act="open-exam-modal">${icon("calendar", 15)} 调整考期</button>
      </div>
    </div>
  </section>`;
}

function subjectCard(): string {
  const bank = S.study!.bank;
  const ov = S.study!.overview;
  const counts = bankCounts(bank);
  const rows = bank.subjects.map((sub) => {
    const st = ov.subjects.find((x: any) => x.id === sub.id) || {};
    const date = examDateOf(ov, sub, sub.id);
    const cd = examCountdown(date);
    const pct = Math.max(0, Math.min(100, Number(st.masteredPct ?? 0) || 0));
    return `<button type="button" class="subject-row" data-act="jump-subject" data-id="${esc(sub.id)}" data-to="finals/lookup">
      <span class="subject-symbol" style="background:${esc(sub.color || "#2f6fed")}20;color:${esc(sub.color || "#2f6fed")}">${esc(String(sub.name || "?").slice(0, 1))}</span>
      <span class="subject-main">
        <span class="subject-line"><b>${esc(sub.name)}</b><small>${esc(date)} · ${esc(cd.label)}</small></span>
        <span class="bar bar-subject"><i style="width:${pct}%;background:${esc(sub.color || "#2f6fed")}"></i></span>
        <span class="subject-sub">${esc(Number(st.pointsMastered ?? 0))} / ${esc(Number(st.pointsTotal ?? 0))} 知识点 · 正确率 ${esc(Number(st.accuracyPct ?? 0))}%${Number(st.wrongDue ?? 0) > 0 ? ` · <em>${esc(Number(st.wrongDue))} 题待练</em>` : ""}</span>
      </span>
      <span class="subject-pct" style="color:${esc(sub.color || "#2f6fed")}">${pct}%</span>
      ${icon("chevronRight", 18, "subject-go")}
    </button>`;
  }).join("");
  return `<section class="card subject-card">
    <div class="card-head">
      <div><p class="eyebrow">STUDY MAP</p><h2>五科复习进度</h2></div>
      <span class="card-note">${counts.chapters} 章 · ${counts.points} 知识点 · ${counts.questions} 题</span>
    </div>
    <div class="subject-list">${rows || `<div class="empty-inline">题库暂无科目</div>`}</div>
  </section>`;
}

function quickCard(): string {
  const entries = [
    { href: "#/finals/lookup", ico: "lookup", label: "速查知识点", desc: "章 / 公式 / 掌握勾选", tone: "blue" },
    { href: "#/finals/quiz", ico: "quiz", label: "整科刷题", desc: "按科或按章练", tone: "teal" },
    { href: "#/finals/wrong", ico: "wrong", label: "错题重练", desc: "间隔重现直到毕业", tone: "amber" },
    { href: "#/finals/cards", ico: "cards", label: "速记卡", desc: "翻面记住公式", tone: "purple" },
    { href: "#/shuyuan/build", ico: "edit", label: "数苑组卷", desc: "按考点模板抽题", tone: "blue" },
    { href: "#/profile", ico: "cloud", label: "同步与备份", desc: "WebDAV / 本地备份", tone: "teal" }
  ];
  return `<section class="card quick-card">
    <div class="card-head"><div><p class="eyebrow">SHORTCUTS</p><h2>快捷入口</h2></div></div>
    <div class="quick-grid">${entries.map((e) =>
      `<a class="quick-tile" href="${e.href}">
        <span class="quick-ico tone-${e.tone}">${icon(e.ico, 19)}</span>
        <span class="quick-copy"><b>${e.label}</b><small>${e.desc}</small></span>
        ${icon("chevronRight", 16, "quick-arrow")}
      </a>`
    ).join("")}</div>
  </section>`;
}

function shuyuanCard(): string {
  const sh = S.shuyuan;
  const boot = sh.boot;
  const authOk = !!boot?.auth?.ok;
  const demo = !!boot?.demo;
  const draft = sh.papers.find((p) => p.status !== "submitted");
  let body = "";
  if (!boot) {
    body = `<p class="muted-text">正在读取数苑登录状态…</p>`;
  } else if (sh.error && !authOk) {
    body = `<div class="inline-alert"><span>${esc(sh.error)}</span><button class="btn btn-ghost btn-sm" data-act="shy-refresh">重试</button></div>`;
  } else if (!authOk) {
    body = `<p class="shy-desc">登录后可以按自己的考点模板智能组卷、记录每次训练；没有账号也能先体验离线演示。</p>
      <div class="btn-row"><a class="btn btn-primary btn-sm" href="#/shuyuan/login">${icon("login", 16)} 登录数苑</a><button type="button" class="btn btn-ghost btn-sm" data-act="shy-demo-start">${icon("sparkles", 16)} 离线演示</button></div>`;
  } else if (draft) {
    body = `<div class="mini-draft">
        <div class="mini-draft-ico">${icon("edit", 19)}</div>
        <div class="mini-draft-copy"><small>最近草稿 · ${esc(formatWhen(draft.createdAt))}</small><b>${esc(draft.templateName || "数苑自主训练")}</b><span>${esc(draft.questionCount ?? "—")} 题 · ${esc(draft.totalScore ?? "—")} 分</span></div>
        <a class="btn btn-primary btn-sm" href="#/shuyuan/paper/${encodeURIComponent(String(draft.logId))}">继续做 ${icon("arrowRight", 15)}</a>
      </div>
      <div class="shy-stats"><span>${icon("grid", 15)} ${boot.templates.length} 个模板</span><span>${icon("clock", 15)} ${sh.papers.length} 份答卷</span>${demo ? `<span class="chip chip-amber">离线演示</span>` : ""}</div>`;
  } else {
    body = `<p class="shy-desc">账号已连接，挑一个考点模板就能生成新卷。模板、草稿和作答图片都保存在本机。</p>
      <div class="shy-stats"><span>${icon("grid", 15)} ${boot.templates.length} 个模板</span><span>${icon("clock", 15)} ${sh.papers.length} 份答卷</span>${demo ? `<span class="chip chip-amber">离线演示</span>` : ""}</div>
      <div class="btn-row"><a class="btn btn-primary btn-sm" href="#/shuyuan/build">${icon("edit", 16)} 去组卷</a><a class="btn btn-ghost btn-sm" href="#/shuyuan/records">看训练记录</a></div>`;
  }
  return `<section class="card shy-home-card">
    <div class="card-head">
      <div class="card-title-row"><span class="card-ico tone-blue">${icon("shuyuan", 20)}</span><div><p class="eyebrow">SHUYUAN</p><h2>数苑自主训练</h2></div></div>
      <span class="chip ${demo ? "chip-amber" : authOk ? "chip-green" : "chip-plain"}">${demo ? "离线演示" : authOk ? "已连接" : "未登录"}</span>
    </div>
    ${body}
  </section>`;
}

function syncCard(): string {
  if (S.shuyuan.boot?.demo) {
    return `<section class="card sync-home-card">
      <div class="card-head">
        <div class="card-title-row"><span class="card-ico tone-teal">${icon("cloud", 20)}</span><div><p class="eyebrow">WEBDAV SYNC</p><h2>云端同步</h2></div></div>
        <span class="chip chip-amber">演示中隐藏</span>
      </div>
      <div class="sync-mini"><div class="sync-kv"><span>状态</span><b>离线演示中不显示真实同步配置、远程目录与同步记录；退出演示后恢复。</b></div></div>
    </section>`;
  }
  const bundle = S.app.sync;
  const cfg = bundle?.config;
  const st = bundle?.status || {};
  const configured = !!cfg?.url;
  const conflicts = Array.isArray(st.conflicts) ? st.conflicts.length : 0;
  const lastAt = st.last_sync_at || st.lastSyncAt;
  const err = S.app.syncError || st.last_error;
  return `<section class="card sync-home-card">
    <div class="card-head">
      <div class="card-title-row"><span class="card-ico tone-teal">${icon("cloud", 20)}</span><div><p class="eyebrow">WEBDAV SYNC</p><h2>云端同步</h2></div></div>
      <span class="chip ${err ? "chip-red" : configured ? "chip-green" : "chip-plain"}">${err ? "同步异常" : configured ? (cfg?.auto_sync ? "自动同步" : "手动同步") : "未配置"}</span>
    </div>
    <div class="sync-mini">
      <div class="sync-kv"><span>状态</span><b>${configured ? (err ? esc(String(err).slice(0, 80)) : lastAt ? `上次同步 ${esc(formatWhen(lastAt))}` : "配置已保存，尚未同步") : "填写 WebDAV 后可在多台设备间同步学习进度"}</b></div>
      ${configured ? `<div class="sync-kv"><span>远程目录</span><b>${esc(cfg?.remote_path || "/FinalReview/")}</b></div>` : ""}
      ${conflicts > 0 ? `<div class="inline-alert is-warn">${icon("alert", 15)} 有 ${conflicts} 个冲突文件待核对，请到「我的」查看。</div>` : ""}
      ${S.app.syncError ? `<div class="inline-alert is-warn">${esc(S.app.syncError)}</div>` : ""}
    </div>
    <div class="btn-row">
      ${configured ? `<button type="button" class="btn btn-soft btn-sm" data-act="sync-now" ${S.app.syncBusy ? "disabled" : ""}>${icon("refresh", 15)} ${S.app.syncBusy ? "同步中…" : "立即同步"}</button>` : ""}
      <a class="btn btn-ghost btn-sm" href="#/profile">同步设置 ${icon("arrowRight", 15)}</a>
    </div>
  </section>`;
}

function skeleton(): string {
  return `<div class="page-skeleton" aria-label="正在加载总览">
    <div class="skeleton sk-title"></div><div class="skeleton sk-sub"></div>
    <div class="sk-grid"><div class="skeleton sk-hero"></div><div class="skeleton sk-hero-sm"></div></div>
    <div class="sk-stats">${Array.from({ length: 4 }, () => '<div class="skeleton sk-stat"></div>').join("")}</div>
    <div class="skeleton sk-list"></div>
  </div>`;
}

export function renderOverview(): string {
  if (!S.study) {
    if (S.studyError) {
      return `<section class="error-state card">
        <div class="error-mark">${icon("alert", 28)}</div>
        <h2>学习数据暂时没读出来</h2>
        <p>${esc(S.studyError)}</p>
        <button type="button" class="btn btn-primary" data-act="load-study">${icon("refresh", 17)} 重新读取</button>
      </section>`;
    }
    return skeleton();
  }
  const bank = S.study.bank;
  const now = new Date();
  const hour = now.getHours();
  const greet = hour < 6 ? "夜深了" : hour < 12 ? "上午好" : hour < 18 ? "下午好" : "晚上好";
  const dateLine = `${now.getMonth() + 1} 月 ${now.getDate()} 日 · 周${["日", "一", "二", "三", "四", "五", "六"][now.getDay()]}`;
  const counts = bankCounts(bank);
  return `<div class="overview-page">
    <header class="page-head overview-head">
      <div class="page-head-copy">
        <p class="eyebrow">OVERVIEW · ${esc(dateLine)}</p>
        <h1>${greet}，把重点练成分数。</h1>
        <p class="lead">${counts.subjects} 科 · ${counts.chapters} 章 · ${counts.points} 个知识点 · ${counts.questions} 道题，都在这一张学习台里。</p>
      </div>
      <div class="page-actions">
        <a class="btn btn-primary" href="#/finals/quiz">${icon("play", 17)} 开始刷题</a>
        <a class="btn btn-ghost" href="#/finals/lookup">${icon("lookup", 17)} 看速查</a>
      </div>
    </header>
    ${S.studyError ? `<div class="alert alert-warn">${icon("alert", 18)} 显示的是缓存数据：${esc(S.studyError)} <button class="link-btn" data-act="load-study">重试</button></div>` : ""}
    <div class="overview-top">
      ${heroCard()}
      ${focusCard()}
    </div>
    ${statCards()}
    <div class="overview-lower">
      <div class="overview-col">
        ${subjectCard()}
        ${shuyuanCard()}
      </div>
      <div class="overview-col">
        ${quickCard()}
        ${syncCard()}
      </div>
    </div>
  </div>`;
}
