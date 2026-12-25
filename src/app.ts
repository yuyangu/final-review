import { S, currentSubjectId, go, parseRoute, type EditorState, type Route } from "./state";
import {
  appImportLegacyShuyuan, appInfo, appMigrationInfo, dataExportBackup, dataImportBackup, errorText,
  openExternal, openUpdateInstaller, shuyuanAddImage, shuyuanBootstrap, shuyuanBuildPaper,
  shuyuanCreateTemplate, shuyuanDeleteTemplate, shuyuanDuplicateTemplate, shuyuanImageData,
  shuyuanImportHarPath, shuyuanImportHarText, shuyuanLogin, shuyuanLogout, shuyuanPaper, shuyuanPapers,
  shuyuanPoints, shuyuanRecordDetail, shuyuanRecords, shuyuanRemoveImage, shuyuanSaveDraft,
  shuyuanSetDemo, shuyuanSetToken, shuyuanSubmitPaper, shuyuanTypes, shuyuanUpdateTemplate,
  studyAddSnapshot, studyAnswer, studyBootstrap, studyCardReview, studyMarkMastered, studyMarkWrongMastered,
  studyReviewWrong, studyUpdateSettings, studyWrongbook, syncGetConfig, syncNow, syncSaveConfig,
  updateCheck, updateDownload
} from "./api";
import {
  blankRule, chaptersOf, dataUrlFromImageData, examDateOf, flattenTypes, knowledgeLabel, normalizeStudyState,
  normalizeWrongResult, pad2, pickUpdatePackage, questionById, questionsOf, resultItems, sumRules,
  chapterOf
} from "./domain";
import {
  closeTopModal, confirmDialog, esc, icon, openImageModal, setButtonBusy, showModal, toast
} from "./ui";
import { previewAnswerHtml, insertSnippetText, MATH_SNIPPETS, insideMathAt } from "./math";
import { brandMark, bottomNavHtml, sidebarHtml, topbarHtml } from "./views/shell";
import { renderOverview } from "./views/overview";
import { renderFinals } from "./views/finals";
import { renderShuyuan } from "./views/shuyuan";
import { renderProfile } from "./views/profile";
import {
  handleAssignmentAction, handleAssignmentChange, handleAssignmentInput, loadAssignments,
  prepareAssignmentRoute, renderAssignments
} from "./views/assignments";
import type { AnyObj, ShuyuanPaper } from "./types";

const appEl = () => document.getElementById("app") as HTMLElement;
let pendingFocus: string | null = null;
let actionLock = false;
let saveTemplateBusy = false;
let quickBusy = false;

function flash(msg: string, type: "ok" | "err" = "ok"): void {
  toast(msg, type);
}

function bootSplash(): string {
  return `<div class="boot-screen">
    <div class="boot-glow"></div>
    <div class="boot-logo">${brandMark(58)}</div>
    <h1>FinalReview</h1>
    <p>正在准备期末学习台…</p>
    <div class="boot-bar"><i></i></div>
  </div>`;
}

/* ---------------- 数据加载 ---------------- */

async function loadStudy(showToast = false): Promise<void> {
  S.studyLoading = true;
  try {
    const snap = await studyBootstrap();
    S.study = snap;
    S.studyError = "";
    const subs = snap.bank.subjects || [];
    if (!subs.some((s) => s.id === S.ui.subjectId)) {
      S.ui.subjectId = subs[0]?.id || "";
      S.ui.lookupSubject = "";
      S.ui.lookupChapterId = null;
    }
  } catch (e) {
    S.studyError = errorText(e);
    if (showToast) flash("读取学习数据失败：" + S.studyError, "err");
  } finally {
    S.studyLoading = false;
  }
}

async function loadShuyuan(showToast = false): Promise<void> {
  S.shuyuan.loading = true;
  try {
    const boot = await shuyuanBootstrap();
    S.shuyuan.boot = boot;
    S.shuyuan.papers = boot.papers || [];
    S.shuyuan.error = "";
    const cs = boot.courses || [];
    if (cs.length && !cs.some((c) => String(c.courseId ?? c.id) === String(S.shuyuan.courseId))) {
      S.shuyuan.courseId = cs[0].courseId ?? cs[0].id ?? "";
    }
  } catch (e) {
    const msg = errorText(e);
    S.shuyuan.error = msg;
    if (!S.shuyuan.boot) {
      S.shuyuan.boot = {
        ok: false, demo: false, hasToken: false,
        auth: { ok: false, error: msg }, courses: [], templates: [], papers: [],
        savedUser: "", dataDir: ""
      };
    }
    if (showToast) flash("读取数苑状态失败：" + msg, "err");
  } finally {
    S.shuyuan.loading = false;
  }
}

async function loadPapers(): Promise<void> {
  try {
    S.shuyuan.papers = await shuyuanPapers();
    if (S.shuyuan.boot) S.shuyuan.boot.papers = S.shuyuan.papers;
  } catch {
    // 保留 bootstrap 里已有的答卷列表，不打断主流程。
  }
}

async function loadAppInfo(showToast = false): Promise<void> {
  try {
    S.app.info = await appInfo();
    S.app.infoError = "";
  } catch (e) {
    S.app.infoError = errorText(e);
    if (showToast) flash("读取应用信息失败：" + S.app.infoError, "err");
  }
}

async function loadSync(showToast = false): Promise<void> {
  S.app.syncLoading = true;
  try {
    S.app.sync = await syncGetConfig();
    S.app.syncError = "";
  } catch (e) {
    S.app.syncError = errorText(e);
    if (showToast) flash("读取同步配置失败：" + S.app.syncError, "err");
  } finally {
    S.app.syncLoading = false;
  }
}

async function loadMigration(showToast = false): Promise<void> {
  try {
    S.app.migration = await appMigrationInfo();
    S.app.migrationError = "";
  } catch (e) {
    S.app.migrationError = errorText(e);
    if (showToast) flash("读取迁移状态失败：" + S.app.migrationError, "err");
  }
}

function authOk(): boolean {
  return !!S.shuyuan.boot?.auth?.ok;
}

function courses(): AnyObj[] {
  return S.shuyuan.boot?.courses || [];
}

function courseIdOf(c: AnyObj): string | number {
  return c?.courseId ?? c?.id ?? "";
}

function courseLabel(c: AnyObj): string {
  return String(c?.courseName || c?.name || c?.courseTitle || ("课程 " + courseIdOf(c)));
}

function currentRecordsCourse(): string | number {
  const cs = courses();
  const want = S.shuyuan.recordsCourseId || S.shuyuan.courseId || S.shuyuan.paper?.courseId || "";
  if (want && cs.some((c) => String(courseIdOf(c)) === String(want))) return want;
  if (want && !cs.length) return want;
  return cs[0] ? courseIdOf(cs[0]) : "";
}

function applyStudyResponse(res: AnyObj | null | undefined): void {
  if (!res || !S.study) return;
  if (res.state && typeof res.state === "object" && res.state.masteredPoints) {
    S.study.state = normalizeStudyState(res.state);
  }
  const ov = res.overview && Array.isArray(res.overview.subjects) ? res.overview
    : (res.stats && Array.isArray(res.stats.subjects) ? res.stats : null);
  if (ov) S.study.overview = ov;
  if (res.updatedAt) S.study.state.updatedAt = res.updatedAt;
}

/* ---------------- 错题本 / 卡片 / 刷题 数据 ---------------- */

function wrongKey(): string {
  const scope = S.ui.wrongScope;
  const sid = scope === "all" ? "" : currentSubjectId();
  return `${scope}|${sid}|${S.ui.wrongIncludeMastered ? "1" : "0"}`;
}

async function ensureWrongData(force = false): Promise<void> {
  const key = wrongKey();
  if (!force && S.ui.wrongData.key === key && !S.ui.wrongData.error) return;
  if (!force && S.ui.wrongData.key === key && S.ui.wrongData.loading) return;
  S.ui.wrongData = { ...S.ui.wrongData, key, loading: true, error: "" };
  try {
    const params: AnyObj = { include_mastered: S.ui.wrongIncludeMastered };
    if (S.ui.wrongScope !== "all") params.subject_id = currentSubjectId();
    const res = await studyWrongbook(params);
    S.ui.wrongData = normalizeWrongResult(res, key);
    applyStudyResponse(res);
  } catch (e) {
    S.ui.wrongData = {
      items: [], count: 0, activeCount: 0, dueCount: 0, loading: false, error: errorText(e), key
    };
  }
}

function deckCards(): AnyObj[] {
  const st = S.study;
  if (!st) return [];
  const sid = currentSubjectId();
  const remembered = new Set(st.state.rememberedCards || []);
  const all = chaptersOf(st.bank, sid).flatMap((ch) =>
    (ch.formulas || []).map((f) => ({ ...f, chapterId: ch.id, chapterName: ch.name }))
  );
  return S.ui.cardFilter === "unseen" ? all.filter((f) => !remembered.has(f.id)) : all;
}

function updateStateAfterCard(cardId: string, res: AnyObj, remembered: boolean): void {
  if (!S.study) return;
  applyStudyResponse(res);
  if (res.state) return;
  const state = S.study.state;
  const isRemembered = typeof res.isRemembered === "boolean" ? res.isRemembered : remembered;
  const count = res.count != null ? Number(res.count) : Math.max(0, (Number(state.cards[cardId]) || 0) + (remembered ? 1 : 0));
  state.cards[cardId] = count;
  const set = new Set(state.rememberedCards || []);
  if (isRemembered || count > 0 && remembered) set.add(cardId); else set.delete(cardId);
  state.rememberedCards = Array.from(set);
}

/* ---------------- 试卷载入与草稿 ---------------- */

function cacheKey(logId: string, imageId: string): string {
  return `${logId}:${imageId}`;
}

async function prefetchImages(logId: string, paper: ShuyuanPaper): Promise<void> {
  const ids = new Set<string>();
  for (const arr of Object.values(paper.images || {})) {
    if (Array.isArray(arr)) for (const im of arr) if (im && im.id != null) ids.add(String(im.id));
  }
  for (const arr of [paper.result, paper.result?.items]) {
    if (Array.isArray(arr)) {
      for (const item of arr) {
        if (item && Array.isArray(item.images)) for (const im of item.images) if (im && im.id != null) ids.add(String(im.id));
      }
    }
  }
  await Promise.all(Array.from(ids).map(async (id) => {
    if (S.shuyuan.imageCache[cacheKey(logId, id)]) return;
    try {
      const url = await shuyuanImageData(logId, id);
      if (url) S.shuyuan.imageCache[cacheKey(logId, id)] = url;
    } catch { /* 单张图片缺失不阻塞整卷 */ }
  }));
}

async function prefetchRecordImages(logId: string, items: AnyObj[]): Promise<void> {
  const ids = new Set<string>();
  for (const it of items || []) {
    const q = it?.question || {};
    for (const im of (Array.isArray(it?.images) ? it.images : []).concat(Array.isArray(q.images) ? q.images : [])) {
      if (im && im.id != null) ids.add(String(im.id));
    }
  }
  await Promise.all(Array.from(ids).map(async (id) => {
    if (S.shuyuan.imageCache[cacheKey(logId, id)]) return;
    try {
      const url = await shuyuanImageData(logId, id);
      if (url) S.shuyuan.imageCache[cacheKey(logId, id)] = url;
    } catch { /* ignore */ }
  }));
}

async function loadPaper(logId: string): Promise<void> {
  if (S.shuyuan.draftTimer != null) { clearTimeout(S.shuyuan.draftTimer); S.shuyuan.draftTimer = null; }
  S.shuyuan.paperLoading = true;
  S.shuyuan.paperError = "";
  if (!S.shuyuan.paper || String(S.shuyuan.paper.logId) !== String(logId)) {
    S.shuyuan.paper = null;
    S.shuyuan.answers = {};
  }
  try {
    const paper = await shuyuanPaper(logId);
    await prefetchImages(String(paper.logId || logId), paper);
    S.shuyuan.paper = paper;
    S.shuyuan.answers = { ...(paper.answers || {}) };
    S.shuyuan.draftDirty = false;
    S.shuyuan.draftStatus = "";
  } catch (e) {
    S.shuyuan.paperError = errorText(e);
  } finally {
    S.shuyuan.paperLoading = false;
  }
}

async function loadRecord(logId: string, courseId?: string | number): Promise<void> {
  S.shuyuan.recordLoading = true;
  S.shuyuan.recordError = "";
  S.shuyuan.recordView = null;
  const cid = courseId || S.shuyuan.recordsCourseId || S.shuyuan.courseId || S.shuyuan.paper?.courseId || courses()[0]?.courseId || "";
  if (!cid) {
    S.shuyuan.recordError = "还没有可用课程，请先到数苑设置登录或开启离线演示。";
    S.shuyuan.recordLoading = false;
    return;
  }
  try {
    const res = await shuyuanRecordDetail(cid, logId);
    const items = Array.isArray(res.items) ? res.items : [];
    await prefetchRecordImages(logId, items);
    S.shuyuan.recordView = { record: res.record || {}, items, logId, courseId: cid };
  } catch (e) {
    S.shuyuan.recordError = errorText(e);
  } finally {
    S.shuyuan.recordLoading = false;
  }
}

function draftStatusDom(text: string): void {
  const el = document.getElementById("autosave-note");
  if (el) el.textContent = text;
}

async function performDraftSave(manual = false): Promise<void> {
  const paper = S.shuyuan.paper;
  if (!paper || paper.status === "submitted") return;
  if (S.shuyuan.draftTimer != null) { clearTimeout(S.shuyuan.draftTimer); S.shuyuan.draftTimer = null; }
  if (S.shuyuan.draftSaving) return;
  const logId = String(paper.logId);
  const snapshot = { ...S.shuyuan.answers };
  S.shuyuan.draftSaving = true;
  S.shuyuan.draftStatus = "正在保存草稿…";
  draftStatusDom(S.shuyuan.draftStatus);
  let ok = false;
  try {
    await shuyuanSaveDraft(logId, snapshot);
    ok = true;
    S.shuyuan.draftStatus = `草稿已保存 ${pad2(new Date().getHours())}:${pad2(new Date().getMinutes())}`;
    draftStatusDom(S.shuyuan.draftStatus);
    if (JSON.stringify(S.shuyuan.answers) === JSON.stringify(snapshot)) S.shuyuan.draftDirty = false;
    if (manual) flash("草稿已保存");
  } catch (e) {
    S.shuyuan.draftStatus = "自动保存失败，可点「保存草稿」重试";
    draftStatusDom(S.shuyuan.draftStatus);
    if (manual) flash("保存草稿失败：" + errorText(e), "err");
  } finally {
    S.shuyuan.draftSaving = false;
    if (ok && S.shuyuan.draftDirty && S.shuyuan.paper && String(S.shuyuan.paper.logId) === logId) {
      if (S.shuyuan.draftTimer != null) clearTimeout(S.shuyuan.draftTimer);
      S.shuyuan.draftTimer = window.setTimeout(() => {
        S.shuyuan.draftTimer = null;
        void performDraftSave(false);
      }, 500);
    }
  }
}

function queueDraft(): void {
  const paper = S.shuyuan.paper;
  if (!paper || paper.status === "submitted") return;
  S.shuyuan.draftDirty = true;
  S.shuyuan.draftStatus = "正在保存草稿…";
  draftStatusDom(S.shuyuan.draftStatus);
  if (S.shuyuan.draftTimer != null) clearTimeout(S.shuyuan.draftTimer);
  S.shuyuan.draftTimer = window.setTimeout(() => {
    S.shuyuan.draftTimer = null;
    void performDraftSave(false);
  }, 800);
}

async function flushDraftIfNeeded(): Promise<void> {
  if (S.shuyuan.paper && S.shuyuan.paper.status !== "submitted" && S.shuyuan.draftDirty) {
    await performDraftSave(false);
  }
}

function autoGrow(ta: HTMLTextAreaElement | HTMLInputElement): void {
  ta.style.height = "auto";
  ta.style.height = Math.min(460, Math.max(ta.dataset.quizInput != null ? 110 : 88, ta.scrollHeight)) + "px";
}

function updatePaperPreviewDom(qa: string): void {
  const paper = S.shuyuan.paper;
  if (!paper) return;
  const raw = S.shuyuan.answers[qa] == null ? "" : String(S.shuyuan.answers[qa]);
  const box = document.querySelector(`.ans-preview[data-preview="${CSS.escape(qa)}"]`) as HTMLElement | null;
  if (box) {
    const p = previewAnswerHtml(raw);
    box.hidden = !p.show;
    box.innerHTML = p.html;
    box.classList.toggle("has-error", p.incomplete);
  }
  refreshPaperAnswerDom();
}

function refreshPaperAnswerDom(): void {
  const paper = S.shuyuan.paper;
  if (!paper) return;
  let count = 0;
  for (const q of paper.questions || []) {
    const raw = S.shuyuan.answers[String(q.idx)] == null ? "" : String(S.shuyuan.answers[String(q.idx)]);
    const answered = raw.trim() !== "";
    if (answered) count++;
    const badge = document.getElementById(`qb-${q.idx}`);
    if (badge) badge.textContent = answered ? "已作答" : "";
  }
  const el = document.getElementById("answered-count");
  if (el) el.textContent = String(count);
}

/* ---------------- 路由准备 ---------------- */

async function prepareRouteData(route: Route, prev?: Route): Promise<void> {
  if (route.main === "assignments") {
    await prepareAssignmentRoute(route.id, route.sub);
    return;
  }
  if (route.main === "finals" && route.sub === "wrong") {
    await ensureWrongData(true);
  }
  if (route.main !== "shuyuan") return;
  if (route.sub === "records") {
    if (authOk() && !S.shuyuan.recordsLoaded) await loadRecords();
  } else if (route.sub === "record") {
    if (!route.id) { go("/shuyuan/records", true); return; }
    if (!authOk()) return;
    if (!S.shuyuan.recordView || String(S.shuyuan.recordView.logId || "") !== route.id) await loadRecord(route.id);
  } else if (route.sub === "paper") {
    if (!route.id) { go("/shuyuan/build", true); return; }
    if (!S.shuyuan.paper || String(S.shuyuan.paper.logId) !== route.id) await loadPaper(route.id);
  } else if (route.sub === "editor") {
    if (route.id) {
      if (!S.shuyuan.editor || String(S.shuyuan.editor.id || "") !== route.id) {
        await startEditTemplate(route.id, true);
      }
    } else if (!S.shuyuan.editor || S.shuyuan.editor.id !== null || (S.shuyuan.editor && prev && prev.sub !== "editor")) {
      await startNewTemplatePrepare(false);
    }
  }
}

async function handleHashChange(): Promise<void> {
  const prev = S.route;
  const route = parseRoute();
  S.route = route;
  if (prev.raw !== route.raw) {
    if (prev.main === "shuyuan" && prev.sub === "paper") void flushDraftIfNeeded();
  }
  await prepareRouteData(route, prev);
  render();
}

/* ---------------- 主渲染 ---------------- */

function renderError(err: unknown): string {
  return `<section class="error-state card">
    <div class="error-mark">${icon("alert", 28)}</div>
    <h2>这个页面刚刚走神了</h2>
    <p>${esc(errorText(err))}</p>
    <button type="button" class="btn btn-primary" onclick="location.reload()">${icon("refresh", 17)} 重新加载</button>
  </section>`;
}

function postRender(): void {
  if (pendingFocus) {
    const sel = pendingFocus;
    pendingFocus = null;
    const el = document.querySelector(sel) as HTMLElement | null;
    if (el) {
      el.focus({ preventScroll: true });
      try { el.scrollIntoView({ block: "nearest" }); } catch { /* ignore */ }
    }
  }
  if (S.ui.scrollToReview) {
    S.ui.scrollToReview = false;
    const el = document.getElementById("wrong-review");
    if (el) {
      try { el.scrollIntoView({ block: "nearest" }); } catch { /* ignore */ }
    }
  }
}

function render(preserveScroll = false): void {
  const y = window.scrollY;
  const route = parseRoute();
  S.route = route;
  let content = "";
  try {
    if (route.main === "overview") content = renderOverview();
    else if (route.main === "finals") content = renderFinals(route.sub);
    else if (route.main === "shuyuan") content = renderShuyuan(route.sub, route.id);
    else if (route.main === "assignments") content = renderAssignments(route.sub, route.id);
    else content = renderProfile();
  } catch (e) {
    console.error(e);
    content = renderError(e);
  }
  appEl().innerHTML = `<div class="app-shell">
    ${sidebarHtml(route)}
    <div class="main-wrap">
      ${topbarHtml(route)}
      <main class="view" id="view">${content}</main>
    </div>
  </div>${bottomNavHtml(route)}`;
  if (preserveScroll) window.scrollTo(0, y);
  else window.scrollTo(0, 0);
  postRender();
}

function renderKeep(): void {
  render(true);
}

/* ---------------- 考试日期弹层 ---------------- */

function openExamModal(): void {
  if (!S.study) return;
  const ov = S.study.overview;
  const fields = S.study.bank.subjects.map((sub) => {
    const date = examDateOf(ov, sub, sub.id);
    return `<div class="field">
      <label for="exam-date-${esc(sub.id)}"><i class="subject-dot" style="background:${esc(sub.color || "#2f6fed")}"></i>${esc(sub.name)}</label>
      <input id="exam-date-${esc(sub.id)}" class="input" type="date" data-exam-subject="${esc(sub.id)}" value="${esc(date)}">
    </div>`;
  }).join("");
  const modal = showModal(
    `<form id="exam-form" class="modal-form" novalidate>
      <div class="modal-head">
        <div class="modal-icon">${icon("calendar", 22)}</div>
        <div><h3>调整考试日期</h3><p>倒计时会立即按新日期重新计算；清空日期可恢复题库默认考期。</p></div>
      </div>
      <div class="exam-fields">${fields}</div>
      <div class="form-error" id="exam-form-error" role="alert" hidden></div>
      <div class="modal-actions">
        <button type="button" class="btn btn-ghost" data-modal-close>取消</button>
        <button type="submit" class="btn btn-primary">${icon("save", 16)} 保存考期</button>
      </div>
    </form>`,
    { wide: true }
  );
  const form = modal.wrap.querySelector("#exam-form") as HTMLFormElement | null;
  if (!form) return;
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    if (!S.study) return;
    const dates: Record<string, string> = {};
    const defaults: Record<string, string> = {};
    for (const sub of S.study.bank.subjects) defaults[sub.id] = sub.exam || "";
    form.querySelectorAll<HTMLInputElement>("[data-exam-subject]").forEach((inp) => {
      const id = inp.dataset.examSubject || "";
      if (!id) return;
      // 后端按 exam_dates 映射保存；留空时写回题库默认考期，效果等同恢复默认。
      dates[id] = inp.value || defaults[id] || "";
    });
    const errEl = form.querySelector("#exam-form-error") as HTMLElement | null;
    const btn = form.querySelector('button[type="submit"]') as HTMLButtonElement | null;
    setButtonBusy(btn, true, "保存中…");
    if (errEl) errEl.hidden = true;
    try {
      await studyUpdateSettings({ exam_dates: dates });
      await loadStudy();
      modal.close();
      renderKeep();
      flash("考试日期已更新");
    } catch (e) {
      if (errEl) { errEl.textContent = errorText(e); errEl.hidden = false; }
      setButtonBusy(btn, false);
      flash("保存考期失败：" + errorText(e), "err");
    }
  });
}

/* ---------------- 期末动作 ---------------- */

function resetSubjectScopedUi(): void {
  S.ui.lookupSubject = "";
  S.ui.lookupChapterId = null;
  S.ui.quiz = null;
  S.ui.cardIndex = 0;
  S.ui.cardRevealed = false;
  S.ui.wrongReviewQid = "";
  S.ui.wrongReviewRevealed = false;
  (S.ui as any).wrongReviewItem = null;
}

async function selectSubject(id: string): Promise<void> {
  if (!id) return;
  if (S.ui.subjectId === id) return;
  S.ui.subjectId = id;
  resetSubjectScopedUi();
  if (S.route.main === "finals" && S.route.sub === "wrong") {
    await ensureWrongData(true);
  }
  renderKeep();
}

async function toggleChapter(id: string): Promise<void> {
  const sid = currentSubjectId();
  if (S.ui.lookupSubject !== sid || S.ui.lookupChapterId === null) {
    S.ui.lookupSubject = sid;
    S.ui.lookupChapterId = chaptersOf(S.study!.bank, sid)[0]?.id || "";
  }
  S.ui.lookupChapterId = S.ui.lookupChapterId === id ? "" : id;
  renderKeep();
}

async function togglePoint(pid: string): Promise<void> {
  if (!S.study || !pid) return;
  const state = S.study.state;
  const was = (state.masteredPoints || []).includes(pid);
  try {
    const res = await studyMarkMastered(pid, !was);
    const set = new Set(state.masteredPoints || []);
    if (res.mastered != null ? !!res.mastered : !was) set.add(pid); else set.delete(pid);
    state.masteredPoints = Array.from(set);
    applyStudyResponse(res);
    renderKeep();
  } catch (e) {
    flash("更新掌握状态失败：" + errorText(e), "err");
  }
}

async function toggleFormulaRemembered(fid: string): Promise<void> {
  if (!S.study || !fid) return;
  const was = (S.study.state.rememberedCards || []).includes(fid);
  try {
    const res = await studyCardReview(fid, !was);
    if (res && res.overview) {
      updateStateAfterCard(fid, res, !was);
    } else {
      const set = new Set(S.study.state.rememberedCards || []);
      if (was) set.delete(fid); else set.add(fid);
      S.study.state.rememberedCards = Array.from(set);
      S.study.state.cards[fid] = res?.count ?? (was ? Math.max(0, (Number(S.study.state.cards[fid]) || 1) - 1) : 1);
    }
    applyStudyResponse(res);
    renderKeep();
  } catch (e) {
    flash("更新公式卡状态失败：" + errorText(e), "err");
  }
}

function startQuiz(scope: string, chapterId?: string): void {
  const st = S.study;
  if (!st) return;
  const sid = currentSubjectId();
  const subj = st.bank.subjects.find((s) => s.id === sid);
  const ch = chapterId ? chapterOf(st.bank, chapterId) : null;
  const qs = chapterId ? questionsOf(st.bank, sid, chapterId) : questionsOf(st.bank, sid);
  if (!qs.length) { flash("这里暂时没有可练的题目", "err"); return; }
  S.ui.quiz = {
    mode: "quiz", subjectId: sid,
    label: ch ? `${subj?.name || ""} · ${ch.name}` : `${subj?.name || "当前科目"} · 整科连刷`,
    ids: qs.map((q) => q.id), index: 0, input: "", submitted: false, submitting: false,
    result: null, selfStage: false, correct: 0, wrong: 0, finished: false, phase: "quiz"
  };
  render();
}

function quizCurrent() {
  const quiz = S.ui.quiz;
  if (!quiz) return null;
  return questionById(S.study!.bank, quiz.ids[quiz.index]) || null;
}

function applyAnswerResponse(qid: string, res: AnyObj): void {
  if (!S.study) return;
  applyStudyResponse(res);
  if (res.answered && typeof res.answered === "object") S.study.state.answered[qid] = res.answered;
  if (res.wrong && typeof res.wrong === "object") S.study.state.wrong[qid] = res.wrong;
  if (res.wrongRecord && typeof res.wrongRecord === "object") S.study.state.wrong[qid] = res.wrongRecord;
}

async function quizSubmit(): Promise<void> {
  const quiz = S.ui.quiz;
  const q = quizCurrent();
  if (!quiz || !q || quiz.submitted || quiz.submitting) return;
  const answer = String(quiz.input || "").trim();
  if (!answer) { flash("先写下或选择一个答案", "err"); return; }
  quiz.submitting = true;
  renderKeep();
  try {
    const res = await studyAnswer(q.id, answer);
    applyAnswerResponse(q.id, res);
    quiz.result = res;
    quiz.submitting = false;
    quiz.submitted = true;
    const needSelf = !!(res.needsSelf || res.needs_self || res.needsSelfReview || res.recorded === false) && res.correct == null;
    if (needSelf) {
      quiz.selfStage = true;
      renderKeep();
      return;
    }
    quiz.selfStage = false;
    if (res.correct === true) quiz.correct++;
    else if (res.correct === false) quiz.wrong++;
    renderKeep();
  } catch (e) {
    quiz.submitting = false;
    flash("提交失败：" + errorText(e), "err");
    renderKeep();
  }
}

async function quizSelf(ok: boolean): Promise<void> {
  const quiz = S.ui.quiz;
  const q = quizCurrent();
  if (!quiz || !q || quiz.submitting || !quiz.selfStage) return;
  quiz.submitting = true;
  renderKeep();
  try {
    const res = await studyAnswer(q.id, quiz.input, ok);
    applyAnswerResponse(q.id, res);
    quiz.result = res;
    quiz.submitting = false;
    quiz.submitted = true;
    quiz.selfStage = false;
    if (res.correct === true) quiz.correct++;
    else if (res.correct === false) quiz.wrong++;
    else if (ok) quiz.correct++; else quiz.wrong++;
    renderKeep();
  } catch (e) {
    quiz.submitting = false;
    flash("记录自评失败：" + errorText(e), "err");
    renderKeep();
  }
}

function quizNext(): void {
  const quiz = S.ui.quiz;
  if (!quiz) return;
  if (quiz.index + 1 >= quiz.ids.length) {
    quiz.finished = true;
    quiz.phase = "summary";
  } else {
    quiz.index++;
    quiz.input = "";
    quiz.submitted = false;
    quiz.submitting = false;
    quiz.result = null;
    quiz.selfStage = false;
  }
  render();
}

async function quizExit(): Promise<void> {
  const quiz = S.ui.quiz;
  if (!quiz) return;
  const touched = quiz.index > 0 || quiz.submitted || quiz.correct > 0 || quiz.wrong > 0;
  if (touched) {
    const ok = await confirmDialog({
      title: "退出本轮刷题？",
      message: "已经提交的题目会保留在正确率和错题本里；当前还没提交的这道题不会保存。",
      confirmText: "退出本轮", cancelText: "继续练"
    });
    if (!ok) return;
  }
  S.ui.quiz = null;
  renderKeep();
}

function quizRestart(): void {
  const quiz = S.ui.quiz;
  if (!quiz) return;
  quiz.index = 0; quiz.input = ""; quiz.submitted = false; quiz.submitting = false;
  quiz.result = null; quiz.selfStage = false; quiz.correct = 0; quiz.wrong = 0;
  quiz.finished = false; quiz.phase = "quiz";
  render();
}

/* ---------------- 错题本动作 ---------------- */

function openWrongReview(qid: string): void {
  const item = S.ui.wrongData.items.find((x) => String(x.questionId || x.qid || x.question?.id) === qid);
  if (!item) { flash("找不到这道错题，刷新后再试", "err"); return; }
  S.ui.wrongReviewQid = qid;
  S.ui.wrongReviewRevealed = false;
  (S.ui as any).wrongReviewItem = item;
  S.ui.scrollToReview = true;
  renderKeep();
}

function closeWrongReview(): void {
  S.ui.wrongReviewQid = "";
  S.ui.wrongReviewRevealed = false;
  (S.ui as any).wrongReviewItem = null;
  renderKeep();
}

async function gradeWrongReview(ok: boolean): Promise<void> {
  const qid = S.ui.wrongReviewQid;
  if (!qid || actionLock) return;
  actionLock = true;
  try {
    const res = await studyReviewWrong(qid, ok);
    applyAnswerResponse(qid, res);
    const graduated = !!res.graduated;
    flash(ok ? (graduated ? "连对 3 次，这道错题已毕业" : "答对了，连对次数 +1") : "已记为还不会，下次继续练");
    S.ui.wrongReviewQid = "";
    S.ui.wrongReviewRevealed = false;
    (S.ui as any).wrongReviewItem = null;
    await ensureWrongData(true);
    renderKeep();
  } catch (e) {
    flash("记录重练结果失败：" + errorText(e), "err");
  } finally {
    actionLock = false;
  }
}

async function toggleWrongMastered(qid: string, current: boolean): Promise<void> {
  if (!qid) return;
  try {
    const res = await studyMarkWrongMastered(qid, !current);
    if (S.study && res.wrong) S.study.state.wrong[qid] = res.wrong;
    else if (S.study && res.wrongRecord) S.study.state.wrong[qid] = res.wrongRecord;
    else if (S.study && S.study.state.wrong[qid]) S.study.state.wrong[qid].mastered = !current;
    applyStudyResponse(res);
    if (S.ui.wrongReviewQid === qid) closeWrongReview();
    await ensureWrongData(true);
    flash(!current ? "已标记为掌握" : "已取消掌握");
    renderKeep();
  } catch (e) {
    flash("更新错题状态失败：" + errorText(e), "err");
  }
}

async function changeWrongScope(scope: string, includeMastered?: boolean): Promise<void> {
  const nextScope = scope === "all" ? "all" : "subject";
  const nextInclude = includeMastered == null ? S.ui.wrongIncludeMastered : includeMastered;
  if (S.ui.wrongScope === nextScope && S.ui.wrongIncludeMastered === nextInclude) return;
  S.ui.wrongScope = nextScope;
  S.ui.wrongIncludeMastered = nextInclude;
  S.ui.wrongReviewQid = "";
  S.ui.wrongReviewRevealed = false;
  (S.ui as any).wrongReviewItem = null;
  await ensureWrongData(true);
  renderKeep();
}

/* ---------------- 速记卡动作 ---------------- */

function flipCard(): void {
  S.ui.cardRevealed = !S.ui.cardRevealed;
  renderKeep();
}

function cardStep(delta: number): void {
  const deck = deckCards();
  if (!deck.length) return;
  const idx = ((S.ui.cardIndex % deck.length) + deck.length) % deck.length;
  S.ui.cardIndex = (idx + delta + deck.length) % deck.length;
  S.ui.cardRevealed = false;
  renderKeep();
}

function changeCardFilter(value: string): void {
  S.ui.cardFilter = value === "unseen" ? "unseen" : "all";
  S.ui.cardIndex = 0;
  S.ui.cardRevealed = false;
  renderKeep();
}

async function gradeCard(remembered: boolean): Promise<void> {
  if (!S.study) return;
  const deckBefore = deckCards();
  const card = deckBefore[((S.ui.cardIndex % deckBefore.length) + deckBefore.length) % deckBefore.length];
  if (!card) return;
  const idxBefore = S.ui.cardIndex;
  try {
    const res = await studyCardReview(card.id, remembered);
    updateStateAfterCard(card.id, res, remembered);
    flash(remembered ? "记住了，翻到下一张" : "没关系，多翻几次就记住了");
    S.ui.cardRevealed = false;
    const deckAfter = deckCards();
    if (deckAfter.length) {
      const pos = deckAfter.findIndex((c) => c.id === card.id);
      if (S.ui.cardFilter === "unseen" && remembered && pos < 0) {
        S.ui.cardIndex = Math.min(idxBefore, deckAfter.length - 1);
      } else {
        S.ui.cardIndex = (Math.min(idxBefore, deckAfter.length - 1) + 1) % deckAfter.length;
      }
    } else {
      S.ui.cardIndex = 0;
    }
    renderKeep();
  } catch (e) {
    flash("保存速记卡状态失败：" + errorText(e), "err");
  }
}

/* ---------------- 数苑动作 ---------------- */

async function refreshShuyuan(): Promise<void> {
  await loadShuyuan(true);
  await loadPapers();
  renderKeep();
  if (!S.shuyuan.error) flash("数苑状态已刷新");
}

async function startDemo(): Promise<void> {
  if (quickBusy) return;
  quickBusy = true;
  try {
    await shuyuanSetDemo(true);
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    S.shuyuan.records = [];
    S.shuyuan.recordView = null;
    S.shuyuan.recordsError = "";
    flash("已开启离线演示");
    go("/shuyuan/build");
  } catch (e) {
    flash("开启离线演示失败：" + errorText(e), "err");
  } finally {
    quickBusy = false;
  }
}

async function toggleDemo(enabled: boolean): Promise<void> {
  if (quickBusy) return;
  quickBusy = true;
  try {
    await shuyuanSetDemo(enabled);
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    S.shuyuan.records = [];
    S.shuyuan.recordView = null;
    S.shuyuan.recordsError = "";
    flash(enabled ? "已开启离线演示" : "已关闭离线演示");
    renderKeep();
  } catch (e) {
    const cb = document.getElementById("demo-check") as HTMLInputElement | null;
    if (cb) cb.checked = !enabled;
    flash("切换离线演示失败：" + errorText(e), "err");
  } finally {
    quickBusy = false;
  }
}

function setFormError(id: string, message: string): void {
  const el = document.getElementById(id);
  if (!el) return;
  el.textContent = message;
  el.hidden = !message;
}

async function submitLogin(prefix: "login" | "set"): Promise<void> {
  const form = document.getElementById(prefix === "login" ? "login-form" : "set-login-form") as HTMLFormElement | null;
  if (!form) return;
  const uid = prefix === "login" ? "login-user" : "set-login-user";
  const pid = prefix === "login" ? "login-password" : "set-login-password";
  const rid = prefix === "login" ? "login-remember" : "set-login-remember";
  const eid = prefix === "login" ? "login-error" : "set-login-error";
  const u = ((document.getElementById(uid) as HTMLInputElement | null)?.value || "").trim();
  const p = (document.getElementById(pid) as HTMLInputElement | null)?.value || "";
  const rem = (document.getElementById(rid) as HTMLInputElement | null)?.checked ?? true;
  if (!u || !p) {
    setFormError(eid, !u ? "请输入学号" : "请输入密码");
    if (!u) (document.getElementById(uid) as HTMLElement | null)?.focus();
    else (document.getElementById(pid) as HTMLElement | null)?.focus();
    return;
  }
  setFormError(eid, "");
  const btn = form.querySelector('button[type="submit"]') as HTMLButtonElement | null;
  setButtonBusy(btn, true, "登录中…");
  try {
    const r = await shuyuanLogin(u, p, rem);
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    flash(r.credentialSaved ? "登录成功，账号密码已加密保存在本机" : "登录成功（本次未保存密码）");
    if (prefix === "login") {
      go("/shuyuan/build");
    } else {
      renderKeep();
    }
  } catch (e) {
    setButtonBusy(btn, false);
    setFormError(eid, errorText(e));
    flash("登录失败：" + errorText(e), "err");
  }
}

async function saveTokenAction(): Promise<void> {
  const input = document.getElementById("token-input") as HTMLTextAreaElement | null;
  const v = (input?.value || "").trim();
  if (!v) { setFormError("advanced-error", "先把 token 粘到输入框里"); input?.focus(); return; }
  setFormError("advanced-error", "");
  try {
    const r = await shuyuanSetToken(v);
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    flash(r.message || "Token 验证成功，已保存");
    renderKeep();
  } catch (e) {
    setFormError("advanced-error", errorText(e));
    flash("保存 Token 失败：" + errorText(e), "err");
  }
}

async function handleHarFile(inp: HTMLInputElement): Promise<void> {
  const f = inp.files && inp.files[0];
  if (!f) return;
  setFormError("advanced-error", "");
  try {
    const text = await f.text();
    const r = await shuyuanImportHarText(text);
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    flash(r.message || "已从 HAR 读取并保存登录态");
    renderKeep();
  } catch (e) {
    inp.value = "";
    setFormError("advanced-error", errorText(e));
    flash("导入 HAR 失败：" + errorText(e), "err");
  }
}

async function saveHarPathAction(): Promise<void> {
  const input = document.getElementById("har-path-input") as HTMLInputElement | null;
  const path = (input?.value || "").trim();
  if (!path) { setFormError("advanced-error", "请输入 HAR 文件完整路径"); input?.focus(); return; }
  setFormError("advanced-error", "");
  try {
    const r = await shuyuanImportHarPath(path);
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    flash(r.message || "已从 HAR 文件导入登录态");
    renderKeep();
  } catch (e) {
    setFormError("advanced-error", errorText(e));
    flash("导入 HAR 失败：" + errorText(e), "err");
  }
}

async function logoutAction(clearSaved: boolean): Promise<void> {
  const ok = await confirmDialog({
    title: clearSaved ? "退出并清除本机凭证？" : "退出数苑登录？",
    message: clearSaved ? "会退出当前数苑账号，并删除本机加密保存的学号密码和登录凭证；本机模板与答卷不受影响。" : "只退出当前登录，不清除本机记住的账号密码。",
    confirmText: clearSaved ? "退出并清除" : "退出登录",
    danger: clearSaved
  });
  if (!ok) return;
  try {
    await shuyuanLogout(clearSaved);
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    S.shuyuan.records = [];
    flash(clearSaved ? "已退出并清除本机凭证" : "已退出登录");
    renderKeep();
  } catch (e) {
    flash("退出登录失败：" + errorText(e), "err");
  }
}

async function buildFromTemplate(id: string): Promise<void> {
  const t = (S.shuyuan.boot?.templates || []).find((x) => String(x.id) === String(id));
  if (!t) { flash("找不到这个模板，请刷新后重试", "err"); return; }
  if (S.shuyuan.busy) return;
  S.shuyuan.busy = "build:" + id;
  renderKeep();
  try {
    const cid = t.courseId ?? S.shuyuan.courseId ?? courses()[0]?.courseId ?? "";
    const paper = await shuyuanBuildPaper(cid, String(t.id));
    await prefetchImages(String(paper.logId), paper);
    S.shuyuan.paper = paper;
    S.shuyuan.answers = { ...(paper.answers || {}) };
    S.shuyuan.draftDirty = false;
    S.shuyuan.draftStatus = "";
    S.shuyuan.busy = "";
    flash("新答卷已生成，开始作答吧");
    const path = `/shuyuan/paper/${encodeURIComponent(String(paper.logId))}`;
    if (S.route.raw === `shuyuan/paper/${paper.logId}`) render(); else go(path);
  } catch (e) {
    S.shuyuan.busy = "";
    flash("组卷失败：" + errorText(e), "err");
    renderKeep();
  }
}

/* ---- 模板编辑器 ---- */

async function loadPoints(courseId: string | number): Promise<void> {
  if (S.shuyuan.pointsFor === String(courseId) && S.shuyuan.points.length) return;
  S.shuyuan.points = await shuyuanPoints(courseId);
  S.shuyuan.pointsFor = String(courseId);
}

async function ensureTypes(knowledgeId: string | number): Promise<void> {
  const e = S.shuyuan.editor;
  if (!e || !knowledgeId) return;
  const key = `${e.courseId}:${knowledgeId}`;
  if (S.shuyuan.types[key]) return;
  const arr = await shuyuanTypes(e.courseId, knowledgeId);
  S.shuyuan.types[key] = Array.isArray(arr) ? arr : [];
}

async function startNewTemplatePrepare(showBusyToast = true): Promise<boolean> {
  const cs = courses();
  if (!cs.length) {
    if (showBusyToast) flash("还没有课程信息，请先登录或开启离线演示", "err");
    return false;
  }
  const cid = S.shuyuan.courseId && cs.some((c) => String(courseIdOf(c)) === String(S.shuyuan.courseId))
    ? S.shuyuan.courseId : courseIdOf(cs[0]);
  const c = cs.find((x) => String(courseIdOf(x)) === String(cid)) || cs[0];
  S.shuyuan.courseId = cid;
  S.shuyuan.editor = {
    id: null, name: "", note: "", courseId: cid, courseName: courseLabel(c), items: [blankRule()]
  };
  S.shuyuan.editorLoading = true;
  S.shuyuan.editorDirty = false;
  S.shuyuan.points = [];
  S.shuyuan.pointsFor = "";
  S.shuyuan.types = {};
  try {
    await loadPoints(cid);
  } catch (e) {
    S.shuyuan.editorLoading = false;
    flash("读取知识点失败：" + errorText(e), "err");
    return false;
  }
  S.shuyuan.editorLoading = false;
  return true;
}

async function startEditTemplate(id: string, fromRoute = false): Promise<boolean> {
  const t = (S.shuyuan.boot?.templates || []).find((x) => String(x.id) === String(id));
  if (!t) {
    if (fromRoute) { S.shuyuan.editor = null; S.shuyuan.editorLoading = false; }
    flash("找不到这个模板", "err");
    return false;
  }
  S.shuyuan.editorLoading = true;
  S.shuyuan.editorDirty = false;
  S.shuyuan.types = {};
  S.shuyuan.pointsFor = "";
  const editor: EditorState = JSON.parse(JSON.stringify({
    id: t.id, name: t.name || "", note: t.note || "", courseId: t.courseId, courseName: t.courseName || "",
    items: Array.isArray(t.items) && t.items.length ? t.items : [blankRule()],
    createdAt: t.createdAt, updatedAt: t.updatedAt, lastUsedAt: t.lastUsedAt
  }));
  S.shuyuan.editor = editor;
  try {
    await loadPoints(editor.courseId);
    const kids = Array.from(new Set(editor.items.map((it) => it.knowledgeId).filter(Boolean)));
    for (const kid of kids) {
      try { await ensureTypes(kid); } catch { /* 单个知识点题型缺失不挡住编辑 */ }
    }
  } catch (e) {
    flash("读取知识点失败：" + errorText(e), "err");
  }
  S.shuyuan.editorLoading = false;
  return true;
}

async function newTemplateAction(): Promise<void> {
  if (!authOk()) { flash("请先登录数苑或开启离线演示", "err"); go("/shuyuan/login"); return; }
  if (!courses().length) { flash("还没有课程信息，请先重新登录或刷新", "err"); return; }
  const ok = await startNewTemplatePrepare(true);
  if (!ok) return;
  if (S.route.raw === "shuyuan/editor") { pendingFocus = "#tpl-name"; render(); }
  else go("/shuyuan/editor");
}

async function editTemplateAction(id: string): Promise<void> {
  const ok = await startEditTemplate(id, false);
  if (!ok) return;
  go("/shuyuan/editor/" + encodeURIComponent(id));
}

function updateEditorSummaryDom(): void {
  const e = S.shuyuan.editor;
  const el = document.getElementById("rule-summary");
  if (!e || !el) return;
  const sum = sumRules(e.items as any);
  el.textContent = `共 ${e.items.length} 条 · ${sum.q} 题 · 满分 ${sum.s}`;
}

function addRule(): void {
  const e = S.shuyuan.editor;
  if (!e) return;
  if (e.items.length >= 120) { flash("一张模板最多 120 条规则", "err"); return; }
  e.items.push(blankRule());
  S.shuyuan.editorDirty = true;
  pendingFocus = `.rule-row[data-i="${e.items.length - 1}"] [data-ef="k"]`;
  renderKeep();
}

function removeRule(i: number): void {
  const e = S.shuyuan.editor;
  if (!e || i < 0 || i >= e.items.length) return;
  e.items.splice(i, 1);
  S.shuyuan.editorDirty = true;
  renderKeep();
}

async function saveTemplateAction(thenBuild: boolean): Promise<void> {
  const e = S.shuyuan.editor;
  if (!e || saveTemplateBusy) return;
  if (!e.name || !String(e.name).trim()) { flash("先给模板起个名字", "err"); pendingFocus = "#tpl-name"; renderKeep(); return; }
  if (!e.items.length) { flash("至少添加一条考点规则", "err"); return; }
  for (let i = 0; i < e.items.length; i++) {
    const it = e.items[i];
    if (!it.knowledgeId) { flash(`第 ${i + 1} 条规则还没选知识点`, "err"); return; }
    if (!it.titleTypeId || !it.levelId) { flash(`第 ${i + 1} 条规则还没选题型与难度`, "err"); return; }
  }
  const payload = {
    name: String(e.name).trim(), note: String(e.note || "").trim(), courseId: e.courseId, courseName: e.courseName || "",
    items: e.items.map((it) => ({
      knowledgeId: it.knowledgeId, knowledgeName: it.knowledgeName || "",
      titleTypeId: it.titleTypeId, titleTypeName: it.titleTypeName || "",
      levelId: it.levelId, levelName: it.levelName || "",
      questionNum: Math.max(1, Math.min(200, parseInt(String(it.questionNum), 10) || 1)),
      score: Math.max(1, Math.min(100, parseInt(String(it.score), 10) || 1))
    }))
  };
  saveTemplateBusy = true;
  document.querySelectorAll<HTMLButtonElement>('[data-act="save-template"],[data-act="save-template-build"]').forEach((b) => { b.disabled = true; });
  try {
    const saved = e.id
      ? await shuyuanUpdateTemplate(String(e.id), payload)
      : await shuyuanCreateTemplate(payload);
    const savedId = String(saved.id || e.id || "");
    e.id = savedId || e.id;
    S.shuyuan.editorDirty = false;
    await loadShuyuan();
    await loadPapers();
    flash("模板已保存");
    if (thenBuild && savedId) {
      saveTemplateBusy = false;
      await buildFromTemplate(savedId);
      return;
    }
    go("/shuyuan/templates");
  } catch (err) {
    flash("保存模板失败：" + errorText(err), "err");
  } finally {
    saveTemplateBusy = false;
    document.querySelectorAll<HTMLButtonElement>('[data-act="save-template"],[data-act="save-template-build"]').forEach((b) => { b.disabled = false; });
  }
}

async function duplicateTemplateAction(id: string): Promise<void> {
  try {
    await shuyuanDuplicateTemplate(id);
    await loadShuyuan();
    flash("已复制一份模板");
    renderKeep();
  } catch (e) {
    flash("复制模板失败：" + errorText(e), "err");
  }
}

async function deleteTemplateAction(id: string): Promise<void> {
  const t = (S.shuyuan.boot?.templates || []).find((x) => String(x.id) === String(id));
  const ok = await confirmDialog({
    title: "删除这个考点模板？",
    message: `模板「${t?.name || id}」会从本机删除，不会改动数苑上的训练记录。删除后无法恢复。`,
    confirmText: "删除模板", danger: true
  });
  if (!ok) return;
  try {
    await shuyuanDeleteTemplate(id);
    await loadShuyuan();
    flash("模板已删除");
    renderKeep();
  } catch (e) {
    flash("删除模板失败：" + errorText(e), "err");
  }
}

/* ---- 图片上传 ---- */

function readFileAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const rd = new FileReader();
    rd.onload = () => resolve(String(rd.result || ""));
    rd.onerror = () => reject(new Error("读取图片失败"));
    rd.readAsDataURL(file);
  });
}

function loadImageEl(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("无法解码这张图片，请换成 JPG / PNG / WebP / GIF"));
    img.src = src;
  });
}

async function compressImageFile(file: File, originalUrl: string): Promise<{ dataUrl: string; b64: string; mime: string; name: string }> {
  const img = await loadImageEl(originalUrl);
  const w0 = img.naturalWidth || img.width;
  const h0 = img.naturalHeight || img.height;
  if (!w0 || !h0) throw new Error("图片尺寸无效");
  const baseName = String(file.name || "answer-image").replace(/\.[^.]+$/, "") || "answer-image";
  let lastUrl = "";
  for (const maxDim of [2048, 1600, 1280, 1024]) {
    const scale = Math.min(1, maxDim / Math.max(w0, h0));
    const w = Math.max(1, Math.round(w0 * scale));
    const h = Math.max(1, Math.round(h0 * scale));
    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d");
    if (!ctx) break;
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, w, h);
    ctx.drawImage(img, 0, 0, w, h);
    for (const q of [0.86, 0.72, 0.58, 0.45]) {
      const url = canvas.toDataURL("image/jpeg", q);
      lastUrl = url;
      const b64 = url.split(",")[1] || "";
      if (b64.length * 3 / 4 <= 8 * 1024 * 1024) {
        return { dataUrl: url, b64, mime: "image/jpeg", name: baseName + ".jpg" };
      }
    }
  }
  void lastUrl;
  throw new Error("图片压缩后仍超过 8 MB，请换一张小一点的图片");
}

async function fileToUpload(file: File): Promise<{ dataUrl: string; b64: string; mime: string; name: string }> {
  const rawType = String(file.type || "").toLowerCase();
  const allowed = ["image/png", "image/jpeg", "image/jpg", "image/webp", "image/gif"];
  const looksImage = rawType.startsWith("image/") || /\.(png|jpe?g|webp|gif|heic|heif|bmp)$/i.test(file.name || "");
  if (!looksImage) throw new Error("只支持 PNG、JPG、WebP、GIF 图片");
  const dataUrl = await readFileAsDataUrl(file);
  const rawB64 = dataUrl.split(",")[1] || "";
  const bytes = Math.floor(rawB64.length * 3 / 4);
  if (allowed.includes(rawType) && bytes <= 8 * 1024 * 1024) {
    const mime = rawType === "image/jpg" ? "image/jpeg" : rawType;
    return { dataUrl, b64: rawB64, mime, name: file.name || "answer-image" };
  }
  return compressImageFile(file, dataUrl);
}

async function uploadAnswerImages(input: HTMLInputElement): Promise<void> {
  const paper = S.shuyuan.paper;
  if (!paper || paper.status === "submitted") { input.value = ""; return; }
  const qa = String(input.dataset.qa ?? "");
  const files = Array.from(input.files || []);
  input.value = "";
  if (!files.length) return;
  const logId = String(paper.logId);
  let count = Array.isArray(paper.images?.[qa]) ? paper.images![qa].length : 0;
  let added = 0;
  for (const f of files) {
    if (count >= 6) { flash("每题最多 6 张图片", "err"); break; }
    try {
      const up = await fileToUpload(f);
      const image = await shuyuanAddImage(logId, Number(qa), up.name, up.mime, up.b64);
      if (!image || image.id == null) throw new Error("后端没有返回图片记录");
      paper.images = paper.images || {};
      paper.images[qa] = (paper.images[qa] || []).concat([image]);
      if (image.id != null) S.shuyuan.imageCache[cacheKey(logId, String(image.id))] = up.dataUrl;
      count++;
      added++;
    } catch (e) {
      flash(`「${f.name || "图片"}」上传失败：${errorText(e)}`, "err");
    }
  }
  if (added) {
    flash(`已添加 ${added} 张作答图片`);
    S.shuyuan.draftDirty = false;
    if (S.route.raw.startsWith("shuyuan/paper") && S.shuyuan.paper && String(S.shuyuan.paper.logId) === logId) renderKeep();
  }
}

async function deleteAnswerImage(qa: string, imageId: string): Promise<void> {
  const paper = S.shuyuan.paper;
  if (!paper || !imageId) return;
  const ok = await confirmDialog({
    title: "移除这张作答图片？",
    message: "图片会从这道题的作答记录中删除，其他作答内容不受影响。",
    confirmText: "移除图片", danger: true
  });
  if (!ok) return;
  try {
    const logId = String(paper.logId);
    await shuyuanRemoveImage(logId, imageId);
    if (paper.images && Array.isArray(paper.images[qa])) {
      paper.images[qa] = paper.images[qa].filter((x) => String(x.id) !== String(imageId));
      if (!paper.images[qa].length) delete paper.images[qa];
    }
    delete S.shuyuan.imageCache[cacheKey(logId, imageId)];
    flash("已移除图片");
    renderKeep();
  } catch (e) {
    flash("移除图片失败：" + errorText(e), "err");
  }
}

async function viewImageAction(logId: string, imageId: string, name: string): Promise<void> {
  const key = cacheKey(logId, imageId);
  let src = S.shuyuan.imageCache[key];
  if (!src) {
    try {
      src = await shuyuanImageData(logId, imageId);
      if (src) S.shuyuan.imageCache[key] = src;
    } catch (e) {
      flash("读取作答图片失败：" + errorText(e), "err");
      return;
    }
  }
  openImageModal(src, name || "作答图片");
}

async function submitPaperAction(): Promise<void> {
  const paper = S.shuyuan.paper;
  if (!paper || S.shuyuan.paperBusy) return;
  const qs = paper.questions || [];
  const left = qs.filter((q) => {
    const raw = S.shuyuan.answers[String(q.idx)] == null ? "" : String(S.shuyuan.answers[String(q.idx)]);
    return raw.trim() === "";
  }).length;
  const ok = await confirmDialog({
    title: "提交这份答卷？",
    message: left > 0 ? `还有 ${left} 题没答，确定要交卷吗？\n交卷后会显示参考答案与解析。` : "确定提交这份答卷吗？交卷后会显示参考答案与解析。",
    confirmText: "提交答卷", cancelText: "再检查一下"
  });
  if (!ok) return;
  const logId = String(paper.logId);
  if (S.shuyuan.draftTimer != null) { clearTimeout(S.shuyuan.draftTimer); S.shuyuan.draftTimer = null; }
  S.shuyuan.paperBusy = true;
  renderKeep();
  try {
    const r = await shuyuanSubmitPaper(logId, { ...S.shuyuan.answers });
    const np = r.paper || {};
    await prefetchImages(String(np.logId || logId), np);
    S.shuyuan.paper = np;
    S.shuyuan.answers = { ...(np.answers || S.shuyuan.answers) };
    S.shuyuan.draftDirty = false;
    S.shuyuan.draftSaving = false;
    S.shuyuan.draftStatus = "";
    S.shuyuan.paperBusy = false;
    await loadPapers();
    const demo = !!(r.demo || paper.demo || S.shuyuan.boot?.demo);
    flash(demo ? "离线演示：模拟提交成功" : "已提交，看解析吧");
    render();
  } catch (e) {
    S.shuyuan.paperBusy = false;
    flash("提交答卷失败：" + errorText(e), "err");
    renderKeep();
  }
}

/* ---- 训练记录 ---- */

async function loadRecords(courseId?: string | number): Promise<void> {
  if (!authOk()) {
    S.shuyuan.records = [];
    S.shuyuan.recordsError = "";
    S.shuyuan.recordsLoaded = true;
    S.shuyuan.recordsLoading = false;
    return;
  }
  const cid = courseId ?? currentRecordsCourse();
  S.shuyuan.recordsCourseId = cid;
  S.shuyuan.recordsLoading = true;
  S.shuyuan.recordsError = "";
  try {
    if (!cid) { S.shuyuan.records = []; S.shuyuan.recordsLoaded = true; return; }
    S.shuyuan.records = await shuyuanRecords(cid);
    S.shuyuan.recordsLoaded = true;
  } catch (e) {
    S.shuyuan.recordsError = errorText(e);
    S.shuyuan.recordsLoaded = true;
  } finally {
    S.shuyuan.recordsLoading = false;
  }
}

async function refreshRecordsAction(): Promise<void> {
  await loadRecords(currentRecordsCourse());
  renderKeep();
  if (!S.shuyuan.recordsError) flash("训练记录已刷新");
  else flash("读取训练记录失败：" + S.shuyuan.recordsError, "err");
}

async function retryPaperAction(id?: string): Promise<void> {
  const logId = id || S.route.id;
  if (!logId) { go("/shuyuan/build"); return; }
  await loadPaper(logId);
  render();
  if (S.shuyuan.paperError) flash("打开试卷失败：" + S.shuyuan.paperError, "err");
}

async function retryRecordAction(id?: string): Promise<void> {
  const logId = id || S.route.id;
  if (!logId) { go("/shuyuan/records"); return; }
  await loadRecord(logId, S.shuyuan.recordsCourseId);
  render();
  if (S.shuyuan.recordError) flash("打开记录失败：" + S.shuyuan.recordError, "err");
}

/* ---- 个人中心动作 ---- */

async function syncFormSubmit(form: HTMLFormElement): Promise<void> {
  const get = (id: string) => (document.getElementById(id) as HTMLInputElement | null);
  const url = (get("sync-url")?.value || "").trim().replace(/\/+$/, "");
  const username = (get("sync-username")?.value || "").trim();
  const password = get("sync-password")?.value || "";
  const remote_path = (get("sync-remote")?.value || "").trim() || "/FinalReview/";
  const auto_sync = get("sync-auto")?.checked ?? true;
  if (url && !/^https?:\/\//i.test(url)) {
    setFormError("sync-form-error", "WebDAV 地址必须以 http:// 或 https:// 开头");
    return;
  }
  setFormError("sync-form-error", "");
  const btn = form.querySelector('button[type="submit"]') as HTMLButtonElement | null;
  setButtonBusy(btn, true, "保存中…");
  try {
    await syncSaveConfig({ url, username, password, remote_path, auto_sync });
    await loadSync();
    flash("同步配置已保存");
    renderKeep();
  } catch (e) {
    setButtonBusy(btn, false);
    setFormError("sync-form-error", errorText(e));
    flash("保存同步配置失败：" + errorText(e), "err");
  }
}

async function syncNowAction(): Promise<void> {
  if (S.app.syncBusy) return;
  if (!S.app.sync?.config?.url) { flash("先填写并保存 WebDAV 配置", "err"); return; }
  S.app.syncBusy = true;
  S.app.syncError = "";
  renderKeep();
  try {
    const r = await syncNow();
    await loadSync();
    const failed = S.app.sync?.status?.last_error;
    flash(failed ? "同步失败：" + String(failed) : (r.summary || r.message || "同步完成"));
  } catch (e) {
    await loadSync();
    S.app.syncError = errorText(e);
    flash("同步失败：" + errorText(e), "err");
  } finally {
    S.app.syncBusy = false;
    renderKeep();
  }
}

async function migrationFormSubmit(path: string): Promise<void> {
  const p = String(path || "").trim();
  if (!p) { flash("请填写旧数苑数据目录或上级目录路径", "err"); return; }
  S.app.migrationBusy = true;
  S.app.migrationError = "";
  S.app.migrationLast = null;
  try {
    const res = await appImportLegacyShuyuan(p);
    S.app.migrationLast = res;
    await loadMigration();
    await loadShuyuan();
    await loadPapers();
    S.shuyuan.recordsLoaded = false;
    flash(`旧数苑数据已导入（${res.files ?? res.importedFiles ?? "完成"} 个文件）`);
    renderKeep();
  } catch (e) {
    S.app.migrationError = errorText(e);
    flash("导入旧数苑数据失败：" + errorText(e), "err");
    renderKeep();
  } finally {
    S.app.migrationBusy = false;
  }
}

async function updateCheckAction(): Promise<void> {
  if (S.app.updateBusy) return;
  S.app.updateBusy = true;
  S.app.updateError = "";
  renderKeep();
  try {
    const res = await updateCheck();
    S.app.update = res;
    S.app.updateDownload = null;
    flash(res.hasUpdate ? `发现新版本 v${String(res.latest || "").replace(/^v/i, "")}` : "已经是最新版本");
  } catch (e) {
    S.app.updateError = errorText(e);
    flash("检查更新失败：" + errorText(e), "err");
  } finally {
    S.app.updateBusy = false;
    renderKeep();
  }
}

async function updateDownloadAction(): Promise<void> {
  if (S.app.updateDownloading || !S.app.update) return;
  const pkg = pickUpdatePackage(S.app.update, S.app.info?.platform || "");
  if (!pkg.url) { flash("发布清单里没有当前平台的下载地址", "err"); return; }
  S.app.updateDownloading = true;
  S.app.updateError = "";
  renderKeep();
  try {
    const res = await updateDownload(pkg.url, pkg.fileName, pkg.sha256 || undefined);
    S.app.updateDownload = res;
    flash("更新安装包已下载并校验完成");
  } catch (e) {
    S.app.updateError = "下载更新失败：" + errorText(e);
    flash(S.app.updateError, "err");
  } finally {
    S.app.updateDownloading = false;
    renderKeep();
  }
}

async function backupExportAction(): Promise<void> {
  if (S.app.backupBusy) return;
  S.app.backupBusy = true;
  S.app.backupError = "";
  renderKeep();
  try {
    const res = await dataExportBackup();
    S.app.backupResult = res;
    flash("备份已导出");
  } catch (e) {
    S.app.backupError = "导出备份失败：" + errorText(e);
    flash(S.app.backupError, "err");
  } finally {
    S.app.backupBusy = false;
    renderKeep();
  }
}

async function backupFormSubmit(path: string): Promise<void> {
  const p = String(path || "").trim();
  if (!p) { flash("请输入备份文件完整路径", "err"); return; }
  const ok = await confirmDialog({
    title: "从备份恢复数据？",
    message: `导入备份会覆盖当前学习进度和数苑本地数据，建议先导出当前备份。\n备份文件：${p}`,
    confirmText: "确认恢复", danger: true
  });
  if (!ok) return;
  S.app.restoreBusy = true;
  S.app.backupError = "";
  try {
    await dataImportBackup(p);
    flash("备份已恢复，正在重新读取数据");
    await Promise.all([loadStudy(), loadShuyuan(), loadSync(), loadMigration(), loadPapers()]);
    S.shuyuan.recordsLoaded = false;
    S.ui.wrongData.key = "";
    S.app.backupResult = null;
    S.app.restoreBusy = false;
    render();
  } catch (e) {
    S.app.restoreBusy = false;
    S.app.backupError = "恢复备份失败：" + errorText(e);
    flash(S.app.backupError, "err");
    renderKeep();
  }
}

async function openUrlAction(url: string): Promise<void> {
  if (!/^https?:\/\//i.test(url || "")) { flash("链接格式不正确", "err"); return; }
  try {
    await openExternal(url);
  } catch (e) {
    flash("打开链接失败：" + errorText(e), "err");
  }
}

/* ---- 数苑解析 → 期末错题本快照 ---- */

function mapCourseToSubject(name: string): string {
  const s = String(name || "").toLowerCase();
  if (/高等数学|高数|数学/.test(s)) return "m";
  if (/数字电路|数电/.test(s)) return "d";
  if (/程序设计|c语言|c\s*语言/.test(s)) return "p";
  if (/大学英语|英语|english/.test(s)) return "e";
  if (/软件工程|专业导读/.test(s)) return "s";
  return "";
}

function findReviewSource(logId: string, idx: number): { q: AnyObj; courseId: any; courseName: string } | null {
  const paper = S.shuyuan.paper;
  if (paper && String(paper.logId) === logId) {
    const items = resultItems(paper) || [];
    const q = items[idx];
    if (!q) return null;
    const cid = paper.courseId || S.shuyuan.courseId || "";
    const c = courses().find((x) => String(courseIdOf(x)) === String(cid));
    return { q, courseId: cid, courseName: c ? courseLabel(c) : String(paper.templateName || "") };
  }
  const rv = S.shuyuan.recordView;
  if (rv && String(rv.logId || rv.record?.logId || "") === logId) {
    const q = (rv.items || [])[idx];
    if (!q) return null;
    const cid = rv.courseId || S.shuyuan.recordsCourseId || "";
    const c = courses().find((x) => String(courseIdOf(x)) === String(cid));
    return { q, courseId: cid, courseName: c ? courseLabel(c) : String(rv.record?.courseName || rv.record?.recordTitle || "") };
  }
  return null;
}

function reviewImageSrc(logId: string, im: any): string {
  if (typeof im === "string") return /^data:image\//i.test(im) ? im : "";
  if (!im || typeof im !== "object") return "";
  if (typeof im.data_url === "string" && /^data:image\//i.test(im.data_url)) return im.data_url;
  const id = im.id != null ? String(im.id) : "";
  return id ? (S.shuyuan.imageCache[cacheKey(logId, id)] || "") : "";
}

async function addSnapshotToWrongbook(source: AnyObj, qid: string, idx: number, logId: string, subject: string): Promise<void> {
  const q = source.q || {};
  const rawType = String(q.type || "short");
  const type = rawType === "single" || rawType === "choice" ? "choice" : (rawType === "tf" || rawType === "blank" ? rawType : "short");
  const opts = type === "choice" && Array.isArray(q.options)
    ? q.options.map((o: any) => (typeof o === "string" ? o : String(o?.text || "")))
    : (Array.isArray(q.opts) ? q.opts : []);
  const paper = S.shuyuan.paper && String(S.shuyuan.paper.logId) === logId ? S.shuyuan.paper : null;
  const metaImgs = Array.isArray(q.images) && q.images.length ? q.images : (paper ? imgsOfPaper(paper, idx) : []);
  const images = (metaImgs || []).map((im: any, i: number) => {
    const url = reviewImageSrc(logId, im);
    return url ? { id: (im && im.id) || `img-${i}`, name: (im && im.name) || `作答图片 ${i + 1}`, data_url: url } : null;
  }).filter(Boolean);
  const payload = {
    questionId: qid, subject, chapterId: "sy",
    question: {
      id: qid, type, stem: String(q.stem || ""), opts: type === "choice" ? opts : [],
      ansText: String(q.answer ?? q.correctAnswer ?? q.ansText ?? ""),
      exp: String(q.analysis ?? q.explanation ?? q.exp ?? ""), images
    }
  };
  try {
    const res = await studyAddSnapshot(payload);
    applyStudyResponse(res);
    S.shuyuan.addedSnapshots[qid] = true;
    const subName = S.study?.bank.subjects.find((s) => s.id === subject)?.name || subject;
    flash(`已加入期末错题本 · ${subName}`);
    renderKeep();
  } catch (e) {
    flash("加入错题本失败：" + errorText(e), "err");
  }
}

function imgsOfPaper(paper: ShuyuanPaper, idx: number | string): AnyObj[] {
  const arr = paper.images?.[String(idx)];
  return Array.isArray(arr) ? arr : [];
}

async function addSnapshotWrongAction(ds: DOMStringMap): Promise<void> {
  const qid = ds.qid || "";
  const idx = Number(ds.idx);
  const logId = ds.log || "";
  if (!qid || !logId || !isFinite(idx)) return;
  const source = findReviewSource(logId, idx);
  if (!source) { flash("找不到这道题的详情，刷新后再试", "err"); return; }
  const guessed = mapCourseToSubject(source.courseName) || mapCourseToSubject(String(source.q.courseName || ""));
  if (guessed) {
    await addSnapshotToWrongbook(source, qid, idx, logId, guessed);
    return;
  }
  const subs = S.study?.bank.subjects || [];
  const options = subs.map((s) => `<option value="${esc(s.id)}">${esc(s.name)}</option>`).join("");
  const modal = showModal(
    `<form id="snapshot-subject-form" class="modal-form">
      <div class="modal-head"><div class="modal-icon">${icon("wrong", 22)}</div><div><h3>加入期末错题本</h3><p>没有从课程名自动识别出科目，请选择这道题所属的科目。</p></div></div>
      <div class="field"><label for="snap-subject-select">所属科目</label><select id="snap-subject-select" class="select">${options}</select></div>
      <div class="modal-actions"><button type="button" class="btn btn-ghost" data-modal-close>取消</button><button type="submit" class="btn btn-primary">${icon("plus", 16)} 加入错题本</button></div>
    </form>`
  );
  const form = modal.wrap.querySelector("#snapshot-subject-form") as HTMLFormElement | null;
  if (!form) return;
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const sel = form.querySelector("#snap-subject-select") as HTMLSelectElement | null;
    const subject = sel?.value || subs[0]?.id || "m";
    modal.close();
    await addSnapshotToWrongbook(source, qid, idx, logId, subject);
  });
}

/* ---------------- 事件处理 ---------------- */

async function handleAction(act: string, el: HTMLElement): Promise<void> {
  const ds = el.dataset;
  if (act.startsWith("asg-")) {
    await handleAssignmentAction(act, el, renderKeep);
    return;
  }
  switch (act) {
    case "load-study": {
      await loadStudy(true);
      if (S.route.main === "finals" && S.route.sub === "wrong") await ensureWrongData(true);
      renderKeep();
      break;
    }
    case "open-exam-modal": openExamModal(); break;
    case "select-subject": await selectSubject(ds.id || ""); break;
    case "jump-subject": {
      const id = ds.id || "";
      if (id && id !== S.ui.subjectId) { S.ui.subjectId = id; resetSubjectScopedUi(); }
      go(ds.to || "finals/lookup");
      break;
    }
    case "toggle-chapter": await toggleChapter(ds.id || ""); break;
    case "toggle-point": await togglePoint(ds.id || ""); break;
    case "remember-formula": await toggleFormulaRemembered(ds.id || ""); break;
    case "quiz-start": startQuiz(ds.scope || "subject", ds.chapter || undefined); break;
    case "quiz-option": {
      const quiz = S.ui.quiz;
      if (!quiz || quiz.submitted || quiz.submitting) return;
      quiz.input = ds.val || "";
      renderKeep();
      break;
    }
    case "quiz-submit": await quizSubmit(); break;
    case "quiz-self": await quizSelf(ds.ok === "1"); break;
    case "quiz-next": quizNext(); break;
    case "quiz-exit": await quizExit(); break;
    case "quiz-restart": quizRestart(); break;
    case "quiz-goto-wrong": {
      const sid = ds.subject || currentSubjectId();
      if (sid && sid !== S.ui.subjectId) { S.ui.subjectId = sid; resetSubjectScopedUi(); }
      S.ui.quiz = null;
      S.ui.wrongScope = "subject";
      go("/finals/wrong");
      break;
    }
    case "wrong-review-open": openWrongReview(ds.qid || ""); break;
    case "wrong-review-close": closeWrongReview(); break;
    case "wrong-review-reveal": S.ui.wrongReviewRevealed = true; S.ui.scrollToReview = true; renderKeep(); break;
    case "wrong-review-grade": await gradeWrongReview(ds.ok === "1"); break;
    case "toggle-wrong-mastered": await toggleWrongMastered(ds.qid || "", ds.mastered === "1"); break;
    case "wrong-scope": await changeWrongScope(ds.scope || "subject"); break;
    case "wrong-toggle-all": await changeWrongScope(S.ui.wrongScope === "all" ? "subject" : "all"); break;
    case "wrong-reload": await ensureWrongData(true); renderKeep(); break;
    case "open-snapshot-image": openImageModal(ds.src || "", ds.name || "快照图片"); break;
    case "card-flip": flipCard(); break;
    case "card-prev": cardStep(-1); break;
    case "card-next": cardStep(1); break;
    case "card-filter": changeCardFilter(ds.value || "all"); break;
    case "card-grade": await gradeCard(ds.remembered === "1"); break;
    case "shy-refresh": await refreshShuyuan(); break;
    case "shy-demo-start": await startDemo(); break;
    case "shy-recheck": {
      await loadShuyuan(true); await loadPapers();
      flash(S.shuyuan.boot?.demo ? "已重新检测：离线演示" : authOk() ? "已重新检测：已连接" : "已重新检测：未登录");
      renderKeep();
      break;
    }
    case "shy-logout": await logoutAction(ds.clear === "1"); break;
    case "shy-token-save": await saveTokenAction(); break;
    case "shy-har-path-save": await saveHarPathAction(); break;
    case "build-template": await buildFromTemplate(ds.id || ""); break;
    case "new-template": await newTemplateAction(); break;
    case "edit-template": await editTemplateAction(ds.id || ""); break;
    case "duplicate-template": await duplicateTemplateAction(ds.id || ""); break;
    case "delete-template": await deleteTemplateAction(ds.id || ""); break;
    case "add-rule": addRule(); break;
    case "remove-rule": removeRule(Number(ds.i)); break;
    case "save-template": await saveTemplateAction(false); break;
    case "save-template-build": await saveTemplateAction(true); break;
    case "save-draft": await performDraftSave(true); break;
    case "submit-paper": await submitPaperAction(); break;
    case "del-image": await deleteAnswerImage(ds.qa || "", ds.id || ""); break;
    case "view-image": await viewImageAction(ds.log || "", ds.id || "", ds.name || "作答图片"); break;
    case "add-snapshot-wrong": await addSnapshotWrongAction(ds); break;
    case "retry-paper": await retryPaperAction(ds.id || undefined); break;
    case "retry-record": await retryRecordAction(ds.id || undefined); break;
    case "refresh-records": await refreshRecordsAction(); break;
    case "open-record": {
      const logId = ds.log || "";
      if (!logId) return;
      if (ds.course) S.shuyuan.recordsCourseId = ds.course;
      go("/shuyuan/record/" + encodeURIComponent(logId));
      break;
    }
    case "sync-now": await syncNowAction(); break;
    case "sync-reload": await loadSync(true); renderKeep(); break;
    case "migration-reload": await loadMigration(true); renderKeep(); break;
    case "migration-fill": {
      const input = document.getElementById("legacy-path") as HTMLInputElement | null;
      if (input) { input.value = ds.path || ""; input.focus(); }
      break;
    }
    case "update-check": await updateCheckAction(); break;
    case "update-download": await updateDownloadAction(); break;
    case "update-open-installer": {
      try { await openUpdateInstaller(ds.path || ""); flash("已打开安装包"); }
      catch (e) { flash("自动打开安装包失败：" + errorText(e) + "；文件位置：" + (ds.path || ""), "err"); }
      break;
    }
    case "open-url": await openUrlAction(ds.url || ""); break;
    case "backup-export": await backupExportAction(); break;
    default: break;
  }
}

function bindEvents(): void {
  document.addEventListener("click", async (ev) => {
    const target = ev.target as HTMLElement | null;
    if (!target) return;
    const mathBtn = target.closest("[data-math-insert]") as HTMLElement | null;
    if (mathBtn) {
      ev.preventDefault();
      handleMathInsert(mathBtn);
      return;
    }
    const el = target.closest("[data-act]") as HTMLElement | null;
    if (!el || (el as HTMLButtonElement).disabled) return;
    if (el.closest("#modal-root")) return;
    ev.preventDefault();
    try {
      await handleAction(el.dataset.act || "", el);
    } catch (e) {
      console.error(e);
      flash("操作失败：" + errorText(e), "err");
    }
  });

  document.addEventListener("input", (ev) => {
    const t = ev.target as HTMLInputElement | HTMLTextAreaElement | null;
    if (!t) return;
    if (handleAssignmentInput(t)) return;
    if (t.dataset.editorField && S.shuyuan.editor) {
      if (t.dataset.editorField === "name") S.shuyuan.editor.name = t.value;
      if (t.dataset.editorField === "note") S.shuyuan.editor.note = t.value;
      S.shuyuan.editorDirty = true;
      return;
    }
    if (t.dataset.quizInput !== undefined && S.ui.quiz && !S.ui.quiz.submitted) {
      S.ui.quiz.input = t.value;
      const box = document.getElementById("quiz-preview");
      if (box) {
        const p = previewAnswerHtml(t.value);
        box.hidden = !p.show;
        box.innerHTML = p.html;
        box.classList.toggle("has-error", p.incomplete);
      }
      const submit = document.querySelector('[data-act="quiz-submit"]') as HTMLButtonElement | null;
      if (submit) submit.disabled = S.ui.quiz.submitting || !t.value.trim();
      autoGrow(t);
      return;
    }
    if (t.dataset.qa !== undefined && t instanceof HTMLTextAreaElement && !t.classList.contains("ans-file")) {
      if (!S.shuyuan.paper || S.shuyuan.paper.status === "submitted") return;
      const qa = t.dataset.qa;
      S.shuyuan.answers[qa] = t.value;
      updatePaperPreviewDom(qa);
      autoGrow(t);
      queueDraft();
      return;
    }
    if (t.dataset.ef === "qnum" || t.dataset.ef === "score") {
      const e = S.shuyuan.editor;
      if (!e) return;
      const i = Number(t.dataset.i);
      const it = e.items[i];
      if (!it) return;
      const max = t.dataset.ef === "qnum" ? 200 : 100;
      const n = parseInt(t.value, 10);
      if (!isNaN(n)) {
        it[t.dataset.ef === "qnum" ? "questionNum" : "score"] = Math.max(1, Math.min(max, n));
        S.shuyuan.editorDirty = true;
        updateEditorSummaryDom();
      }
    }
  });

  document.addEventListener("change", async (ev) => {
    const t = ev.target as HTMLInputElement | HTMLSelectElement | null;
    if (!t) return;
    try {
      if (await handleAssignmentChange(t, renderKeep)) return;
      if (t.id === "demo-check" && t instanceof HTMLInputElement) {
        await toggleDemo(t.checked);
        return;
      }
      if (t.id === "har-file" && t instanceof HTMLInputElement) {
        await handleHarFile(t);
        return;
      }
      if (t.id === "wrong-mastered-toggle" && t instanceof HTMLInputElement) {
        await changeWrongScope(S.ui.wrongScope, t.checked);
        return;
      }
      if (t.classList.contains("ans-file") && t instanceof HTMLInputElement) {
        await uploadAnswerImages(t);
        return;
      }
      if (t.dataset.qa !== undefined && t instanceof HTMLInputElement && t.type === "radio") {
        const paper = S.shuyuan.paper;
        if (!paper || paper.status === "submitted") return;
        const qa = t.dataset.qa;
        S.shuyuan.answers[qa] = t.value;
        const card = t.closest(".qcard");
        if (card) {
          card.querySelectorAll(".option").forEach((lab) => {
            const inp = lab.querySelector('input[type="radio"]') as HTMLInputElement | null;
            const on = !!(inp && inp.checked);
            lab.classList.toggle("is-checked", on);
          });
        }
        refreshPaperAnswerDom();
        queueDraft();
        return;
      }
      if (t.dataset.editorCourse !== undefined) {
        const e = S.shuyuan.editor;
        if (!e) return;
        const cid = t.value;
        const c = courses().find((x) => String(courseIdOf(x)) === String(cid));
        const hadFilled = e.items.some((it) => !!it.knowledgeId);
        e.courseId = c ? courseIdOf(c) : cid;
        e.courseName = c ? courseLabel(c) : "";
        e.items = [blankRule()];
        S.shuyuan.types = {};
        S.shuyuan.points = [];
        S.shuyuan.pointsFor = "";
        S.shuyuan.editorDirty = true;
        try { await loadPoints(e.courseId); } catch (err) { flash("读取知识点失败：" + errorText(err), "err"); }
        if (hadFilled) flash("已切换课程，规则已重置");
        renderKeep();
        return;
      }
      if (t.dataset.shyCourse !== undefined) {
        S.shuyuan.courseId = t.value;
        renderKeep();
        return;
      }
      if (t.dataset.recordsCourse !== undefined) {
        S.shuyuan.recordsCourseId = t.value;
        await loadRecords(t.value);
        renderKeep();
        return;
      }
      if (t.dataset.ef === "k") {
        const e = S.shuyuan.editor;
        if (!e) return;
        const i = Number(t.dataset.i);
        const it = e.items[i];
        if (!it) return;
        const raw = t.value.trim();
        const p = S.shuyuan.points.find((x) => knowledgeLabel(x) === raw) || S.shuyuan.points.find((x) => String(x.knowledgeName || x.name || "").trim() === raw);
        if (!p) {
          flash("没找到这个知识点，请从下拉列表里选择", "err");
          renderKeep();
          return;
        }
        const kid = p.knowledgeId ?? p.id;
        if (String(kid) === String(it.knowledgeId)) return;
        it.knowledgeId = kid;
        it.knowledgeName = p.knowledgeName ?? p.name ?? "";
        it.titleTypeId = 0; it.titleTypeName = ""; it.levelId = 0; it.levelName = "";
        S.shuyuan.editorDirty = true;
        try { await ensureTypes(kid); } catch (err) { flash("读取题型失败：" + errorText(err), "err"); }
        const combos = flattenTypes(S.shuyuan.types[`${e.courseId}:${kid}`] || []);
        if (combos.length) {
          const c = combos[0];
          it.titleTypeId = c.titleTypeId; it.titleTypeName = c.titleTypeName;
          it.levelId = c.levelId; it.levelName = c.levelName;
        }
        renderKeep();
        return;
      }
      if (t.dataset.ef === "type") {
        const e = S.shuyuan.editor;
        if (!e) return;
        const i = Number(t.dataset.i);
        const it = e.items[i];
        if (!it) return;
        const c = flattenTypes(S.shuyuan.types[`${e.courseId}:${it.knowledgeId}`] || []).find((x) => x.key === t.value);
        if (c) {
          it.titleTypeId = c.titleTypeId; it.titleTypeName = c.titleTypeName;
          it.levelId = c.levelId; it.levelName = c.levelName;
          S.shuyuan.editorDirty = true;
        }
        return;
      }
      if (t.dataset.ef === "qnum" || t.dataset.ef === "score") {
        const e = S.shuyuan.editor;
        if (!e) return;
        const it = e.items[Number(t.dataset.i)];
        if (!it) return;
        const max = t.dataset.ef === "qnum" ? 200 : 100;
        const n = Math.max(1, Math.min(max, parseInt(t.value, 10) || 1));
        it[t.dataset.ef === "qnum" ? "questionNum" : "score"] = n;
        t.value = String(n);
        updateEditorSummaryDom();
        return;
      }
    } catch (e) {
      console.error(e);
      flash("操作失败：" + errorText(e), "err");
    }
  });

  document.addEventListener("submit", async (ev) => {
    const form = ev.target as HTMLFormElement | null;
    if (!form) return;
    ev.preventDefault();
    try {
      if (form.id === "login-form") await submitLogin("login");
      else if (form.id === "set-login-form") await submitLogin("set");
      else if (form.id === "sync-form") await syncFormSubmit(form);
      else if (form.id === "legacy-form") {
        const val = (document.getElementById("legacy-path") as HTMLInputElement | null)?.value || "";
        await migrationFormSubmit(val);
      } else if (form.id === "backup-form") {
        const val = (document.getElementById("backup-path") as HTMLInputElement | null)?.value || "";
        await backupFormSubmit(val);
      }
    } catch (e) {
      console.error(e);
      flash("提交失败：" + errorText(e), "err");
    }
  });

  document.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") {
      if (closeTopModal()) ev.preventDefault();
      return;
    }
    if ((ev.key === "Enter" || ev.key === " ") && !(ev.target as HTMLElement | null)?.closest("input, textarea, select, button, a")) {
      const el = document.activeElement as HTMLElement | null;
      if (el && el.matches("[role='button'][data-act]")) {
        ev.preventDefault();
        el.click();
      }
    }
  });

  window.addEventListener("hashchange", () => { void handleHashChange(); });
  window.addEventListener("beforeunload", () => {
    if (S.shuyuan.paper && S.shuyuan.paper.status !== "submitted" && S.shuyuan.draftDirty) {
      void performDraftSave(false);
    }
  });
}

function handleMathInsert(btn: HTMLElement): void {
  const snippet = btn.dataset.mathInsert || "";
  if (!snippet) return;
  if (btn.dataset.qa !== undefined) {
    // 试卷作答框
    const qa = btn.dataset.qa;
    const ta = document.querySelector(`.paper-answer-input[data-qa="${CSS.escape(qa)}"]`) as HTMLTextAreaElement | null;
    if (!ta) return;
    const start = typeof ta.selectionStart === "number" ? ta.selectionStart : ta.value.length;
    const end = typeof ta.selectionEnd === "number" ? ta.selectionEnd : start;
    const next = insertSnippetText(ta.value, start, end, snippet);
    ta.value = next.value;
    ta.focus();
    try { ta.setSelectionRange(next.caret, next.caret); } catch { /* ignore */ }
    S.shuyuan.answers[qa] = ta.value;
    updatePaperPreviewDom(qa);
    autoGrow(ta);
    queueDraft();
    return;
  }
  // 刷题作答框
  const ta = document.querySelector(".quiz-answer-input") as HTMLTextAreaElement | null;
  const quiz = S.ui.quiz;
  if (!ta || !quiz || quiz.submitted) return;
  const start = typeof ta.selectionStart === "number" ? ta.selectionStart : ta.value.length;
  const end = typeof ta.selectionEnd === "number" ? ta.selectionEnd : start;
  const next = insertSnippetText(ta.value, start, end, snippet);
  ta.value = next.value;
  quiz.input = next.value;
  ta.focus();
  try { ta.setSelectionRange(next.caret, next.caret); } catch { /* ignore */ }
  const box = document.getElementById("quiz-preview");
  if (box) {
    const p = previewAnswerHtml(ta.value);
    box.hidden = !p.show;
    box.innerHTML = p.html;
    box.classList.toggle("has-error", p.incomplete);
  }
  const submit = document.querySelector('[data-act="quiz-submit"]') as HTMLButtonElement | null;
  if (submit) submit.disabled = quiz.submitting || !ta.value.trim();
  autoGrow(ta);
}

/* ---------------- 启动 ---------------- */

export async function initApp(): Promise<void> {
  const root = appEl();
  if (!root) return;
  root.innerHTML = bootSplash();
  bindEvents();
  try {
    await Promise.all([
      loadStudy(), loadShuyuan(), loadAppInfo(), loadSync(), loadMigration(), loadAssignments()
    ]);
    if (!location.hash) history.replaceState(null, "", "#/overview");
    S.route = parseRoute();
    await prepareRouteData(S.route);
    S.booted = true;
    render();
    if (S.studyError) flash("部分学习数据暂时没读出来，可点重试", "err");
  } catch (e) {
    console.error(e);
    root.innerHTML = `<div class="boot-screen"><div class="boot-logo">${brandMark(58)}</div><h1>FinalReview</h1><p>${esc(errorText(e))}</p><button class="btn btn-primary" onclick="location.reload()">重新加载</button></div>`;
  }
}
