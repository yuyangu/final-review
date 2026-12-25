import { S, currentSubjectId, type Route } from "../state";
import { esc, icon } from "../ui";
import { examCountdown, examDateOf, chaptersOf, questionsOf, allPoints, allFormulas } from "../domain";

export function brandMark(size = 36): string {
  return `<span class="brand-mark" style="width:${size}px;height:${size}px" aria-hidden="true">` +
    `<svg viewBox="0 0 32 32" width="${Math.round(size * 0.6)}" height="${Math.round(size * 0.6)}" fill="none">` +
      `<path d="M7 8.5c3.2-1.3 6-1.2 9 .8 3-2 5.8-2.1 9-.8v15c-3.2-1.2-6-1.1-9 .9-3-2-5.8-2.1-9-.9v-15Z" fill="currentColor" opacity=".95"/>` +
      `<path d="M16 9.3v15" stroke="#fff" stroke-width="1.8" stroke-linecap="round"/>` +
      `<path d="M10.2 12.8c1.4-.2 2.6.1 3.6.7M10.2 16.4c1.4-.2 2.6.1 3.6.7M18.2 13.5c1-.6 2.2-.9 3.6-.7M18.2 17.1c1-.6 2.2-.9 3.6-.7" stroke="#fff" stroke-width="1.4" stroke-linecap="round" opacity=".86"/>` +
    `</svg></span>`;
}

const NAV: { key: "overview" | "finals" | "shuyuan" | "assignments" | "profile"; href: string; label: string; icon: string; desc: string }[] = [
  { key: "overview", href: "#/overview", label: "总览", icon: "overview", desc: "今日学习台" },
  { key: "finals", href: "#/finals/lookup", label: "期末", icon: "finals", desc: "速查 · 刷题 · 错题" },
  { key: "shuyuan", href: "#/shuyuan/build", label: "数苑", icon: "shuyuan", desc: "组卷与自主训练" },
  { key: "assignments", href: "#/assignments", label: "作业", icon: "book", desc: "课程作业导入与作答" },
  { key: "profile", href: "#/profile", label: "我的", icon: "profile", desc: "账号 · 同步 · 备份" }
];

function activeKey(route: Route): string {
  return route.main;
}

export function sidebarHtml(route: Route): string {
  const active = activeKey(route);
  const b = S.study ? S.study.bank : null;
  const bankLine = b ? `${b.subjects.length} 科 · ${b.questions.length} 题` : "正在读取题库";
  const nav = NAV.map((n) =>
    `<a class="nav-item ${active === n.key ? "is-active" : ""}" href="${n.href}" ${active === n.key ? 'aria-current="page"' : ""}>` +
      `<span class="nav-ico">${icon(n.icon, 20)}</span>` +
      `<span class="nav-copy"><b>${n.label}</b><small>${n.desc}</small></span>` +
      (n.key === "finals" && S.ui.wrongData.dueCount > 0 ? `<span class="nav-dot">${S.ui.wrongData.dueCount}</span>` : "") +
    `</a>`
  ).join("");
  const ok = S.study && !S.studyError;
  return `<aside class="sidebar">
    <a class="brand" href="#/overview" aria-label="FinalReview 总览">
      ${brandMark(38)}
      <span class="brand-text"><b>FinalReview</b><small>期末冲刺 · 学习台</small></span>
    </a>
    <div class="side-label">学习空间</div>
    <nav class="side-nav" aria-label="主导航">${nav}</nav>
    <div class="side-spacer"></div>
    <div class="side-card">
      <div class="side-card-head">
        <span class="status-dot ${ok ? "is-on" : S.studyError ? "is-err" : ""}"></span>
        <b>${ok ? "本地学习数据已就绪" : S.studyError ? "题库读取异常" : "正在准备学习台"}</b>
      </div>
      <p>${esc(bankLine)} · 离线可用</p>
      <div class="side-card-foot">
        <span>v${esc(S.app.info?.version || "2.0.1")}</span>
        <a href="#/profile">数据与同步 ${icon("arrowRight", 14)}</a>
      </div>
    </div>
  </aside>`;
}

function crumbFor(route: Route): string {
  if (route.main === "overview") return "总览";
  if (route.main === "finals") {
    return "期末 · " + ({ lookup: "速查", quiz: "刷题", wrong: "错题本", cards: "速记卡" } as Record<string, string>)[route.sub];
  }
  if (route.main === "profile") return "我的与设置";
  if (route.main === "assignments") {
    return "作业 · " + ({ list: "作业中心", import: "导入作业", quiz: "作业作答" } as Record<string, string>)[route.sub];
  }
  return "数苑 · " + ({
    build: "组卷", records: "训练记录", templates: "考点模板", settings: "数苑设置",
    login: "登录数苑", editor: "编辑模板", paper: "试卷作答", record: "记录详情"
  } as Record<string, string>)[route.sub];
}

export function shuyuanStatusChip(compact = false): string {
  const boot = S.shuyuan.boot;
  if (!boot) return `<span class="top-chip"><span class="status-dot"></span>${compact ? "" : "<span>数苑读取中</span>"}</span>`;
  if (boot.demo) {
    return `<a class="top-chip is-demo" href="#/shuyuan/settings" title="离线演示模式">${icon("sparkles", 16)}<span>离线演示</span></a>`;
  }
  if (boot.auth?.ok) {
    const name = boot.auth.user?.userName || boot.savedUser || "已连接";
    return `<a class="top-chip is-online" href="#/shuyuan/settings" title="数苑已连接">${icon("checkCircle", 16)}<span>${esc(compact ? "数苑" : "数苑 · " + name)}</span></a>`;
  }
  return `<a class="top-chip is-offline" href="#/shuyuan/login" title="去登录数苑">${icon("login", 16)}<span>去登录数苑</span></a>`;
}

export function topbarHtml(route: Route): string {
  const sync = S.app.sync;
  const configured = !!sync?.config?.url;
  const syncErr = sync?.status?.last_error;
  const syncTitle = !configured ? "云同步尚未配置" : syncErr ? "最近同步失败" : "云同步";
  return `<header class="topbar">
    <div class="topbar-left">
      <a class="mobile-brand" href="#/overview">${brandMark(30)}<b>FinalReview</b></a>
      <div class="crumb"><span>学习台</span><i>/</i><b>${esc(crumbFor(route))}</b></div>
    </div>
    <div class="topbar-right">
      ${shuyuanStatusChip()}
      <a class="top-chip top-sync ${configured ? (syncErr ? "is-warn" : "is-soft") : ""}" href="#/profile" title="${esc(syncTitle)}">
        ${icon("cloud", 16)}<span>${configured ? (syncErr ? "同步异常" : "云同步") : "同步未配置"}</span>
      </a>
    </div>
  </header>`;
}

export function bottomNavHtml(route: Route): string {
  const active = activeKey(route);
  return `<nav class="bottom-nav" aria-label="底部导航">` +
    NAV.map((n) =>
      `<a class="bottom-item ${active === n.key ? "is-active" : ""}" href="${n.href}" ${active === n.key ? 'aria-current="page"' : ""}>` +
        `<span class="bottom-ico">${icon(n.icon, 21)}${n.key === "finals" && S.ui.wrongData.dueCount > 0 ? '<i class="bottom-dot"></i>' : ""}</span>` +
        `<span>${n.label}</span>` +
      `</a>`
    ).join("") +
  `</nav>`;
}

export function pageHead(opts: { eyebrow?: string; title: string; desc?: string; actions?: string; cls?: string }): string {
  return `<header class="page-head ${opts.cls || ""}">
    <div class="page-head-copy">
      ${opts.eyebrow ? `<p class="eyebrow">${esc(opts.eyebrow)}</p>` : ""}
      <h1>${esc(opts.title)}</h1>
      ${opts.desc ? `<p class="lead">${opts.desc}</p>` : ""}
    </div>
    ${opts.actions ? `<div class="page-actions">${opts.actions}</div>` : ""}
  </header>`;
}

export function subjectStrip(selectedId?: string): string {
  const bank = S.study?.bank;
  if (!bank || !bank.subjects.length) return "";
  const id = selectedId ?? currentSubjectId();
  return `<div class="subject-strip" role="tablist" aria-label="选择科目">` +
    bank.subjects.map((sub) => {
      const date = examDateOf(S.study?.overview || null, sub, sub.id);
      const cd = examCountdown(date);
      return `<button type="button" role="tab" aria-selected="${sub.id === id}" class="subject-pill ${sub.id === id ? "is-active" : ""}" data-act="select-subject" data-id="${esc(sub.id)}">` +
        `<span class="subject-dot" style="background:${esc(sub.color || "#2f6fed")}"></span>` +
        `<span class="subject-pill-text"><b>${esc(sub.name)}</b><small>${esc(cd.label)}</small></span>` +
      `</button>`;
    }).join("") +
  `</div>`;
}

export function finalsTabs(active: string): string {
  const bank = S.study?.bank;
  const sid = currentSubjectId();
  const qCount = bank ? questionsOf(bank, sid).length : 0;
  const pCount = bank ? allPoints(bank, sid).length : 0;
  const cCount = bank ? allFormulas(bank, sid).length : 0;
  const wrongCount = S.ui.wrongScope === "all"
    ? Number(S.study?.overview?.totals?.wrongActive ?? S.ui.wrongData.activeCount ?? 0)
    : Number(S.study?.overview?.wrong?.bySubject?.[sid] ?? S.ui.wrongData.activeCount ?? 0);
  const tabs: { key: string; label: string; ico: string; count?: number; badgeClass?: string }[] = [
    { key: "lookup", label: "速查", ico: "lookup", count: pCount },
    { key: "quiz", label: "刷题", ico: "quiz", count: qCount },
    { key: "wrong", label: "错题", ico: "wrong", count: wrongCount > 0 ? wrongCount : undefined, badgeClass: "is-hot" },
    { key: "cards", label: "速记", ico: "cards", count: cCount }
  ];
  return `<nav class="tabs" aria-label="期末板块">` +
    tabs.map((t) =>
      `<a class="tab ${active === t.key ? "is-active" : ""}" href="#/finals/${t.key}" ${active === t.key ? 'aria-current="page"' : ""}>` +
        icon(t.ico, 17) + `<span>${t.label}</span>` +
        (t.count != null ? `<em class="${t.badgeClass || ""}">${t.count}</em>` : "") +
      `</a>`
    ).join("") +
  `</nav>`;
}

export function shuyuanTabs(active: string): string {
  const tabs = [
    { key: "build", label: "组卷", ico: "edit" },
    { key: "records", label: "记录", ico: "clock" },
    { key: "templates", label: "模板", ico: "grid" },
    { key: "settings", label: "设置", ico: "settings" }
  ];
  return `<nav class="tabs" aria-label="数苑板块">` +
    tabs.map((t) =>
      `<a class="tab ${active === t.key ? "is-active" : ""}" href="#/shuyuan/${t.key}" ${active === t.key ? 'aria-current="page"' : ""}>` +
        icon(t.ico, 17) + `<span>${t.label}</span>` +
      `</a>`
    ).join("") +
  `</nav>`;
}

export function demoRibbon(): string {
  const boot = S.shuyuan.boot;
  if (!boot?.demo) return "";
  return `<div class="demo-ribbon">
    <span class="demo-ribbon-ico">${icon("sparkles", 18)}</span>
    <span class="demo-ribbon-text"><b>离线演示模式</b><span>正在使用虚构演示数据，不读取真实账号信息，组卷、作答与提交都不会联网。</span></span>
    <a href="#/shuyuan/settings">切换设置 ${icon("arrowRight", 14)}</a>
  </div>`;
}
