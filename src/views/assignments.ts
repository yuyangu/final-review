import { S, go } from "../state";
import type { AnyObj } from "../types";
import {
  assignmentAnswer, assignmentBootstrap, assignmentDelete, assignmentFetchOnline, assignmentParseText,
  assignmentParseUpload, assignmentReset, assignmentSave, assignmentSelf, errorText, onlineLoginCookie,
  onlineLoginPassword, onlineQrcodePoll, onlineQrcodeStart, openExternal, studyAddSnapshot
} from "../api";
import { confirmDialog, esc, icon, showModal, toast } from "../ui";
import { renderRichText } from "../math";
import { normalizeStudyState } from "../domain";
import { pageHead } from "./shell";

/* ---------------- 基础工具 ---------------- */

const TYPE_OPTIONS: Array<[string, string]> = [
  ["choice", "选择题"],
  ["tf", "判断题"],
  ["blank", "填空题"],
  ["short", "解答 / 编程题"]
];

function normType(raw: unknown): string {
  const s = String(raw || "").toLowerCase();
  if (s === "choice" || s === "single" || s === "multiple" || s === "multi") return "choice";
  if (s === "tf" || s === "judge") return "tf";
  if (s === "blank" || s === "fill") return "blank";
  return "short";
}

function typeLabel(type: string): string {
  return TYPE_OPTIONS.find((x) => x[0] === type)?.[1] || "解答 / 编程题";
}

function letterOf(idx: number): string {
  return idx >= 0 && idx < 26 ? String.fromCharCode(65 + idx) : "";
}

function letterIndex(raw: unknown): number {
  const s = String(raw ?? "").trim();
  if (!s) return -1;
  const m = s.match(/(?:^|[\s:：【（(])([A-Ha-h])(?:[.．、:：\s）)]|$)/);
  if (m) return m[1].toUpperCase().charCodeAt(0) - 65;
  if (/^[A-Ha-h]$/.test(s)) return s.toUpperCase().charCodeAt(0) - 65;
  const n = Number(s);
  if (Number.isInteger(n) && n >= 0) return n;
  return -1;
}

function deriveChoiceIndex(q: AnyObj): number {
  const opts = Array.isArray(q.opts) ? q.opts : [];
  if (typeof q.ans === "number" && q.ans >= 0 && q.ans < opts.length) return q.ans;
  const idx = letterIndex(q.ansText);
  return idx >= 0 && idx < opts.length ? idx : -1;
}

function tfDisplay(q: AnyObj): string {
  const t = String(q.ansText ?? "").trim().toLowerCase();
  if (q.ans === true || ["对", "正确", "√", "✓", "true", "t", "是", "yes", "y", "1"].includes(t)) return "对";
  if (q.ans === false || ["错", "错误", "×", "✗", "x", "false", "f", "否", "no", "n", "0"].includes(t)) return "错";
  if (t.startsWith("对") || t.startsWith("正确") || t.startsWith("√")) return "对";
  if (t.startsWith("错") || t.startsWith("错误") || t.startsWith("×")) return "错";
  return "";
}

function progressOf(asg: AnyObj, qid: string): AnyObj | null {
  const p = asg.progress && typeof asg.progress === "object" ? asg.progress : {};
  const v = p[qid];
  return v && typeof v === "object" ? v : null;
}

function isPendingSelf(prog: AnyObj | null): boolean {
  if (!prog) return false;
  if (prog.pendingSelf === true) return true;
  return prog.pendingSelf == null && prog.correct == null;
}

function statsOf(asg: AnyObj): { total: number; answered: number; correct: number; wrong: number; pending: number } {
  const qs: AnyObj[] = Array.isArray(asg.questions) ? asg.questions : [];
  let answered = 0, correct = 0, wrong = 0, pending = 0;
  for (const q of qs) {
    const p = progressOf(asg, String(q.id || ""));
    if (!p) continue;
    answered++;
    if (isPendingSelf(p)) pending++;
    else if (p.correct === true) correct++;
    else wrong++;
  }
  return { total: qs.length, answered, correct, wrong, pending };
}

function pct(n: number, d: number): number {
  if (!d) return 0;
  return Math.max(0, Math.min(100, Math.round((n / d) * 100)));
}

function findAssignment(id: string): AnyObj | null {
  return (S.assignments.list || []).find((x) => String(x.id || "") === id) || null;
}

function platformOf(id: string): AnyObj {
  return (S.assignments.platforms || []).find((p) => p.id === id) || {};
}

function shortDate(raw: unknown): string {
  const s = String(raw || "").trim();
  if (!s) return "";
  return s.replace(/^(\d{4}-\d{2}-\d{2})\s+(\d{2}:\d{2}):\d{2}$/, "$1 $2");
}

function dueLabel(raw: unknown): { text: string; overdue: boolean } {
  const s = String(raw || "").trim();
  if (!s) return { text: "", overdue: false };
  const t = Date.parse(s.replace(" ", "T"));
  if (isNaN(t)) return { text: shortDate(s), overdue: false };
  const now = Date.now();
  return { text: shortDate(s), overdue: now > t };
}

function setDraftError(msg: string): void {
  S.assignments.draftError = msg;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

function scrollToDraft(): void {
  window.setTimeout(() => {
    const el = document.getElementById("asg-draft");
    if (el) { try { el.scrollIntoView({ behavior: "smooth", block: "start" }); } catch { /* ignore */ } }
  }, 80);
}

function normalizeDraft(raw: AnyObj): AnyObj {
  const d: AnyObj = raw && typeof raw === "object" ? raw : {};
  if (!Array.isArray(d.questions)) d.questions = [];
  d.title = String(d.title ?? "");
  d.course = String(d.course ?? "");
  d.dueDate = String(d.dueDate ?? "");
  d.source = String(d.source ?? "");
  d.platform = String(d.platform ?? "local");
  d.platformName = String(d.platformName ?? "");
  d.warnings = Array.isArray(d.warnings) ? d.warnings.filter((x: unknown) => typeof x === "string") : [];
  for (const q of d.questions) {
    if (!q || typeof q !== "object") continue;
    q.type = normType(q.type);
    q.stem = String(q.stem ?? "");
    q.exp = String(q.exp ?? "");
    q.ansText = String(q.ansText ?? "");
    if (!Array.isArray(q.opts)) q.opts = [];
    if (q.type !== "choice") q.opts = [];
    if (q.type === "tf") q.ansText = tfDisplay(q);
  }
  return d;
}

function resetQuizState(id: string): void {
  const a = S.assignments;
  a.quizId = id;
  a.quizIndex = 0;
  a.quizInputs = {};
  a.quizBusy = false;
  a.wrongBusy = "";
}

/* ---------------- 数据加载 ---------------- */

export async function loadAssignments(force = false, showToast = false): Promise<void> {
  const a = S.assignments;
  if (a.loading) return;
  if (a.loaded && !force) return;
  a.loading = true;
  a.error = "";
  try {
    const res = await assignmentBootstrap();
    a.platforms = Array.isArray(res.platforms) ? res.platforms : [];
    a.list = Array.isArray(res.assignments) ? res.assignments : [];
    a.loaded = true;
  } catch (e) {
    a.error = errorText(e);
    if (showToast) toast("读取作业数据失败：" + a.error, "err");
  } finally {
    a.loading = false;
  }
}

export async function prepareAssignmentRoute(id: string, sub: string): Promise<void> {
  await loadAssignments(false, false);
  if (sub === "quiz" && id && S.assignments.quizId !== id) resetQuizState(id);
}

/* ---------------- 渲染：作业中心 ---------------- */

function renderStats(): string {
  const list: AnyObj[] = S.assignments.list || [];
  let totalQ = 0, answered = 0, correct = 0, needReview = 0;
  for (const asg of list) {
    const st = statsOf(asg);
    totalQ += st.total; answered += st.answered; correct += st.correct; needReview += st.wrong + st.pending;
  }
  const items = [
    { ico: "book", label: "已导入作业", value: String(list.length), sub: `${totalQ} 道题`, cls: "is-blue" },
    { ico: "edit", label: "累计作答", value: String(answered), sub: `覆盖 ${pct(answered, totalQ)}%`, cls: "is-violet" },
    { ico: "checkCircle", label: "答对题目", value: String(correct), sub: `正确率 ${pct(correct, answered - needReview)}%`, cls: "is-green" },
    { ico: "alert", label: "待巩固", value: String(needReview), sub: "答错或待自评", cls: "is-amber" }
  ];
  return `<div class="asg-stats">${items.map((it) =>
    `<div class="card asg-stat ${it.cls}">
      <div class="asg-stat-ico">${icon(it.ico, 21)}</div>
      <div class="asg-stat-copy"><span>${esc(it.label)}</span><b>${esc(it.value)}</b><small>${esc(it.sub)}</small></div>
    </div>`
  ).join("")}</div>`;
}

function renderAssignmentCard(asg: AnyObj): string {
  const st = statsOf(asg);
  const total = st.total;
  const done = total > 0 && st.answered === total;
  const due = dueLabel(asg.dueDate);
  const id = String(asg.id || "");
  const title = String(asg.title || "未命名作业");
  const finished = total > 0 && st.answered === total && st.wrong === 0 && st.pending === 0;
  const platform = String(asg.platformName || asg.platform || "");
  return `<article class="card asg-card">
    <div class="asg-card-head">
      <div class="asg-card-main">
        <div class="asg-title-row">
          <h3>${esc(title)}</h3>
          ${finished ? `<span class="chip chip-green">${icon("checkCircle", 13)} 全部答对</span>` : done ? `<span class="chip chip-soft">已完成</span>` : ""}
        </div>
        <div class="asg-meta">
          ${asg.course ? `<span class="chip chip-blue">${icon("book", 13)} ${esc(asg.course)}</span>` : ""}
          ${platform ? `<span class="chip">${icon("link", 13)} ${esc(platform)}</span>` : ""}
          ${due.text ? `<span class="chip ${due.overdue ? "chip-red" : "chip-amber"}">${icon("clock", 13)} ${due.overdue ? "已截止" : "截止"} ${esc(due.text)}</span>` : ""}
          <span class="asg-muted">${total} 题</span>
        </div>
      </div>
      <div class="asg-card-actions">
        <button type="button" class="btn btn-primary btn-sm" data-act="asg-open" data-id="${esc(id)}">${icon("play", 15)} ${st.answered > 0 && !done ? "继续作答" : "开始作答"}</button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="asg-delete" data-id="${esc(id)}" data-title="${esc(title)}">${icon("trash", 15)} 删除</button>
      </div>
    </div>
    <div class="asg-progress-row">
      <div class="asg-progress-labels"><span>作答进度 <b>${st.answered} / ${total}</b></span><span>${pct(st.answered, total)}%</span></div>
      <div class="progress asg-progress"><i style="width:${pct(st.answered, total)}%"></i></div>
      <div class="asg-mini-stats">
        <span class="is-good">${icon("check", 13)} 答对 ${st.correct}</span>
        <span class="is-bad">${icon("x", 13)} 答错 ${st.wrong}</span>
        ${st.pending ? `<span class="is-warn">${icon("edit", 13)} 待自评 ${st.pending}</span>` : ""}
      </div>
    </div>
    ${asg.source ? `<p class="asg-source">${icon("folder", 13)} 来源：${esc(asg.source)}</p>` : ""}
  </article>`;
}

function renderAssignmentListPage(): string {
  const a = S.assignments;
  const actions = `<button type="button" class="btn btn-primary" data-act="asg-open-import">${icon("upload", 17)} 导入作业</button>`;
  const head = pageHead({
    eyebrow: "课程作业",
    title: "作业中心",
    desc: "把老师布置的作业导进来，按题作答、自动判分，答错的题还能一键收进期末错题本。",
    actions
  });
  if (!a.loaded) {
    if (a.error) return `${head}<div class="card error-state"><div class="error-mark">${icon("alert", 28)}</div><h3>作业数据读取失败</h3><p>${esc(a.error)}</p><button type="button" class="btn btn-primary" data-act="asg-refresh">${icon("refresh", 17)} 重试</button></div>`;
    return `${head}<div class="card asg-loading"><span class="asg-spinner"></span><p>正在读取作业数据…</p></div>`;
  }
  if (!a.list.length) {
    return `${head}${renderStats()}
      <section class="card empty-state asg-empty">
        <div class="empty-mark">${icon("book", 30)}</div>
        <h3>还没有导入课程作业</h3>
        <p>支持老师发的 Word / PDF 作业文档、Markdown 题面，也能从雨课堂、学习通等平台读取或粘贴题面导入。</p>
        <div class="btn-row"><button type="button" class="btn btn-primary" data-act="asg-open-import">${icon("upload", 17)} 导入第一份作业</button></div>
      </section>`;
  }
  return `${head}${renderStats()}
    <div class="asg-list-head"><h2>我的作业</h2><span>${a.list.length} 份 · 按最近更新排序</span></div>
    <div class="asg-list">${a.list.map(renderAssignmentCard).join("")}</div>`;
}

/* ---------------- 渲染：导入中心 ---------------- */

function renderImportTabs(): string {
  const active = S.assignments.importTab;
  const tabs: Array<[string, string, string]> = [
    ["file", "folder", "本地文件"],
    ["text", "edit", "粘贴文本"],
    ["online", "cloud", "在线平台"]
  ];
  return `<div class="tabs asg-tabs" role="tablist" aria-label="导入方式">${tabs.map(([key, ico, label]) =>
    `<button type="button" role="tab" aria-selected="${active === key}" class="tab ${active === key ? "is-active" : ""}" data-act="asg-tab" data-tab="${key}">${icon(ico, 17)}<span>${label}</span></button>`
  ).join("")}</div>`;
}

function renderFilePanel(): string {
  const a = S.assignments;
  return `<div class="card asg-import-card">
    <div class="asg-import-intro">
      <div class="asg-import-ico">${icon("upload", 24)}</div>
      <div><h3>上传老师发的作业文件</h3><p>文件只在本机解析，不会上传到第三方。解析后先进入草稿预览，确认题干、答案后再保存。</p></div>
    </div>
    <label class="asg-drop ${a.fileBusy ? "is-busy" : ""}" for="asg-file">
      <input id="asg-file" class="asg-file-input" type="file" accept=".docx,.pdf,.md,.markdown,.txt,.html,.htm,.json,.har" ${a.fileBusy ? "disabled" : ""}>
      <span class="asg-drop-ico">${a.fileBusy ? `<span class="asg-spinner"></span>` : icon("folder", 30)}</span>
      <b>${a.fileBusy ? "正在解析文件，请稍候…" : "点击选择作业文件"}</b>
      <small>支持 .docx / .pdf / .md / .markdown / .txt / .html / .htm / .json / .har，单个文件不超过 32MB</small>
    </label>
    <div class="asg-format-grid">
      <div><span class="chip chip-green">推荐</span><b>Word（.docx）</b><p>自动提取段落、题干、选项、答案与解析，支持 C 语言作业常见的「A.…B.…」连写选项。</p></div>
      <div><span class="chip chip-blue">文本层 PDF</span><b>PDF 作业</b><p>能读取带文字层的 PDF；扫描版 / 图片型 PDF 无法识别，请复制题面改用「粘贴文本」。</p></div>
      <div><span class="chip chip-amber">题面 / 抓包</span><b>Markdown、HTML、JSON、HAR</b><p>支持从学习平台复制的题面、导出的 HTML 以及浏览器 HAR 抓包里的题目数据。</p></div>
    </div>
  </div>`;
}

function renderTextPanel(): string {
  const a = S.assignments;
  return `<div class="card asg-import-card">
    <div class="asg-import-intro">
      <div class="asg-import-ico is-violet">${icon("edit", 24)}</div>
      <div><h3>粘贴作业题面</h3><p>从学习平台、网页或聊天窗口复制题目文字粘贴进来；图片题、扫描件中的文字请先用 OCR 转成文字。</p></div>
    </div>
    <div class="field asg-title-field">
      <label for="asg-text-title">作业标题 <small>（可选，留空自动识别）</small></label>
      <input id="asg-text-title" class="input" data-asg-text="title" value="${esc(a.parseTitle)}" placeholder="例如：C语言程序设计 第 3 次作业" autocomplete="off">
    </div>
    <div class="field">
      <label for="asg-text-body">题面内容 <em>*</em></label>
      <textarea id="asg-text-body" class="input asg-paste-box" rows="13" data-asg-text="text" placeholder="把题目直接粘贴到这里，例如：&#10;第1次作业&#10;一、单选题&#10;1. 下列选项中，C语言合法标识符是 【答案：B】&#10;A. 2a&#10;B. _sum&#10;C. int&#10;D. a-b&#10;&#10;也支持「第 1 题 · 解答题 / 题目： / 标准答案： / 解析：」格式。">${esc(a.parseText)}</textarea>
    </div>
    <div class="asg-import-foot">
      <span class="asg-muted">${a.parseText.trim() ? `已输入 ${a.parseText.trim().length} 个字符` : "支持整卷粘贴，会自动按题号拆分"}</span>
      <button type="button" class="btn btn-primary" data-act="asg-parse-text" ${a.textBusy ? "disabled" : ""}>${a.textBusy ? `<span class="asg-spinner is-light"></span> 正在解析…` : `${icon("sparkles", 17)} 解析题面`}</button>
    </div>
  </div>`;
}

function renderOnlineResult(res: AnyObj): string {
  if (!res || typeof res !== "object") return "";
  const parts: string[] = [];
  const courses: AnyObj[] = Array.isArray(res.courses) ? res.courses : [];
  const items: AnyObj[] = Array.isArray(res.items) ? res.items : [];
  const warnings: string[] = Array.isArray(res.warnings) ? res.warnings.filter((x: unknown) => typeof x === "string") : [];
  if (res.message) parts.push(`<p class="asg-result-msg">${icon("info", 16)} <span>${esc(res.message)}</span></p>`);
  if (warnings.length) parts.push(`<div class="alert alert-warn asg-result-warn">${icon("alert", 17)}<span>${warnings.map((w) => esc(w)).join("<br>")}</span></div>`);
  if (courses.length) {
    parts.push(`<div class="asg-result-block"><h4>${icon("book", 17)} 读取到 ${courses.length} 门课程</h4><div class="asg-course-list">${courses.map((c) => {
      const id = String(c.id ?? "");
      const active = S.assignments.courseId === id;
      return `<button type="button" class="asg-course ${active ? "is-active" : ""}" data-act="asg-pick-course" data-id="${esc(id)}">
        <span class="asg-course-ico">${icon("book", 19)}</span>
        <span class="asg-course-copy"><b>${esc(c.name || "未命名课程")}</b><small>${c.courseId ? `课程 ID ${esc(c.courseId)}` : `标识 ${esc(id)}`}</small></span>
        <span class="asg-course-go">${active ? "已选择" : "读取作业"} ${icon("chevronRight", 15)}</span>
      </button>`;
    }).join("")}</div></div>`);
  }
  if (items.length) {
    parts.push(`<div class="asg-result-block"><h4>${icon("sheet", 17)} 作业目录（${items.length}）</h4><div class="asg-item-list">${items.map((it) => {
      const url = String(it.url || "");
      const meta = it.deadline ? `截止 ${shortDate(it.deadline)}` : (it.id ? `ID ${String(it.id)}` : "");
      return `<div class="asg-item">
        <div class="asg-item-copy"><b>${esc(it.title || "未命名作业")}</b>${meta ? `<small>${esc(meta)}</small>` : ""}</div>
        <div class="asg-item-actions">
          ${url ? `<button type="button" class="btn btn-primary btn-sm" data-act="asg-fetch-item" data-url="${esc(url)}">${icon("download", 14)} 抓取题面</button>
            <button type="button" class="btn btn-ghost btn-sm" data-act="asg-open-external" data-url="${esc(url)}">${icon("link", 14)} 打开原页</button>` : `<span class="asg-muted">请进入课程复制作业页链接，粘贴到上方后抓取</span>`}
        </div>
      </div>`;
    }).join("")}</div></div>`);
  }
  return `<div class="asg-online-result">${parts.join("")}</div>`;
}

/* ---------------- 在线登录：渲染 ---------------- */

function renderLoginProfile(): string {
  const a = S.assignments;
  const p = a.loginProfile;
  if (!p || !String(p.name || "").trim() || !a.cookie) return "";
  const meta: string[] = [];
  if (p.studentId) meta.push(`学号 ${p.studentId}`);
  if (p.school) meta.push(String(p.school));
  if (p.college) meta.push(String(p.college));
  if (p.major) meta.push(String(p.major));
  return `<div class="asg-login-profile">
    <span class="asg-login-avatar">${icon("profile", 19)}</span>
    <div class="asg-login-who"><b>${esc(p.name)}</b>${meta.length ? `<small>${esc(meta.join(" · "))}</small>` : ""}</div>
    <span class="chip chip-green">${icon("checkCircle", 13)} 已登录</span>
    <button type="button" class="btn btn-ghost btn-sm" data-act="asg-logout">${icon("logout", 14)} 退出登录</button>
  </div>`;
}

function renderLoginCourses(): string {
  const a = S.assignments;
  if (a.platform === "yuketang" || a.platform === "chaoxing") return "";
  const courses = Array.isArray(a.loginCourses) ? a.loginCourses : [];
  if (!courses.length) return "";
  return `<div class="asg-login-courses">
    <h4>${icon("book", 15)} 已读取 ${courses.length} 门课程</h4>
    <div class="asg-login-course-list">${courses.map((c) => {
      const extra: string[] = [];
      if (c.className) extra.push(String(c.className));
      if (c.textbook) extra.push(`教材：${c.textbook}`);
      if (c.id) extra.push(`ID ${c.id}`);
      return `<div class="asg-login-course"><span class="asg-course-ico">${icon("book", 17)}</span><span class="asg-login-course-copy"><b>${esc(c.name || "未命名课程")}</b>${extra.length ? `<small>${esc(extra.join(" · "))}</small>` : ""}</span></div>`;
    }).join("")}</div>
  </div>`;
}

function renderQrLogin(): string {
  const a = S.assignments;
  const hasQr = Boolean(a.qrImage && a.qrToken);
  const button = `<button type="button" class="btn ${hasQr ? "btn-ghost" : "btn-primary"}" data-act="asg-login-qr" ${a.qrBusy ? "disabled" : ""}>${a.qrBusy ? `<span class="asg-spinner is-light"></span> 正在获取二维码…` : `${icon(hasQr ? "refresh" : "login", 16)} ${hasQr ? "重新获取二维码" : "获取知到登录二维码"}`}</button>`;
  return `<div class="asg-login-box">
    <div class="asg-login-box-head"><b>${icon("login", 16)} 知到扫码登录</b><span class="asg-muted">打开手机上的「知到」App，扫一扫并在手机上确认</span></div>
    <div class="asg-qr-wrap">
      ${hasQr
        ? `<div class="asg-qr-img"><img src="${esc(a.qrImage)}" alt="知到登录二维码" width="168" height="168"><span class="asg-qr-status" data-login-status>${esc(a.qrStatus || "请用知到 App 扫描二维码")}</span></div>`
        : `<div class="asg-qr-ph">${icon("login", 32)}<span data-login-status>${esc(a.qrStatus || "点击下方按钮生成登录二维码（约 3 分钟内有效）")}</span></div>`}
      ${button}
    </div>
  </div>`;
}

function renderPasswordLogin(): string {
  const a = S.assignments;
  return `<div class="asg-login-box">
    <div class="asg-login-box-head"><b>${icon("lock", 15)} 账号密码登录</b><span class="asg-muted">密码只用于本次登录请求，不会保存在本地</span></div>
    <div class="asg-login-grid">
      <div class="field">
        <label for="asg-login-user">U校园账号</label>
        <input id="asg-login-user" class="input" data-asg-login="user" value="${esc(a.loginUser)}" placeholder="手机号 / 学号 / 邮箱" autocomplete="username" spellcheck="false">
      </div>
      <div class="field">
        <label for="asg-login-pass">密码</label>
        <input id="asg-login-pass" class="input" type="password" data-asg-login="pass" value="${esc(a.loginPass)}" placeholder="U校园登录密码" autocomplete="current-password">
      </div>
    </div>
    <div class="btn-row">
      <button type="button" class="btn btn-primary" data-act="asg-login-password" ${a.loginBusy ? "disabled" : ""}>${a.loginBusy ? `<span class="asg-spinner is-light"></span> 正在登录…` : `${icon("login", 16)} 登录 U校园`}</button>
      <span class="asg-muted">登录成功后会在上方填入会话 Cookie，仅在本次运行内有效。</span>
    </div>
  </div>`;
}

function renderOnlinePanel(): string {
  const a = S.assignments;
  const platforms: AnyObj[] = a.platforms || [];
  const selected: AnyObj = platformOf(a.platform);
  const cards = platforms.map((p) => {
    const active = p.id === a.platform;
    const chipCls = p.status === "unsupported" ? "chip-red" : p.status === "experimental" ? "chip-green" : "chip-amber";
    return `<button type="button" class="asg-platform ${active ? "is-active" : ""}" data-act="asg-platform" data-platform="${esc(p.id)}">
      <span class="asg-platform-top"><b>${esc(p.name)}</b><span class="chip ${chipCls}">${esc(p.statusLabel || "")}</span></span>
      <small>${esc(p.desc || "")}</small>
    </button>`;
  }).join("");

  let detail = "";
  if (!selected.id) {
    detail = `<div class="empty-inline">请选择一个学习平台查看接入方式。</div>`;
  } else if (selected.status === "unsupported") {
    detail = `<div class="asg-online-detail">
      <div class="alert alert-warn">${icon("alert", 18)}<span>${esc(selected.desc || "")}</span></div>
      <h4>可以这样导入 CourseGrading 作业</h4>
      <ol class="asg-steps">${(selected.steps || []).map((s: unknown) => `<li>${esc(s)}</li>`).join("")}</ol>
      <div class="btn-row">
        <button type="button" class="btn btn-primary" data-act="asg-tab" data-tab="file">${icon("folder", 16)} 改用本地文件</button>
        <button type="button" class="btn btn-ghost" data-act="asg-tab" data-tab="text">${icon("edit", 16)} 改用粘贴文本</button>
      </div>
    </div>`;
  } else {
    const isExperimental = selected.id === "yuketang" || selected.id === "chaoxing";
    const isCookiePlatform = isExperimental || selected.id === "unipus";
    const supportsPassword = selected.id === "unipus";
    const supportsQr = selected.id === "zhihuishu";
    const domains: string[] = Array.isArray(selected.domains) ? selected.domains : [];
    const urlPlaceholder = selected.urlHint || "粘贴作业页面链接";
    const cookiePlaceholder = selected.cookieHint || "粘贴 Cookie 请求头的值";
    const primaryLabel = a.url.trim() ? "抓取链接题面" : a.courseId.trim() ? "读取所选课程" : "读取课程列表";
    const loggedIn = Boolean(a.loginProfile && String(a.loginProfile.name || "").trim() && a.cookie);
    const cookieLabel = supportsPassword ? "网页 Cookie（可选备用）" : "网页 Cookie <em>*</em>";
    detail = `<div class="asg-online-detail">
      <div class="asg-online-title-row"><h3>${esc(selected.name)}</h3><span class="chip ${isExperimental ? "chip-green" : "chip-amber"}">${esc(selected.statusLabel || "")}</span></div>
      <p class="asg-online-desc">${esc(selected.desc || "")}</p>
      ${domains.length ? `<p class="asg-domain">${icon("link", 13)} 支持域名：${domains.map((d) => esc(d)).join("、")}</p>` : ""}
      <ol class="asg-steps">${(selected.steps || []).map((s: unknown) => `<li>${esc(s)}</li>`).join("")}</ol>
      ${loggedIn ? renderLoginProfile() : ""}
      ${!loggedIn && supportsQr ? renderQrLogin() : ""}
      ${!loggedIn && supportsPassword ? renderPasswordLogin() : ""}
      <div class="asg-online-form">
        ${supportsQr && loggedIn ? `<div class="asg-login-cookie-note">${icon("checkCircle", 15)} <span>知到已登录，可直接粘贴作业页面链接抓取题面；也可以点击上方「退出登录」后用其他账号重新扫码。</span></div>` : ""}
        ${isCookiePlatform && !(supportsPassword && loggedIn) ? `<div class="field">
          <label for="asg-cookie">${cookieLabel} <small>仅用于本次请求，不写入磁盘</small></label>
          <textarea id="asg-cookie" class="input asg-cookie-box" rows="3" data-asg-online="cookie" autocomplete="off" spellcheck="false" placeholder="${esc(cookiePlaceholder)}">${esc(a.cookie)}</textarea>
          <div class="btn-row asg-login-cookie-row">
            <button type="button" class="btn btn-ghost btn-sm" data-act="asg-login-cookie" ${a.loginBusy ? "disabled" : ""}>${a.loginBusy ? `<span class="asg-spinner"></span> 正在校验…` : (supportsPassword ? `${icon("key", 14)} 用 Cookie 登录` : `${icon("key", 14)} 校验 Cookie 并登录`)}</button>
            <span class="asg-muted">${supportsPassword ? "已用浏览器登录过？也可直接粘贴 uai.unipus.cn 的 Cookie。" : "校验通过会自动读取昵称与课程列表。"}</span>
          </div>
        </div>` : ""}
        <div class="field">
          <label for="asg-url">作业 / 试卷页面链接 ${isCookiePlatform ? "<small>（与课程 ID 二选一）</small>" : "<small>（可选，登录后粘贴）</small>"}</label>
          <input id="asg-url" class="input" data-asg-online="url" value="${esc(a.url)}" placeholder="${esc(urlPlaceholder)}" autocomplete="off" spellcheck="false">
        </div>
        ${isExperimental ? `<div class="asg-online-grid">
          <div class="field">
            <label for="asg-course-id">课程 ID <small>（可选）</small></label>
            <input id="asg-course-id" class="input" data-asg-online="courseId" value="${esc(a.courseId)}" placeholder="选择课程后自动填入" autocomplete="off">
          </div>
          <div class="field">
            <label for="asg-host">学校专属域名 <small>（可选）</small></label>
            <input id="asg-host" class="input" data-asg-online="host" value="${esc(a.host)}" placeholder="${esc(domains[0] || "")}" autocomplete="off" spellcheck="false">
          </div>
        </div>` : ""}
      </div>
      <div class="asg-online-actions">
        <span class="asg-muted">${isCookiePlatform ? "登录后可先读取课程列表，再点选课程读取作业目录或题面。" : "登录后可查看课程；抓取题面请粘贴作业页面链接，动态页面建议用「粘贴文本」导入。"}</span>
        <div class="btn-row">
          ${isCookiePlatform && a.courseId.trim() && !a.url.trim() ? `<button type="button" class="btn btn-ghost" data-act="asg-online-courses" ${a.onlineBusy ? "disabled" : ""}>${icon("refresh", 15)} 读取课程列表</button>` : ""}
          ${isCookiePlatform || a.url.trim() ? `<button type="button" class="btn btn-primary" data-act="asg-online-fetch" ${a.onlineBusy ? "disabled" : ""}>${a.onlineBusy ? `<span class="asg-spinner is-light"></span> 正在读取…` : `${icon("cloud", 17)} ${primaryLabel}`}</button>` : ""}
        </div>
      </div>
      ${a.loginError ? `<div class="alert alert-error asg-login-alert">${icon("alert", 17)}<span>${esc(a.loginError)}</span></div>` : ""}
      ${renderLoginCourses()}
      ${a.onlineError ? `<div class="alert alert-error">${icon("alert", 17)}<span>${esc(a.onlineError)}</span></div>` : ""}
      ${a.onlineResult ? renderOnlineResult(a.onlineResult) : ""}
    </div>`;
  }
  return `<div class="card asg-import-card asg-online-card">
    <div class="asg-platform-grid">${cards || `<div class="empty-inline">没有可用的平台配置，请刷新重试。</div>`}</div>
    ${detail}
  </div>`;
}

/* ---------------- 渲染：草稿编辑 ---------------- */

function renderDraftQuestion(q: AnyObj, i: number): string {
  const type = normType(q.type);
  const opts: any[] = Array.isArray(q.opts) ? q.opts : [];
  let answerControl = "";
  if (type === "choice") {
    const idx = deriveChoiceIndex(q);
    answerControl = `<select class="select" data-asg-select="choice-ans" data-i="${i}">
      <option value="">未设置（保存后按自评处理）</option>
      ${opts.map((o, j) => `<option value="${j}" ${idx === j ? "selected" : ""}>${letterOf(j)}. ${esc(String(o ?? "").trim() || "（空选项）")}</option>`).join("")}
    </select>`;
  } else if (type === "tf") {
    const v = tfDisplay(q);
    answerControl = `<select class="select" data-asg-select="tf-ans" data-i="${i}">
      <option value="">未设置（保存后按自评处理）</option>
      <option value="对" ${v === "对" ? "selected" : ""}>对</option>
      <option value="错" ${v === "错" ? "selected" : ""}>错</option>
    </select>`;
  } else {
    answerControl = `<textarea class="input asg-ans-edit" rows="${type === "short" ? 4 : 2}" data-asg-field="ansText" data-i="${i}" placeholder="${type === "blank" ? "填写参考答案；同一空多个答案用“ 或 ”分隔（两侧空格）" : "填写参考答案、代码或评分要点"}">${esc(q.ansText ?? "")}</textarea>`;
  }
  const optionsEditor = type === "choice" ? `<div class="field">
    <label>选项 <small>（至少两个、最多八个）</small></label>
    <div class="asg-opt-edit-list">
      ${opts.map((o, j) => `<div class="asg-opt-edit">
        <span class="okey">${letterOf(j)}</span>
        <input class="input" data-asg-field="opt" data-i="${i}" data-j="${j}" value="${esc(o ?? "")}" placeholder="选项 ${letterOf(j)} 的内容" autocomplete="off">
        <button type="button" class="icon-btn asg-icon-btn" data-act="asg-draft-del-opt" data-i="${i}" data-j="${j}" title="删除选项 ${letterOf(j)}" aria-label="删除选项 ${letterOf(j)}">${icon("x", 16)}</button>
      </div>`).join("")}
    </div>
    ${opts.length < 8 ? `<button type="button" class="btn btn-ghost btn-sm asg-add-opt" data-act="asg-draft-add-opt" data-i="${i}">${icon("plus", 15)} 添加选项</button>` : ""}
  </div>` : "";
  return `<article class="card asg-draft-q" data-qindex="${i}">
    <div class="asg-dq-head">
      <span class="qnum">${i + 1}</span>
      <select class="select select-sm asg-type-select" data-asg-select="type" data-i="${i}" aria-label="第 ${i + 1} 题题型">
        ${TYPE_OPTIONS.map(([val, label]) => `<option value="${val}" ${type === val ? "selected" : ""}>${label}</option>`).join("")}
      </select>
      <span class="asg-dq-hint">第 ${i + 1} 题</span>
      <button type="button" class="icon-btn asg-icon-btn" data-act="asg-draft-del" data-i="${i}" title="移除这道题" aria-label="移除第 ${i + 1} 题">${icon("trash", 16)}</button>
    </div>
    <div class="field">
      <label>题干 <em>*</em></label>
      <textarea class="input asg-stem-input" rows="3" data-asg-field="stem" data-i="${i}" placeholder="输入题目内容">${esc(q.stem ?? "")}</textarea>
    </div>
    ${optionsEditor}
    <div class="asg-dq-grid">
      <div class="field">
        <label>${type === "choice" || type === "tf" ? "正确答案" : "参考答案"}</label>
        ${answerControl}
        ${type === "choice" ? `<small class="asg-help">修改选项文字后，请确认正确选项仍然对应。</small>` : ""}
      </div>
      <div class="field">
        <label>答案解析 <small>（可选）</small></label>
        <textarea class="input asg-exp-input" rows="3" data-asg-field="exp" data-i="${i}" placeholder="解题思路、考点或易错点">${esc(q.exp ?? "")}</textarea>
      </div>
    </div>
  </article>`;
}

function renderDraft(): string {
  const a = S.assignments;
  const d = a.draft;
  if (!d) return "";
  const qs: AnyObj[] = Array.isArray(d.questions) ? d.questions : [];
  const counts: Record<string, number> = { choice: 0, tf: 0, blank: 0, short: 0 };
  for (const q of qs) counts[normType(q.type)] = (counts[normType(q.type)] || 0) + 1;
  const warnings: string[] = Array.isArray(d.warnings) ? d.warnings : [];
  return `<section class="asg-draft" id="asg-draft">
    <div class="asg-section-head">
      <div>
        <p class="eyebrow">核对并导入</p>
        <h2>${icon("edit", 21)} 作业草稿</h2>
        <p class="lead">自动识别难免有疏漏，保存前请直接检查并修改题干、选项、答案和解析。</p>
      </div>
      <div class="btn-row">
        <button type="button" class="btn btn-ghost btn-sm" data-act="asg-discard">${icon("trash", 15)} 放弃草稿</button>
        <button type="button" class="btn btn-primary" data-act="asg-save" ${a.saveBusy ? "disabled" : ""}>${a.saveBusy ? `<span class="asg-spinner is-light"></span> 保存中…` : `${icon("save", 17)} 保存到作业本`}</button>
      </div>
    </div>
    <div class="card asg-draft-meta">
      <div class="asg-meta-grid">
        <div class="field">
          <label for="asg-d-title">作业标题 <em>*</em></label>
          <input id="asg-d-title" class="input" data-asg-field="title" value="${esc(d.title ?? "")}" placeholder="例如：C语言程序设计 第 3 次作业" autocomplete="off">
        </div>
        <div class="field">
          <label for="asg-d-course">所属课程</label>
          <input id="asg-d-course" class="input" data-asg-field="course" value="${esc(d.course ?? "")}" placeholder="例如：程序设计基础(C)" autocomplete="off">
        </div>
        <div class="field">
          <label for="asg-d-due">截止时间 <small>（可选）</small></label>
          <input id="asg-d-due" class="input" data-asg-field="dueDate" value="${esc(d.dueDate ?? "")}" placeholder="2026-10-13 22:00:00" autocomplete="off">
        </div>
      </div>
      <div class="asg-draft-info">
        <span>${icon("book", 14)} 共识别到 <b>${qs.length}</b> 道题</span>
        ${counts.choice ? `<span class="chip chip-blue">选择 ${counts.choice}</span>` : ""}
        ${counts.tf ? `<span class="chip chip-green">判断 ${counts.tf}</span>` : ""}
        ${counts.blank ? `<span class="chip chip-purple">填空 ${counts.blank}</span>` : ""}
        ${counts.short ? `<span class="chip chip-amber">解答 / 编程 ${counts.short}</span>` : ""}
        ${d.platformName || d.source ? `<span class="asg-muted">来源：${esc(d.platformName || "")}${d.platformName && d.source ? " · " : ""}${esc(d.source || "")}</span>` : ""}
      </div>
      ${warnings.length ? `<div class="alert alert-warn asg-draft-warnings">${icon("alert", 17)}<ul>${warnings.map((w) => `<li>${esc(w)}</li>`).join("")}</ul></div>` : ""}
    </div>
    ${qs.length ? `<div class="asg-draft-questions">${qs.map(renderDraftQuestion).join("")}</div>` : `<div class="card empty-state asg-draft-empty"><div class="empty-mark">${icon("edit", 28)}</div><h3>还没有识别到题目</h3><p>可以点下方「添加一道题」手动录入，或放弃草稿后换用「粘贴文本」并检查题号格式。</p></div>`}
    <div class="asg-draft-foot">
      <button type="button" class="btn btn-ghost" data-act="asg-draft-add">${icon("plus", 16)} 添加一道题</button>
      <div class="btn-row">
        <button type="button" class="btn btn-ghost" data-act="asg-discard">放弃草稿</button>
        <button type="button" class="btn btn-primary" data-act="asg-save" ${a.saveBusy ? "disabled" : ""}>${a.saveBusy ? `<span class="asg-spinner is-light"></span> 保存中…` : `${icon("save", 17)} 保存到作业本`}</button>
      </div>
    </div>
  </section>`;
}

function renderImportPage(): string {
  const a = S.assignments;
  const head = pageHead({
    eyebrow: "作业中心 · 导入",
    title: "导入作业",
    desc: "三种方式任选：上传老师发的文件、直接粘贴题面，或从在线学习平台读取。",
    actions: `<button type="button" class="btn btn-ghost" data-act="asg-back-list">${icon("arrowLeft", 17)} 返回作业中心</button>`
  });
  if (!a.loaded && !a.loading) {
    return `${head}<div class="card error-state"><div class="empty-mark">${icon("alert", 28)}</div><h3>作业模块尚未就绪</h3><p>${esc(a.error || "请刷新页面后重试")}</p><button type="button" class="btn btn-primary" data-act="asg-refresh">${icon("refresh", 17)} 重新加载</button></div>`;
  }
  let panel = "";
  if (a.importTab === "file") panel = renderFilePanel();
  else if (a.importTab === "text") panel = renderTextPanel();
  else panel = renderOnlinePanel();
  return `${head}
    <div class="asg-import-tabs-row">${renderImportTabs()}<span class="asg-muted">${a.importTab === "file" ? "本机解析，离线可用" : a.importTab === "text" ? "适合复制题面或 OCR 文字" : "Cookie 只保存在当前页面内存，不会落盘"}</span></div>
    ${a.draftError ? `<div class="alert alert-error asg-import-error">${icon("alert", 18)}<span>${esc(a.draftError)}</span></div>` : ""}
    ${panel}
    ${renderDraft()}`;
}

/* ---------------- 渲染：作业作答 ---------------- */

function optionLetterFromProgress(prog: AnyObj, opts: any[]): number {
  const idx = letterIndex(prog.userAnswer);
  if (idx >= 0 && idx < opts.length) return idx;
  const text = String(prog.userAnswer ?? "").trim();
  return text ? opts.findIndex((o) => String(o ?? "").trim() === text) : -1;
}

function answerDisplayText(q: AnyObj, type: string): string {
  if (type === "choice") {
    const opts: any[] = Array.isArray(q.opts) ? q.opts : [];
    const idx = deriveChoiceIndex(q);
    if (idx >= 0) return `${letterOf(idx)}. ${String(opts[idx] ?? "")}`;
    return String(q.ansText ?? "").trim();
  }
  if (type === "tf") return tfDisplay(q);
  return String(q.ansText ?? "").trim();
}

function renderAnswerBox(q: AnyObj, type: string): string {
  const ans = answerDisplayText(q, type);
  return `<div class="answer-box">
    <small>参考答案</small>
    <div class="rich">${ans ? renderRichText(ans) : `<span class="asg-muted">这道题还没有设置参考答案</span>`}</div>
  </div>`;
}

function renderAnalysis(q: AnyObj): string {
  const exp = String(q.exp ?? "").trim();
  if (!exp) return "";
  return `<div class="analysis"><small>答案解析</small><div class="rich">${renderRichText(exp)}</div></div>`;
}

function renderChoiceOptions(q: AnyObj, prog: AnyObj | null, done: boolean, busy: boolean): string {
  const type = normType(q.type);
  const opts: any[] = type === "choice" && Array.isArray(q.opts) ? q.opts : [];
  if (type === "tf") {
    const expected = tfDisplay(q);
    const userVal = done ? String(prog?.userAnswer ?? "").trim() : "";
    return `<div class="options options-tf" role="group" aria-label="判断题选项">
      ${["对", "错"].map((val) => {
        let cls = "option";
        if (done) {
          if (val === expected) cls += " is-correct";
          if (val === userVal && val !== expected) cls += " is-wrong";
        }
        return `<button type="button" class="${cls}" data-act="asg-quiz-option" data-val="${val}" ${done || busy ? "disabled" : ""}><span class="okey">${val}</span></button>`;
      }).join("")}
    </div>`;
  }
  const expected = deriveChoiceIndex(q);
  const chosen = done && prog ? optionLetterFromProgress(prog, opts) : -1;
  return `<div class="options" role="group" aria-label="选择题选项">
    ${opts.map((o, j) => {
      let cls = "option";
      if (done) {
        if (j === expected) cls += " is-correct";
        if (j === chosen && j !== expected) cls += " is-wrong";
      }
      return `<button type="button" class="${cls}" data-act="asg-quiz-option" data-val="${letterOf(j)}" ${done || busy ? "disabled" : ""}>
        <span class="okey">${letterOf(j)}</span><span class="otext rich">${renderRichText(String(o ?? ""))}</span>
      </button>`;
    }).join("")}
  </div>`;
}

function renderQuizFeedback(asg: AnyObj, q: AnyObj, type: string, prog: AnyObj, pending: boolean): string {
  const qid = String(q.id || "");
  const aid = String(asg.id || "");
  const wrongKey = aid + ":" + qid;
  if (pending) {
    return `<section class="feedback is-review asg-feedback">
      <div class="feedback-head"><span class="feedback-ico">${icon("edit", 22)}</span><div><b>对照参考答案，给自己评个分</b><small>主观题 / 未设置标准答案的题目需要自评，自评结果会记入正确率与错题本</small></div></div>
      ${renderAnswerBox(q, type)}
      ${renderAnalysis(q)}
      <div class="self-actions">
        <button type="button" class="btn btn-ghost" data-act="asg-quiz-self" data-ok="0" data-qid="${esc(qid)}" ${S.assignments.quizBusy ? "disabled" : ""}>${icon("x", 16)} 还没掌握</button>
        <button type="button" class="btn btn-primary" data-act="asg-quiz-self" data-ok="1" data-qid="${esc(qid)}" ${S.assignments.quizBusy ? "disabled" : ""}>${icon("check", 16)} 我答对了</button>
      </div>
    </section>`;
  }
  const ok = prog.correct === true;
  const added = !!S.assignments.wrongAdded[wrongKey];
  return `<section class="feedback ${ok ? "is-correct" : "is-wrong"} asg-feedback">
    <div class="feedback-head">
      <span class="feedback-ico">${icon(ok ? "checkCircle" : "x", 22)}</span>
      <div><b>${ok ? "回答正确" : "回答错误"}</b><small>${ok ? "这题已经掌握，继续下一题吧。" : "已记录为答错，可以收进期末错题本反复巩固。"}</small></div>
    </div>
    ${renderAnswerBox(q, type)}
    ${renderAnalysis(q)}
    <div class="feedback-actions">
      ${!ok ? `<button type="button" class="btn btn-ghost" data-act="asg-add-wrong" data-qid="${esc(qid)}" data-aid="${esc(aid)}" ${S.assignments.wrongBusy === wrongKey ? "disabled" : ""}>${icon(added ? "check" : "wrong", 16)} ${added ? "已加入错题本" : "加入期末错题本"}</button>` : ""}
      <button type="button" class="btn btn-ghost" data-act="asg-quiz-reset" data-qid="${esc(qid)}">${icon("refresh", 16)} 重做本题</button>
    </div>
  </section>`;
}

function renderQuizCard(asg: AnyObj, q: AnyObj, idx: number, total: number): string {
  const a = S.assignments;
  const qid = String(q.id || "");
  const type = normType(q.type);
  const prog = progressOf(asg, qid);
  const done = !!prog;
  const pending = done && isPendingSelf(prog);
  const status = !done ? "todo" : pending ? "pending" : prog?.correct === true ? "correct" : "wrong";
  const statusText = !done ? "未作答" : pending ? "待自评" : prog?.correct === true ? "答对" : "答错";
  let body = "";
  if (type === "choice" || type === "tf") {
    body = renderChoiceOptions(q, prog, done, a.quizBusy);
    if (!done) body += `<p class="quiz-hint asg-quiz-hint">${icon("info", 14)} 点击选项即提交本题，提交后会显示参考答案与解析。</p>`;
  } else if (!done) {
    const val = a.quizInputs[qid] || "";
    const isShort = type === "short";
    body = `<textarea class="input ans-input ${isShort ? "is-short" : ""}" data-asg-answer="${esc(qid)}" rows="${isShort ? 4 : 2}" placeholder="${isShort ? "写下你的解答思路、关键步骤或代码要点" : "填写答案；多个空按顺序用分号或换行分隔"}" ${a.quizBusy ? "disabled" : ""}>${esc(val)}</textarea>
      <div class="quiz-actions">
        <span class="quiz-hint">${isShort ? "提交后对照参考答案自评。" : "填写后提交，系统会自动判分。"}</span>
        <button type="button" class="btn btn-primary" data-act="asg-quiz-submit" data-qid="${esc(qid)}" ${a.quizBusy ? "disabled" : ""}>${icon("send", 16)} 提交答案</button>
      </div>`;
  } else {
    body = `<div class="own-answer"><small>你的作答</small><div class="rich">${prog?.userAnswer ? esc(prog.userAnswer) : `<span class="asg-muted">未作答</span>`}</div></div>`;
  }
  const feedback = done && prog ? renderQuizFeedback(asg, q, type, prog, pending) : "";
  return `<article class="card qcard asg-qcard">
    <div class="q-meta">
      <span class="qnum">${idx + 1}</span>
      <span class="chip chip-soft">${typeLabel(type)}</span>
      ${q.section ? `<span class="q-chapter">${esc(q.section)}</span>` : ""}
      ${q.hasCode ? `<span class="chip chip-purple">编程题</span>` : ""}
      <span class="q-score asg-qstatus is-${status}">${statusText}</span>
    </div>
    <div class="rich q-stem quiz-stem">${renderRichText(q.stem ?? "")}</div>
    ${body}
    ${feedback}
  </article>`;
}

function renderQuizPage(id: string): string {
  const a = S.assignments;
  if (!a.loaded) return `<div class="card asg-loading"><span class="asg-spinner"></span><p>正在读取作业…</p></div>`;
  const asg = findAssignment(id);
  if (!asg) {
    return pageHead({ eyebrow: "作业中心", title: "作业不存在", desc: "这份作业可能已经被删除。" }) +
      `<div class="card empty-state"><div class="empty-mark">${icon("book", 28)}</div><h3>找不到这份作业</h3><p>回到作业中心看看其他作业。</p><div class="btn-row"><a class="btn btn-primary" href="#/assignments">${icon("arrowLeft", 16)} 返回作业中心</a></div></div>`;
  }
  const qs: AnyObj[] = Array.isArray(asg.questions) ? asg.questions : [];
  if (!qs.length) {
    return pageHead({ eyebrow: "作业作答", title: String(asg.title || "未命名作业") }) +
      `<div class="card empty-state"><div class="empty-mark">${icon("book", 28)}</div><h3>这份作业没有题目</h3><p>可以删除后重新导入。</p><div class="btn-row"><a class="btn btn-primary" href="#/assignments">返回作业中心</a></div></div>`;
  }
  const idx = Math.max(0, Math.min(a.quizIndex || 0, qs.length - 1));
  const st = statsOf(asg);
  const q = qs[idx];
  const due = dueLabel(asg.dueDate);
  const platform = String(asg.platformName || asg.platform || "");
  const dots = qs.map((item, j) => {
    const p = progressOf(asg, String(item.id || ""));
    let status = "todo";
    if (p) status = isPendingSelf(p) ? "pending" : p.correct === true ? "correct" : "wrong";
    return `<button type="button" class="asg-dot is-${status} ${j === idx ? "is-current" : ""}" data-act="asg-quiz-goto" data-index="${j}" aria-label="第 ${j + 1} 题" title="第 ${j + 1} 题 · ${status === "todo" ? "未作答" : status === "pending" ? "待自评" : status === "correct" ? "答对" : "答错"}">${j + 1}</button>`;
  }).join("");
  return `<div class="quiz-shell asg-quiz">
    <div class="asg-quiz-head">
      <div class="asg-quiz-title">
        <a class="asg-back-link" href="#/assignments">${icon("arrowLeft", 15)} 返回作业中心</a>
        <h1>${esc(asg.title || "未命名作业")}</h1>
        <div class="asg-meta">
          ${asg.course ? `<span class="chip chip-blue">${icon("book", 13)} ${esc(asg.course)}</span>` : ""}
          ${platform ? `<span class="chip">${icon("link", 13)} ${esc(platform)}</span>` : ""}
          ${due.text ? `<span class="chip ${due.overdue ? "chip-red" : "chip-amber"}">${icon("clock", 13)} ${due.overdue ? "已截止" : "截止"} ${esc(due.text)}</span>` : ""}
        </div>
      </div>
      <button type="button" class="btn btn-ghost btn-sm" data-act="asg-quiz-reset-all" data-id="${esc(String(asg.id || ""))}">${icon("refresh", 15)} 重置全部作答</button>
    </div>
    <div class="card asg-quiz-overview">
      <div class="asg-quiz-stats">
        <div><b>${st.answered}/${st.total}</b><span>已作答</span></div>
        <div class="is-good"><b>${st.correct}</b><span>答对</span></div>
        <div class="is-bad"><b>${st.wrong}</b><span>答错</span></div>
        <div class="is-warn"><b>${st.pending}</b><span>待自评</span></div>
      </div>
      <div class="progress asg-progress"><i style="width:${pct(st.answered, st.total)}%"></i></div>
      <div class="asg-dots" aria-label="题号导航">${dots}</div>
    </div>
    ${renderQuizCard(asg, q, idx, qs.length)}
    <div class="asg-quiz-nav">
      <button type="button" class="btn btn-ghost btn-sm" data-act="asg-quiz-prev" data-index="${idx - 1}" ${idx <= 0 ? "disabled" : ""}>${icon("arrowLeft", 15)} 上一题</button>
      <span class="asg-quiz-nav-hint">第 <b>${idx + 1}</b> / ${qs.length} 题</span>
      ${idx >= qs.length - 1
        ? `<button type="button" class="btn btn-primary btn-sm" data-act="asg-quiz-finish">完成并返回 ${icon("check", 15)}</button>`
        : `<button type="button" class="btn btn-primary btn-sm" data-act="asg-quiz-next" data-index="${idx + 1}">下一题 ${icon("arrowRight", 15)}</button>`}
    </div>
  </div>`;
}

export function renderAssignments(sub: string, id: string): string {
  if (sub === "import") return renderImportPage();
  if (sub === "quiz") return renderQuizPage(id);
  return renderAssignmentListPage();
}

/* ---------------- 草稿操作 ---------------- */

async function confirmReplaceDraft(): Promise<boolean> {
  const d = S.assignments.draft;
  if (!d || !S.assignments.draftDirty) return true;
  if (!Array.isArray(d.questions) || d.questions.length === 0) return true;
  const ok = await confirmDialog({
    title: "替换当前作业草稿？",
    message: "已有尚未保存的作业草稿，继续导入会覆盖它。",
    confirmText: "替换并继续",
    danger: true
  });
  return ok;
}

function acceptDraft(raw: AnyObj): void {
  const a = S.assignments;
  a.draft = normalizeDraft(raw);
  a.draftDirty = true;
  a.draftError = "";
  a.onlineError = "";
}

function validateDraft(d: AnyObj): string {
  const qs: AnyObj[] = Array.isArray(d.questions) ? d.questions : [];
  if (!qs.length) return "还没有可保存的题目，至少保留一道题";
  for (let i = 0; i < qs.length; i++) {
    const q = qs[i];
    if (!String(q.stem ?? "").trim()) return `第 ${i + 1} 题缺少题干`;
    if (normType(q.type) === "choice") {
      const opts = (Array.isArray(q.opts) ? q.opts : []).map((o: unknown) => String(o ?? "").trim()).filter(Boolean);
      if (opts.length < 2) return `第 ${i + 1} 题是选择题，至少需要两个非空选项`;
    }
  }
  return "";
}

function updateDraftQuestion(i: number, fn: (q: AnyObj) => void): void {
  const d = S.assignments.draft;
  if (!d || !Array.isArray(d.questions)) return;
  const q = d.questions[i];
  if (!q) return;
  fn(q);
  S.assignments.draftDirty = true;
}

function convertChoiceAnswerToLetter(q: AnyObj): void {
  if (typeof q.ans === "number" && q.ans >= 0) {
    q.ansText = letterOf(q.ans);
    q.ans = null;
  }
}

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const s = String(reader.result || "");
      const comma = s.indexOf(",");
      resolve(comma >= 0 ? s.slice(comma + 1) : s);
    };
    reader.onerror = () => reject(new Error("读取文件失败，请确认文件没有被占用"));
    reader.readAsDataURL(file);
  });
}

async function importAssignmentFile(file: File, refresh: () => void): Promise<void> {
  const a = S.assignments;
  if (a.fileBusy) return;
  const ext = (file.name.split(".").pop() || "").toLowerCase();
  const allowed = ["docx", "pdf", "md", "markdown", "txt", "html", "htm", "json", "har"];
  if (!allowed.includes(ext)) {
    a.draftError = `暂不支持 .${ext || "未知"} 文件，请选择 docx / pdf / md / txt / html / json / har。`;
    toast(a.draftError, "err");
    refresh();
    return;
  }
  if (file.size > 32 * 1024 * 1024) {
    a.draftError = "文件超过 32MB，请拆分成较小的文件后再导入。";
    toast(a.draftError, "err");
    refresh();
    return;
  }
  if (!(await confirmReplaceDraft())) return;
  a.fileBusy = true;
  a.draftError = "";
  refresh();
  try {
    const b64 = await fileToBase64(file);
    const res = await assignmentParseUpload(file.name, b64);
    acceptDraft(res);
    const n = Array.isArray(res.questions) ? res.questions.length : 0;
    toast(n > 0 ? `已识别 ${n} 道题，请核对后保存` : "文件已读取，但没有识别到题目，可手动编辑或换粘贴文本", n > 0 ? "ok" : "err");
  } catch (e) {
    a.draftError = errorText(e);
    toast("解析文件失败：" + a.draftError, "err");
  } finally {
    a.fileBusy = false;
    refresh();
    if (a.draft) scrollToDraft();
  }
}

async function actionParseText(refresh: () => void): Promise<void> {
  const a = S.assignments;
  if (a.textBusy) return;
  if (!a.parseText.trim()) { toast("先粘贴作业题面", "err"); return; }
  if (!(await confirmReplaceDraft())) return;
  a.textBusy = true;
  a.draftError = "";
  refresh();
  try {
    const res = await assignmentParseText(a.parseText, a.parseTitle.trim());
    acceptDraft(res);
    const n = Array.isArray(res.questions) ? res.questions.length : 0;
    toast(n > 0 ? `已识别 ${n} 道题，请核对后保存` : "没有识别到题目，检查题号格式后再试", n > 0 ? "ok" : "err");
  } catch (e) {
    a.draftError = errorText(e);
    toast("解析失败：" + a.draftError, "err");
  } finally {
    a.textBusy = false;
    refresh();
    if (a.draft) scrollToDraft();
  }
}

/* ---------------- 在线登录：动作 ---------------- */

let qrTimer: number | null = null;
let qrGeneration = 0;

function stopQrPolling(): void {
  qrGeneration += 1;
  if (qrTimer !== null) {
    window.clearTimeout(qrTimer);
    qrTimer = null;
  }
}

function setQrStatusText(text: string): void {
  S.assignments.qrStatus = text;
  const el = document.querySelector("[data-login-status]");
  if (el) el.textContent = text;
}

function startQrPolling(platform: string, token: string, refresh: () => void): void {
  stopQrPolling();
  const gen = qrGeneration;
  let scannedNotified = false;
  let failures = 0;
  const tick = async (): Promise<void> => {
    qrTimer = null;
    const a = S.assignments;
    if (gen !== qrGeneration) return;
    if (S.route.main !== "assignments" || a.importTab !== "online" || a.platform !== platform) {
      stopQrPolling();
      a.qrStatus = "";
      return;
    }
    try {
      const res = await onlineQrcodePoll(platform, token);
      if (gen !== qrGeneration) return;
      if (S.route.main !== "assignments" || a.importTab !== "online" || a.platform !== platform) {
        stopQrPolling();
        return;
      }
      failures = 0;
      const status = String(res.status || "");
      if (status === "confirmed") {
        stopQrPolling();
        applyLoginResult(res, platform, refresh);
        toast("知到登录成功", "ok");
        return;
      }
      if (status === "expired") {
        stopQrPolling();
        a.qrImage = "";
        a.qrToken = "";
        a.qrStatus = "二维码已过期，请点击按钮重新获取";
        a.loginError = "";
        refresh();
        toast("二维码已过期，请重新获取", "err");
        return;
      }
      setQrStatusText(String(res.message || "等待扫码"));
      if (status === "scanned" && !scannedNotified) {
        scannedNotified = true;
        toast("已扫码，请在手机上确认登录");
      }
      qrTimer = window.setTimeout(tick, 3000);
    } catch (e) {
      if (gen !== qrGeneration) return;
      failures += 1;
      if (failures >= 3) {
        stopQrPolling();
        a.qrImage = "";
        a.qrToken = "";
        a.qrStatus = "";
        a.loginError = errorText(e);
        refresh();
        return;
      }
      qrTimer = window.setTimeout(tick, 2500);
    }
  };
  qrTimer = window.setTimeout(tick, 2500);
}

function applyLoginResult(res: AnyObj, platform: string, refresh: () => void): void {
  const a = S.assignments;
  a.cookie = String(res.cookie || a.cookie || "");
  a.loginProfile = res.profile && typeof res.profile === "object" ? res.profile : null;
  a.loginCourses = Array.isArray(res.courses) ? res.courses : [];
  a.loginStatus = String(res.message || "登录成功");
  a.loginError = "";
  a.loginPass = "";
  a.loginUser = "";
  a.qrImage = "";
  a.qrToken = "";
  a.qrStatus = "";
  a.loginBusy = false;
  a.qrBusy = false;
  if (platform === "yuketang" || platform === "chaoxing") {
    a.onlineResult = {
      ok: true, platform, courses: a.loginCourses, items: [], draft: null,
      message: `登录成功，读取到 ${a.loginCourses.length} 门课程`,
      warnings: a.loginCourses.length ? [] : ["已登录，但课程列表为空：可能是本学期没有课程，或需要在浏览器确认课程是否可见。"]
    };
    a.courseId = "";
    a.url = "";
    a.onlineError = "";
  } else {
    a.onlineResult = null;
    a.onlineError = "";
  }
  refresh();
}

async function actionLoginPassword(refresh: () => void): Promise<void> {
  const a = S.assignments;
  if (a.loginBusy) return;
  if (!a.loginUser.trim()) {
    a.loginError = "请填写 U校园账号（手机号 / 学号 / 邮箱）。";
    refresh();
    return;
  }
  if (!a.loginPass) {
    a.loginError = "请填写 U校园登录密码。";
    refresh();
    return;
  }
  a.loginBusy = true;
  a.loginError = "";
  a.loginStatus = "";
  refresh();
  try {
    const res = await onlineLoginPassword("unipus", a.loginUser.trim(), a.loginPass);
    applyLoginResult(res, "unipus", refresh);
    toast("U校园登录成功", "ok");
  } catch (e) {
    a.loginError = errorText(e);
    toast("登录失败：" + a.loginError, "err");
  } finally {
    a.loginBusy = false;
    a.loginPass = "";
    refresh();
  }
}

async function actionLoginCookie(refresh: () => void): Promise<void> {
  const a = S.assignments;
  if (a.loginBusy) return;
  const platform = a.platform;
  if (platform !== "yuketang" && platform !== "chaoxing" && platform !== "unipus") {
    a.loginError = "该平台不支持 Cookie 登录。";
    refresh();
    return;
  }
  if (!a.cookie.trim()) {
    a.loginError = "请先粘贴已登录网页的 Cookie 请求头。";
    refresh();
    return;
  }
  a.loginBusy = true;
  a.loginError = "";
  refresh();
  try {
    const res = await onlineLoginCookie(platform, a.cookie.trim(), a.host.trim());
    applyLoginResult(res, platform, refresh);
    toast("登录校验通过", "ok");
  } catch (e) {
    a.loginProfile = null;
    a.loginCourses = [];
    a.onlineResult = null;
    a.loginError = errorText(e);
    toast("登录校验失败：" + a.loginError, "err");
  } finally {
    a.loginBusy = false;
    refresh();
  }
}

async function actionLoginQr(refresh: () => void): Promise<void> {
  const a = S.assignments;
  if (a.qrBusy) return;
  stopQrPolling();
  a.qrBusy = true;
  a.loginError = "";
  a.qrImage = "";
  a.qrToken = "";
  a.qrStatus = "正在生成二维码…";
  refresh();
  try {
    const res = await onlineQrcodeStart("zhihuishu");
    a.qrImage = String(res.image || "");
    a.qrToken = String(res.token || "");
    a.qrStatus = "请用知到 App 扫描二维码";
    if (!a.qrImage || !a.qrToken) throw new Error("没有获取到有效的登录二维码，请重试");
  } catch (e) {
    a.loginError = errorText(e);
    a.qrStatus = "";
    a.qrImage = "";
    a.qrToken = "";
  } finally {
    a.qrBusy = false;
    refresh();
    if (a.qrToken && a.platform === "zhihuishu") startQrPolling("zhihuishu", a.qrToken, refresh);
  }
}

function actionLogout(refresh: () => void): void {
  const a = S.assignments;
  stopQrPolling();
  a.cookie = "";
  a.loginProfile = null;
  a.loginCourses = [];
  a.loginStatus = "";
  a.loginError = "";
  a.loginUser = "";
  a.loginPass = "";
  a.qrImage = "";
  a.qrToken = "";
  a.qrStatus = "";
  a.qrBusy = false;
  a.loginBusy = false;
  a.onlineResult = null;
  a.onlineError = "";
  a.url = "";
  a.courseId = "";
  refresh();
  toast("已退出登录");
}

async function runOnlineFetch(refresh: () => void, urlOverride?: string): Promise<void> {
  const a = S.assignments;
  if (a.onlineBusy) return;
  const p = a.platform;
  const def = platformOf(p);
  if (!def.id || def.status === "unsupported") {
    a.onlineError = "CourseGrading 是学校内网的 C 语言程序设计学习系统，暂不支持直接接入。请改用本地文件或粘贴文本导入。";
    refresh();
    return;
  }
  if (p === "unipus" || p === "zhihuishu") {
    if (!String(urlOverride ?? a.url).trim()) {
      a.onlineError = `${def.name}抓取题面需要作业页面链接，请先粘贴链接；也可以登录后查看课程，或直接用「粘贴文本」导入题面。`;
      refresh();
      return;
    }
  } else if (!a.cookie.trim()) {
    a.onlineError = "请先在登录卡片登录，或粘贴已登录网页的 Cookie 请求头（F12 → 网络 → 任意请求 → 请求标头里的 Cookie）。";
    refresh();
    return;
  }
  if (!(await confirmReplaceDraft())) return;
  a.onlineBusy = true;
  a.onlineError = "";
  refresh();
  try {
    const res = await assignmentFetchOnline({
      platform: p,
      cookie: a.cookie.trim(),
      url: String(urlOverride ?? a.url).trim(),
      course_id: a.courseId.trim(),
      host: a.host.trim()
    });
    a.onlineResult = res;
    if (res.draft && typeof res.draft === "object" && Array.isArray(res.draft.questions) && res.draft.questions.length > 0) {
      acceptDraft(res.draft);
    }
    const stage = String(res.stage || "");
    if (res.message) toast(String(res.message), stage === "draft" ? "ok" : "ok");
  } catch (e) {
    a.onlineError = errorText(e);
    toast("读取失败：" + a.onlineError, "err");
  } finally {
    a.onlineBusy = false;
    refresh();
    if (a.draft) scrollToDraft();
  }
}

async function actionSaveDraft(refresh: () => void): Promise<void> {
  const a = S.assignments;
  const d = a.draft;
  if (!d || a.saveBusy) return;
  const err = validateDraft(d);
  if (err) {
    a.draftError = err;
    toast(err, "err");
    refresh();
    const target = document.querySelector(`.asg-draft-q[data-qindex="${Math.min((Array.isArray(d.questions) ? d.questions.length : 1) - 1, 0)}"]`) as HTMLElement | null;
    if (target && err.includes("题干")) {
      const bad = (d.questions || []).findIndex((q: AnyObj) => !String(q.stem ?? "").trim());
      const el = bad >= 0 ? document.querySelector(`[data-asg-field="stem"][data-i="${bad}"]`) as HTMLElement | null : null;
      if (el) el.focus();
    }
    return;
  }
  a.saveBusy = true;
  a.draftError = "";
  refresh();
  try {
    const res = await assignmentSave(d);
    if (Array.isArray(res.assignments)) a.list = res.assignments;
    else if (res.assignment) a.list = [res.assignment, ...a.list.filter((x) => x.id !== res.assignment.id)];
    const newId = String(res.assignment?.id || "");
    a.draft = null;
    a.draftDirty = false;
    a.onlineResult = null;
    a.onlineError = "";
    a.parseText = "";
    a.parseTitle = "";
    toast("作业已保存到作业本");
    a.saveBusy = false;
    if (newId) {
      resetQuizState(newId);
      go("/assignments/quiz/" + encodeURIComponent(newId));
    } else {
      go("/assignments");
    }
  } catch (e) {
    a.draftError = errorText(e);
    toast("保存失败：" + a.draftError, "err");
    a.saveBusy = false;
    refresh();
  }
}

/* ---------------- 错题本联动 ---------------- */

function guessSubjectId(asg: AnyObj): string {
  const subs = S.study?.bank?.subjects || [];
  const text = `${asg.course || ""} ${asg.title || ""}`.toLowerCase();
  const rules: Array<[string, string[]]> = [
    ["m", ["高等数学", "高数", "微积分"]],
    ["d", ["数字电路", "数字逻辑"]],
    ["p", ["程序设计", "c语言", "c 语言", "c program", "编程"]],
    ["e", ["大学英语", "新视野", "英语"]],
    ["s", ["软件工程"]]
  ];
  for (const [id, words] of rules) {
    if (words.some((w) => text.includes(w))) {
      const sub = subs.find((s: AnyObj) => String(s.id) === id);
      if (sub) return id;
    }
  }
  const byName = subs.find((s: AnyObj) => String(s.name || "") && text.includes(String(s.name).toLowerCase()));
  return byName ? String(byName.id) : "";
}

async function performAddWrong(asg: AnyObj, q: AnyObj, subject: string, refresh: () => void): Promise<void> {
  const a = S.assignments;
  const aid = String(asg.id || "");
  const qid = String(q.id || "");
  const key = aid + ":" + qid;
  if (a.wrongBusy === key) return;
  a.wrongBusy = key;
  refresh();
  try {
    const type = normType(q.type);
    const snapId = `asg-${aid}-${qid}`;
    const res = await studyAddSnapshot({
      questionId: snapId,
      subject,
      chapterId: "sy",
      question: {
        id: snapId,
        type,
        stem: String(q.stem ?? ""),
        opts: type === "choice" ? (Array.isArray(q.opts) ? q.opts : []) : [],
        ans: q.ans ?? null,
        ansText: String(q.ansText ?? ""),
        exp: String(q.exp ?? "")
      }
    });
    if (S.study) {
      if (res.state && typeof res.state === "object") S.study.state = normalizeStudyState(res.state);
      if (res.overview && Array.isArray(res.overview.subjects)) S.study.overview = res.overview;
    }
    S.ui.wrongData.key = "";
    a.wrongAdded[key] = true;
    const subName = S.study?.bank?.subjects?.find((s: AnyObj) => String(s.id) === subject)?.name || subject;
    toast(`已加入期末错题本 · ${subName}`);
  } catch (e) {
    toast("加入错题本失败：" + errorText(e), "err");
  } finally {
    a.wrongBusy = "";
    refresh();
  }
}

async function actionAddWrong(aid: string, qid: string, refresh: () => void): Promise<void> {
  const asg = findAssignment(aid);
  if (!asg) return;
  const qs: AnyObj[] = Array.isArray(asg.questions) ? asg.questions : [];
  const q = qs.find((x) => String(x.id || "") === qid);
  if (!q) { toast("找不到这道题", "err"); return; }
  const guessed = guessSubjectId(asg);
  if (guessed) { await performAddWrong(asg, q, guessed, refresh); return; }
  const subs: AnyObj[] = S.study?.bank?.subjects?.length ? S.study.bank.subjects : [{ id: "m", name: "高等数学" }];
  const options = subs.map((s) => `<option value="${esc(s.id)}">${esc(s.name)}</option>`).join("");
  const modal = showModal(
    `<form id="asg-wrong-form" class="modal-form">
      <div class="modal-head"><div class="modal-icon">${icon("wrong", 22)}</div><div><h3>加入期末错题本</h3><p>没有从课程名自动识别出所属科目，请选择后再加入。</p></div></div>
      <div class="field"><label for="asg-wrong-subject">所属科目</label><select id="asg-wrong-subject" class="select">${options}</select></div>
      <div class="modal-actions"><button type="button" class="btn btn-ghost" data-modal-close>取消</button><button type="submit" class="btn btn-primary">${icon("plus", 16)} 加入错题本</button></div>
    </form>`
  );
  const form = modal.wrap.querySelector("#asg-wrong-form") as HTMLFormElement | null;
  if (!form) return;
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const sel = form.querySelector("#asg-wrong-subject") as HTMLSelectElement | null;
    const subject = sel?.value || "m";
    modal.close();
    await performAddWrong(asg, q, subject, refresh);
  });
}

/* ---------------- 事件处理 ---------------- */

export function handleAssignmentInput(t: HTMLInputElement | HTMLTextAreaElement): boolean {
  const a = S.assignments;
  const ds = t.dataset;
  if (ds.asgOnline !== undefined) {
    const k = ds.asgOnline;
    if (k === "cookie" || k === "url" || k === "courseId" || k === "host") a[k] = t.value;
    return true;
  }
  if (ds.asgLogin !== undefined) {
    if (ds.asgLogin === "user") a.loginUser = t.value;
    else if (ds.asgLogin === "pass") a.loginPass = t.value;
    return true;
  }
  if (ds.asgText !== undefined) {
    if (ds.asgText === "text") a.parseText = t.value;
    else if (ds.asgText === "title") a.parseTitle = t.value;
    return true;
  }
  if (ds.asgAnswer !== undefined) {
    a.quizInputs[ds.asgAnswer] = t.value;
    return true;
  }
  if (ds.asgField !== undefined) {
    const d = a.draft;
    if (!d) return true;
    const f = ds.asgField;
    if (f === "title" || f === "course" || f === "dueDate") {
      d[f] = t.value;
      a.draftDirty = true;
      return true;
    }
    const i = Number(ds.i);
    const q = Array.isArray(d.questions) ? d.questions[i] : null;
    if (!q) return true;
    if (f === "stem" || f === "exp") {
      q[f] = t.value;
      a.draftDirty = true;
      return true;
    }
    if (f === "ansText") {
      q.ansText = t.value;
      q.ans = null;
      a.draftDirty = true;
      return true;
    }
    if (f === "opt") {
      const j = Number(ds.j);
      if (!Array.isArray(q.opts)) q.opts = [];
      convertChoiceAnswerToLetter(q);
      q.opts[j] = t.value;
      a.draftDirty = true;
      return true;
    }
    return true;
  }
  return false;
}

export async function handleAssignmentChange(
  t: HTMLInputElement | HTMLSelectElement,
  refresh: () => void
): Promise<boolean> {
  const a = S.assignments;
  if (t.id === "asg-file" && t instanceof HTMLInputElement) {
    const file = t.files && t.files[0];
    t.value = "";
    if (file) await importAssignmentFile(file, refresh);
    return true;
  }
  const sel = (t as HTMLElement).dataset.asgSelect;
  if (!sel) return false;
  const d = a.draft;
  if (!d || !Array.isArray(d.questions)) return true;
  const i = Number((t as HTMLElement).dataset.i);
  const q = d.questions[i];
  if (!q) return true;
  if (sel === "type") {
    const old = normType(q.type);
    const nt = normType(t.value);
    if (old === "choice") convertChoiceAnswerToLetter(q);
    q.type = nt;
    q.ans = null;
    if (nt === "choice") {
      q.opts = ["", "", "", ""];
      if (old !== "choice") q.ansText = "";
    } else {
      q.opts = [];
      if (nt === "tf") q.ansText = tfDisplay(q);
      else if (old === "choice" || old === "tf") q.ansText = "";
    }
    a.draftDirty = true;
    a.draftError = "";
    refresh();
    return true;
  }
  if (sel === "choice-ans") {
    const raw = t.value;
    q.ans = null;
    q.ansText = raw === "" ? "" : letterOf(Number(raw));
    a.draftDirty = true;
    refresh();
    return true;
  }
  if (sel === "tf-ans") {
    q.ans = null;
    q.ansText = t.value;
    a.draftDirty = true;
    refresh();
    return true;
  }
  return true;
}

export async function handleAssignmentAction(act: string, el: HTMLElement, refresh: () => void): Promise<void> {
  const a = S.assignments;
  const ds = el.dataset;
  switch (act) {
    case "asg-refresh":
      await loadAssignments(true, true);
      refresh();
      break;
    case "asg-open-import":
      a.draftError = "";
      a.onlineError = "";
      a.importTab = a.importTab || "file";
      go("/assignments/import");
      break;
    case "asg-back-list":
      go("/assignments");
      break;
    case "asg-tab":
      a.importTab = (ds.tab === "text" || ds.tab === "online") ? ds.tab : "file";
      a.draftError = "";
      if (a.importTab !== "online") {
        stopQrPolling();
        a.qrImage = "";
        a.qrToken = "";
        a.qrStatus = "";
        a.qrBusy = false;
        a.loginError = "";
      }
      refresh();
      break;
    case "asg-parse-text":
      await actionParseText(refresh);
      break;
    case "asg-platform":
      stopQrPolling();
      a.platform = ds.platform || "yuketang";
      a.url = "";
      a.courseId = "";
      a.onlineError = "";
      a.onlineResult = null;
      a.cookie = "";
      a.loginUser = "";
      a.loginPass = "";
      a.loginBusy = false;
      a.loginError = "";
      a.loginStatus = "";
      a.loginProfile = null;
      a.loginCourses = [];
      a.qrImage = "";
      a.qrToken = "";
      a.qrStatus = "";
      a.qrBusy = false;
      refresh();
      break;
    case "asg-login-password":
      await actionLoginPassword(refresh);
      break;
    case "asg-login-cookie":
      await actionLoginCookie(refresh);
      break;
    case "asg-login-qr":
      await actionLoginQr(refresh);
      break;
    case "asg-logout":
      actionLogout(refresh);
      break;
    case "asg-online-fetch":
      await runOnlineFetch(refresh);
      break;
    case "asg-online-courses":
      a.url = "";
      a.courseId = "";
      a.onlineResult = null;
      await runOnlineFetch(refresh, "");
      break;
    case "asg-pick-course":
      a.courseId = ds.id || "";
      a.url = "";
      a.onlineResult = null;
      await runOnlineFetch(refresh, "");
      break;
    case "asg-fetch-item": {
      const url = ds.url || "";
      if (!url) break;
      a.url = url;
      a.courseId = "";
      a.onlineResult = null;
      await runOnlineFetch(refresh, url);
      break;
    }
    case "asg-open-external": {
      const url = ds.url || "";
      if (!url) break;
      try { await openExternal(url); } catch (e) { toast("打开链接失败：" + errorText(e), "err"); }
      break;
    }
    case "asg-draft-del": {
      const d = a.draft;
      const i = Number(ds.i);
      if (!d || !Array.isArray(d.questions) || !d.questions[i]) break;
      const ok = await confirmDialog({ title: "移除这道题？", message: `将从当前草稿中移除第 ${i + 1} 题，保存前不会影响已有作业。`, confirmText: "移除", danger: true });
      if (!ok) break;
      d.questions.splice(i, 1);
      a.draftDirty = true;
      refresh();
      break;
    }
    case "asg-draft-add": {
      const d = a.draft;
      if (!d) break;
      if (!Array.isArray(d.questions)) d.questions = [];
      d.questions.push({ type: "short", stem: "", opts: [], ans: null, ansText: "", exp: "" });
      a.draftDirty = true;
      a.draftError = "";
      refresh();
      const idx = d.questions.length - 1;
      window.setTimeout(() => {
        const input = document.querySelector(`[data-asg-field="stem"][data-i="${idx}"]`) as HTMLElement | null;
        if (input) { input.scrollIntoView({ block: "center", behavior: "smooth" }); input.focus({ preventScroll: true }); }
      }, 60);
      break;
    }
    case "asg-draft-add-opt": {
      const i = Number(ds.i);
      const d = a.draft;
      if (!d) break;
      updateDraftQuestion(i, (q) => {
        if (!Array.isArray(q.opts)) q.opts = [];
        if (q.opts.length >= 8) return;
        convertChoiceAnswerToLetter(q);
        q.opts.push("");
      });
      refresh();
      const q = d.questions?.[i];
      if (q) {
        const j = q.opts.length - 1;
        window.setTimeout(() => {
          const input = document.querySelector(`[data-asg-field="opt"][data-i="${i}"][data-j="${j}"]`) as HTMLElement | null;
          if (input) input.focus({ preventScroll: true });
        }, 50);
      }
      break;
    }
    case "asg-draft-del-opt": {
      const i = Number(ds.i);
      const j = Number(ds.j);
      updateDraftQuestion(i, (q) => {
        if (!Array.isArray(q.opts)) return;
        const idx = deriveChoiceIndex(q);
        q.ans = null;
        if (idx >= 0) {
          if (idx === j) q.ansText = "";
          else if (idx > j) q.ansText = letterOf(idx - 1);
          else q.ansText = letterOf(idx);
        }
        q.opts.splice(j, 1);
      });
      refresh();
      break;
    }
    case "asg-discard": {
      if (!a.draft || a.saveBusy) break;
      const ok = await confirmDialog({ title: "放弃作业草稿？", message: "当前草稿里的修改和题目都会丢弃，已有作业不受影响。", confirmText: "放弃草稿", danger: true });
      if (!ok) break;
      a.draft = null;
      a.draftDirty = false;
      a.draftError = "";
      refresh();
      break;
    }
    case "asg-save":
      await actionSaveDraft(refresh);
      break;
    case "asg-open": {
      const id = ds.id || "";
      if (!id) break;
      resetQuizState(id);
      go("/assignments/quiz/" + encodeURIComponent(id));
      break;
    }
    case "asg-delete": {
      const id = ds.id || "";
      const title = ds.title || "这份作业";
      if (!id) break;
      const ok = await confirmDialog({ title: "删除作业？", message: `「${title}」及其作答记录会被删除，且无法恢复。`, confirmText: "删除作业", danger: true });
      if (!ok) break;
      try {
        const res = await assignmentDelete(id);
        if (Array.isArray(res.assignments)) a.list = res.assignments;
        else a.list = a.list.filter((x) => String(x.id || "") !== id);
        toast("作业已删除");
        if (S.route.main === "assignments" && S.route.sub === "quiz" && S.route.id === id) go("/assignments");
        else refresh();
      } catch (e) {
        toast("删除失败：" + errorText(e), "err");
      }
      break;
    }
    case "asg-quiz-goto":
    case "asg-quiz-prev":
    case "asg-quiz-next": {
      const target = Number(ds.index);
      if (!isFinite(target)) break;
      const asg = findAssignment(S.route.id);
      const total = asg && Array.isArray(asg.questions) ? asg.questions.length : 0;
      if (!total) break;
      a.quizIndex = Math.max(0, Math.min(total - 1, target));
      refresh();
      break;
    }
    case "asg-quiz-finish":
      go("/assignments");
      break;
    case "asg-quiz-option": {
      if (a.quizBusy) break;
      const asg = findAssignment(S.route.id);
      const qs: AnyObj[] = asg && Array.isArray(asg.questions) ? asg.questions : [];
      const q = qs[Math.max(0, Math.min(a.quizIndex, qs.length - 1))];
      if (!asg || !q) break;
      const qid = String(q.id || "");
      if (progressOf(asg, qid)) break;
      const val = ds.val || "";
      if (!val) break;
      a.quizBusy = true;
      refresh();
      try {
        const res = await assignmentAnswer(String(asg.id || ""), qid, val);
        if (Array.isArray(res.assignments)) a.list = res.assignments;
        else if (res.assignment) a.list = a.list.map((x) => String(x.id) === String(res.assignment.id) ? res.assignment : x);
      } catch (e) {
        toast("提交失败：" + errorText(e), "err");
      } finally {
        a.quizBusy = false;
        refresh();
      }
      break;
    }
    case "asg-quiz-submit": {
      if (a.quizBusy) break;
      const asg = findAssignment(S.route.id);
      const qs: AnyObj[] = asg && Array.isArray(asg.questions) ? asg.questions : [];
      const qid = ds.qid || "";
      const q = qs.find((x) => String(x.id || "") === qid);
      if (!asg || !q) break;
      const answer = String(a.quizInputs[qid] ?? "").trim();
      if (!answer) { toast("先写下你的答案再提交", "err"); break; }
      a.quizBusy = true;
      refresh();
      try {
        const res = await assignmentAnswer(String(asg.id || ""), qid, answer);
        if (Array.isArray(res.assignments)) a.list = res.assignments;
        else if (res.assignment) a.list = a.list.map((x) => String(x.id) === String(res.assignment.id) ? res.assignment : x);
      } catch (e) {
        toast("提交失败：" + errorText(e), "err");
      } finally {
        a.quizBusy = false;
        refresh();
      }
      break;
    }
    case "asg-quiz-self": {
      if (a.quizBusy) break;
      const asg = findAssignment(S.route.id);
      const qid = ds.qid || "";
      if (!asg || !qid) break;
      a.quizBusy = true;
      refresh();
      try {
        const res = await assignmentSelf(String(asg.id || ""), qid, ds.ok === "1");
        if (Array.isArray(res.assignments)) a.list = res.assignments;
        else if (res.assignment) a.list = a.list.map((x) => String(x.id) === String(res.assignment.id) ? res.assignment : x);
      } catch (e) {
        toast("保存自评失败：" + errorText(e), "err");
      } finally {
        a.quizBusy = false;
        refresh();
      }
      break;
    }
    case "asg-quiz-reset": {
      const asg = findAssignment(S.route.id);
      const qid = ds.qid || "";
      if (!asg || !qid) break;
      try {
        const res = await assignmentReset(String(asg.id || ""), qid);
        if (Array.isArray(res.assignments)) a.list = res.assignments;
        else if (res.assignment) a.list = a.list.map((x) => String(x.id) === String(res.assignment.id) ? res.assignment : x);
        delete a.quizInputs[qid];
        toast("本题已重置，可以重新作答");
        refresh();
      } catch (e) {
        toast("重置失败：" + errorText(e), "err");
      }
      break;
    }
    case "asg-quiz-reset-all": {
      const id = ds.id || S.route.id;
      if (!id) break;
      const ok = await confirmDialog({ title: "重置全部作答？", message: "这份作业的所有作答记录、正确率和自评都会被清空，题目本身不受影响。", confirmText: "重置全部", danger: true });
      if (!ok) break;
      try {
        const res = await assignmentReset(id);
        if (Array.isArray(res.assignments)) a.list = res.assignments;
        else if (res.assignment) a.list = a.list.map((x) => String(x.id) === String(res.assignment.id) ? res.assignment : x);
        a.quizInputs = {};
        a.quizIndex = 0;
        a.wrongAdded = {};
        toast("已重置全部作答");
        refresh();
      } catch (e) {
        toast("重置失败：" + errorText(e), "err");
      }
      break;
    }
    case "asg-add-wrong": {
      const aid = ds.aid || S.route.id;
      const qid = ds.qid || "";
      if (aid && qid) await actionAddWrong(aid, qid, refresh);
      break;
    }
    default:
      break;
  }
}
