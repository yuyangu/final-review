import type {
  AnyObj, Bank, Chapter, Formula, Overview, Point, Question, ShuyuanPaper, ShuyuanTemplate,
  ShuyuanTemplateItem, StudySnapshot, StudyState, Subject, WrongData
} from "./types";

export const TYPE_NAMES: Record<string, string> = {
  choice: "单选", tf: "判断", blank: "填空", short: "简答"
};

export function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

export function formatWhen(value: unknown): string {
  if (!value) return "—";
  const d = new Date(String(value));
  if (isNaN(d.getTime())) return String(value);
  return `${d.getMonth() + 1} 月 ${d.getDate()} 日 ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

export function formatDate(value: unknown): string {
  if (!value) return "—";
  const d = new Date(String(value));
  if (isNaN(d.getTime())) return String(value);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

export function formatEpoch(sec: unknown): string {
  if (!sec) return "—";
  const n = Number(sec);
  if (!isFinite(n) || n <= 0) return "—";
  return formatWhen(new Date(n * 1000).toISOString());
}

export function examCountdown(dateStr: unknown): { days: number; state: "future" | "today" | "past" | "unknown"; label: string } {
  const s = String(dateStr || "").trim();
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})/.exec(s);
  if (!m) return { days: 0, state: "unknown", label: "待定" };
  const exam = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])).getTime();
  if (isNaN(exam)) return { days: 0, state: "unknown", label: "待定" };
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const days = Math.round((exam - today) / 86400000);
  if (days > 0) return { days, state: "future", label: `D-${days}` };
  if (days === 0) return { days: 0, state: "today", label: "今天考试" };
  return { days: 0, state: "past", label: "已结束" };
}

export function weekdayOf(dateStr: string): string {
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})/.exec(String(dateStr || ""));
  if (!m) return "";
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  if (isNaN(d.getTime())) return "";
  return "周" + ["日", "一", "二", "三", "四", "五", "六"][d.getDay()];
}

export function emptyBank(): Bank {
  return { subjects: [], chapters: [], questions: [] };
}

export function emptyStudyState(): StudyState {
  return {
    masteredPoints: [], rememberedCards: [], cards: {}, answered: {}, wrong: {},
    examOverrides: {}, examDates: {}, settings: {}
  };
}

export function normalizeStudyState(raw: any): StudyState {
  const s = raw && typeof raw === "object" ? raw : {};
  const arr = (v: unknown): string[] => (Array.isArray(v) ? v.map(String) : []);
  return {
    ...s,
    masteredPoints: arr(s.masteredPoints ?? s.mastered_points),
    rememberedCards: arr(s.rememberedCards ?? s.remembered_cards),
    cards: s.cards && typeof s.cards === "object" ? s.cards : {},
    answered: s.answered && typeof s.answered === "object" ? s.answered : {},
    wrong: s.wrong && typeof s.wrong === "object" ? s.wrong : {},
    examOverrides: s.examOverrides && typeof s.examOverrides === "object" ? s.examOverrides : {},
    examDates: s.examDates && typeof s.examDates === "object" ? s.examDates : {},
    settings: s.settings && typeof s.settings === "object" ? s.settings : {}
  };
}

export function normalizeBank(raw: any): Bank {
  const b = raw && typeof raw === "object" ? raw : {};
  return {
    subjects: Array.isArray(b.subjects) ? b.subjects : [],
    chapters: Array.isArray(b.chapters) ? b.chapters : [],
    questions: Array.isArray(b.questions) ? b.questions : []
  };
}

/** 后端 overview 缺失时的兜底汇总，避免一次空返回导致白屏。 */
export function buildFallbackOverview(bank: Bank, stateIn: StudyState): Overview {
  const state = normalizeStudyState(stateIn);
  const examDates: Record<string, string> = {};
  const subjects: AnyObj[] = [];
  let totals: AnyObj = {
    pointsTotal: 0, pointsMastered: 0, formulasTotal: 0, formulasRemembered: 0, qTotal: 0,
    answered: 0, correctDistinct: 0, wrongActive: 0, wrongDue: 0, accuracyPct: 0, masteredPct: 0
  };
  const masteredSet = new Set(state.masteredPoints);
  const rememberedSet = new Set(state.rememberedCards);
  const now = Date.now();
  const wrongArr = Object.values(state.wrong || {});
  for (const sub of bank.subjects) {
    const chapters = bank.chapters.filter((c) => c.subject === sub.id);
    const points = chapters.flatMap((c) => c.points || []);
    const formulas = chapters.flatMap((c) => c.formulas || []);
    const qs = bank.questions.filter((q) => chapterSubject(bank, q) === sub.id);
    const mastered = points.filter((p) => masteredSet.has(p.id)).length;
    const remembered = formulas.filter((f) => rememberedSet.has(f.id)).length;
    const answeredQs = qs.filter((q) => state.answered[q.id] && ((Number(state.answered[q.id].total) || 0) > 0 || state.answered[q.id].right != null || state.answered[q.id].wrong != null));
    const correctDistinct = answeredQs.filter((q) => {
      const a = state.answered[q.id];
      return (Number(a.right ?? a.correct) || 0) > 0 && (Number(a.wrong) || 0) === 0;
    }).length;
    const activeWrong = wrongArr.filter((w: any) => !w.mastered && (w.subjectId || subjectOfWrong(bank, w)) === sub.id);
    const dueWrong = activeWrong.filter((w: any) => w.due != null ? !!w.due : Number(w.dueAt || 0) <= now);
    const date = state.examDates?.[sub.id] || state.examOverrides?.[sub.id] || sub.exam || "";
    examDates[sub.id] = date;
    const cd = examCountdown(date);
    const st: AnyObj = {
      id: sub.id, name: sub.name, color: sub.color, examDate: date, daysLeft: cd.days,
      pointsTotal: points.length, pointsMastered: mastered,
      masteredPct: points.length ? Math.round(mastered * 100 / points.length) : 0,
      formulasTotal: formulas.length, formulasRemembered: remembered,
      qTotal: qs.length, answered: answeredQs.length, correctDistinct,
      accuracyPct: answeredQs.length ? Math.round(correctDistinct * 100 / answeredQs.length) : 0,
      wrongActive: activeWrong.length, wrongDue: dueWrong.length,
      chapters: chapters.map((c) => {
        const cp = c.points || [];
        return { id: c.id, name: c.name, pointsTotal: cp.length, pointsMastered: cp.filter((p) => masteredSet.has(p.id)).length };
      })
    };
    subjects.push(st);
    for (const k of ["pointsTotal", "pointsMastered", "formulasTotal", "formulasRemembered", "qTotal", "answered", "correctDistinct", "wrongActive", "wrongDue"]) {
      totals[k] = (Number(totals[k]) || 0) + (Number(st[k]) || 0);
    }
  }
  totals.masteredPct = totals.pointsTotal ? Math.round(totals.pointsMastered * 100 / totals.pointsTotal) : 0;
  totals.accuracyPct = totals.answered ? Math.round(totals.correctDistinct * 100 / totals.answered) : 0;
  return {
    generatedAt: new Date().toISOString(), examDates, activeSubjects: [], subjects, totals,
    wrong: { active: totals.wrongActive, due: totals.wrongDue, total: wrongArr.length }
  };
}

export function normalizeStudySnapshot(raw: any): StudySnapshot {
  const r = raw && typeof raw === "object" ? raw : {};
  const src = r.data && typeof r.data === "object" && !r.bank ? { ...r, ...r.data } : r;
  const bank = normalizeBank(src.bank);
  const state = normalizeStudyState(src.state);
  const settings = src.settings && typeof src.settings === "object" ? src.settings : (state.settings || {});
  let overview: Overview;
  if (src.overview && Array.isArray(src.overview.subjects)) {
    overview = src.overview as Overview;
    overview.totals = overview.totals && typeof overview.totals === "object"
      ? overview.totals
      : buildFallbackOverview(bank, state).totals;
    overview.subjects = overview.subjects.map((s: AnyObj, i: number) => {
      const base = buildFallbackOverview(bank, state).subjects[i] || {};
      return { ...base, ...s };
    });
    if (!overview.wrong) overview.wrong = { active: overview.totals.wrongActive || 0, due: overview.totals.wrongDue || 0 };
  } else {
    overview = buildFallbackOverview(bank, state);
  }
  return {
    bank, state, overview, settings,
    loadInfo: src.loadInfo || src.load_info,
    generatedAt: src.generatedAt || src.generated_at || ""
  };
}

export function chapterSubject(bank: Bank, q: Question): string {
  if (q.subjectId) return String(q.subjectId);
  if (q.subject) return String(q.subject);
  const ch = bank.chapters.find((c) => c.id === (q.ch || q.chapterId));
  return ch ? ch.subject : "";
}

function subjectOfWrong(bank: Bank, w: any): string {
  const q = bank.questions.find((x) => x.id === (w.qid || w.questionId));
  return q ? chapterSubject(bank, q) : String(w.subjectId || "");
}

export function subjectOf(bank: Bank, id: string): Subject | undefined {
  return bank.subjects.find((s) => s.id === id);
}

export function chaptersOf(bank: Bank, subjectId: string): Chapter[] {
  return bank.chapters.filter((c) => c.subject === subjectId);
}

export function chapterOf(bank: Bank, id: string): Chapter | undefined {
  return bank.chapters.find((c) => c.id === id);
}

export function questionById(bank: Bank, id: string): Question | undefined {
  return bank.questions.find((q) => q.id === id);
}

export function questionsOf(bank: Bank, subjectId: string, chapterId?: string): Question[] {
  return bank.questions.filter((q) => {
    if (chapterId && (q.ch || q.chapterId) !== chapterId) return false;
    return chapterSubject(bank, q) === subjectId;
  });
}

export function chaptersWithQuestions(bank: Bank, subjectId: string): Chapter[] {
  return chaptersOf(bank, subjectId).filter((c) => questionsOf(bank, subjectId, c.id).length > 0);
}

export function allPoints(bank: Bank, subjectId: string): Point[] {
  return chaptersOf(bank, subjectId).flatMap((c) => c.points || []);
}

export function allFormulas(bank: Bank, subjectId: string): Formula[] {
  return chaptersOf(bank, subjectId).flatMap((c) => c.formulas || []);
}

export function bankCounts(bank: Bank): { subjects: number; chapters: number; points: number; questions: number; formulas: number } {
  return {
    subjects: bank.subjects.length,
    chapters: bank.chapters.length,
    points: bank.chapters.reduce((n, c) => n + (c.points || []).length, 0),
    questions: bank.questions.length,
    formulas: bank.chapters.reduce((n, c) => n + (c.formulas || []).length, 0)
  };
}

export function subjectStat(overview: Overview | null, id: string): AnyObj {
  const s = overview?.subjects?.find((x: AnyObj) => x.id === id);
  if (s) return s;
  return { id, name: id, pointsTotal: 0, pointsMastered: 0, masteredPct: 0, accuracyPct: 0, wrongDue: 0, wrongActive: 0 };
}

export function examDateOf(overview: Overview | null, subject: Subject | undefined, id: string): string {
  if (!subject) return "";
  return overview?.examDates?.[id] || subjectStat(overview, id).examDate || subject.exam || "";
}

export function knowledgeLabel(p: any): string {
  const id = p.knowledgeId ?? p.id ?? "";
  const name = p.knowledgeName ?? p.name ?? "";
  return `${name} #${id}`;
}

export function typeKey(tt: any, lv: any): string {
  const tid = tt.titleTypeId ?? tt.titleTypeID ?? tt.typeId ?? tt.id;
  const lid = lv.levelId ?? lv.levelID ?? lv.id;
  return `${tid}:${lid}`;
}

export function typeNameOf(tt: any): string {
  return tt.titleTypeChs || tt.titleTypeName || tt.name || ("题型 " + (tt.titleTypeId ?? ""));
}

export function levelNameOf(lv: any): string {
  return lv.levelChs || lv.levelName || lv.name || ("难度 " + (lv.levelId ?? ""));
}

export function flattenTypes(arr: any): AnyObj[] {
  const out: AnyObj[] = [];
  for (const tt of (Array.isArray(arr) ? arr : [])) {
    const levels = tt.levelDetails || tt.levels || tt.levelList || [];
    for (const lv of levels) {
      out.push({
        key: typeKey(tt, lv), titleTypeId: tt.titleTypeId ?? tt.titleTypeID ?? tt.typeId ?? tt.id,
        titleTypeName: typeNameOf(tt), levelId: lv.levelId ?? lv.levelID ?? lv.id,
        levelName: levelNameOf(lv), totalNum: lv.totalNum ?? lv.questionNum ?? lv.count
      });
    }
  }
  return out;
}

export function blankRule(): ShuyuanTemplateItem {
  return {
    knowledgeId: 0, knowledgeName: "", titleTypeId: 0, titleTypeName: "",
    levelId: 0, levelName: "", questionNum: 1, score: 1
  };
}

export function sumRules(items: any[] | undefined): { q: number; s: number } {
  let q = 0;
  let s = 0;
  for (const it of (items || [])) {
    const qn = Number(it.questionNum) || 0;
    q += qn;
    s += qn * (Number(it.score) || 0);
  }
  return { q, s };
}

export function templateTotal(t: ShuyuanTemplate): number {
  return sumRules(t.items).q;
}

export function templateScore(t: ShuyuanTemplate): number {
  return sumRules(t.items).s;
}

export function normCmp(s: unknown): string {
  return String(s == null ? "" : s).replace(/\s+/g, "").toUpperCase();
}

export function isRightReview(r: any): boolean {
  const u = normCmp(r?.userAnswer);
  const a = normCmp(r?.answer);
  return !!a && u === a;
}

export function resultItems(p: ShuyuanPaper | null | undefined): AnyObj[] | null {
  const r = p?.result;
  if (Array.isArray(r)) return r;
  if (r && typeof r === "object" && Array.isArray(r.items)) return r.items;
  return null;
}

export function normalizeWrongResult(raw: any, key: string): WrongData {
  const r = raw && typeof raw === "object" ? raw : {};
  const rawItems = Array.isArray(r.items) ? r.items : [];
  const items = rawItems.map((it: any) => {
    if (!it || typeof it !== "object") return it;
    const rec = it.record && typeof it.record === "object" ? it.record : {
      qid: it.qid ?? it.questionId, count: it.count ?? 0, streak: it.streak ?? 0,
      lastWrongAt: it.lastWrongAt ?? it.last_wrong_at ?? 0, dueAt: it.dueAt ?? it.due_at ?? 0,
      mastered: !!it.mastered, due: !!it.due
    };
    return { ...it, record: rec };
  });
  return {
    items,
    count: Number(r.count ?? items.length) || items.length,
    activeCount: Number(r.activeCount ?? r.active ?? r.active_count ?? items.filter((x: any) => !x.record?.mastered).length) || 0,
    dueCount: Number(r.dueCount ?? r.due ?? r.due_count ?? items.filter((x: any) => x.record?.due).length) || 0,
    loading: false, error: "", key
  };
}

export function dataUrlFromImageData(res: any): string {
  const r = res && typeof res === "object" ? res : {};
  if (typeof r.data_url === "string" && /^data:image\//i.test(r.data_url)) return r.data_url;
  if (typeof r.dataUrl === "string" && /^data:image\//i.test(r.dataUrl)) return r.dataUrl;
  const mime = /^image\/[a-z0-9.+-]+$/i.test(String(r.mime || "")) ? String(r.mime) : "image/png";
  const b64 = String(r.data_b64 || r.dataB64 || r.data || "");
  if (b64) return `data:${mime};base64,${b64.replace(/^data:image\/[^;]+;base64,/, "")}`;
  return "";
}

export function imageExt(mime: string): string {
  if (/png/i.test(mime)) return "png";
  if (/webp/i.test(mime)) return "webp";
  if (/gif/i.test(mime)) return "gif";
  return "jpg";
}

export function fileSafeName(name: string): string {
  return String(name || "image").replace(/[\\/:*?"<>|]+/g, "_").slice(0, 80) || "image";
}

export function shortText(text: unknown, max = 68): string {
  const s = String(text ?? "").replace(/\s+/g, " ").trim();
  return s.length > max ? s.slice(0, max) + "…" : s;
}

export interface UpdatePackage {
  url: string;
  sha256: string;
  fileName: string;
  note: string;
}

/** 从更新清单里选当前平台安装包；字段名兼容 windows/android 多套约定。 */
export function pickUpdatePackage(res: AnyObj | null | undefined, platform: string): UpdatePackage {
  const r = res && typeof res === "object" ? res : {};
  const manifest = r.manifest && typeof r.manifest === "object" ? r.manifest : {};
  const isAndroid = /android/i.test(String(platform || ""));
  const win = r.windows && typeof r.windows === "object" ? r.windows : (manifest.windows || {});
  const and = r.android && typeof r.android === "object" ? r.android : (manifest.android || {});
  const pkg: AnyObj = isAndroid ? and : { ...(manifest.windows || {}), ...win };
  let url = String(pkg.url || pkg.downloadUrl || pkg.download_url || pkg.apkUrl || pkg.apk_url || pkg.href || "");
  if (!url && isAndroid) url = String(manifest.apkUrl || manifest.apk_url || manifest.url || "");
  if (!url) url = String(manifest.downloadUrl || manifest.download_url || manifest.url || r.url || "");
  const sha256 = String(pkg.sha256 || pkg.sha || manifest.sha256 || "");
  const note = String(pkg.note || pkg.releaseNote || manifest.note || manifest.releaseNote || "");
  let fileName = String(pkg.fileName || pkg.file_name || "");
  if (!fileName && url) {
    try {
      fileName = decodeURIComponent(url.split("?")[0].split("/").pop() || "");
    } catch { fileName = url.split("?")[0].split("/").pop() || ""; }
  }
  const fallbackExt = isAndroid ? "apk" : "exe";
  if (!fileName || !/\.[a-z0-9]{2,5}$/i.test(fileName)) {
    fileName = `FinalReview-${String(r.latest || "update").replace(/^v/i, "")}.${fallbackExt}`;
  }
  return { url, sha256, fileName, note };
}
