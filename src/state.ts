import type {
  AnyObj, AppInfo, QuizSession, ShuyuanPaper, StudySnapshot, SyncBundle, WrongData
} from "./types";
import type { ShuyuanBoot } from "./api";

export interface Route {
  main: "overview" | "finals" | "shuyuan" | "assignments" | "profile";
  sub: string;
  id: string;
  raw: string;
}

export function parseRoute(hash = location.hash): Route {
  const raw = String(hash || "").replace(/^#\/?/, "").split("?")[0];
  const parts = raw.split("/").filter(Boolean);
  const head = parts[0] || "overview";
  if (head === "finals") {
    const sub = ["lookup", "quiz", "wrong", "cards"].includes(parts[1]) ? parts[1] : "lookup";
    return { main: "finals", sub, id: "", raw: `finals/${sub}` };
  }
  if (head === "shuyuan") {
    const allowed = ["build", "records", "templates", "settings", "login", "editor", "paper", "record"];
    const sub = allowed.includes(parts[1]) ? parts[1] : "build";
    let id = parts[2] ? decodeURIComponent(parts.slice(2).join("/")) : "";
    if (sub === "editor" && parts[1] && !allowed.includes(parts[1])) {
      // #/shuyuan/<templateId> 不作为编辑器入口，保持组卷首页
    }
    return { main: "shuyuan", sub, id, raw: `shuyuan/${sub}${id ? "/" + id : ""}` };
  }
  if (head === "assignments") {
    if (parts[1] === "import") {
      return { main: "assignments", sub: "import", id: "", raw: "assignments/import" };
    }
    if (parts[1] === "quiz" && parts[2]) {
      const id = decodeURIComponent(parts.slice(2).join("/"));
      return { main: "assignments", sub: "quiz", id, raw: `assignments/quiz/${id}` };
    }
    return { main: "assignments", sub: "list", id: "", raw: "assignments" };
  }
  if (head === "me" || head === "profile") {
    return { main: "profile", sub: parts[1] || "", id: "", raw: "profile" };
  }
  if (head === "overview" || head === "") {
    return { main: "overview", sub: "", id: "", raw: "overview" };
  }
  return { main: "overview", sub: "", id: "", raw: "overview" };
}

export function go(path: string, replace = false): void {
  const clean = String(path || "").replace(/^#\/?/, "").replace(/^\/+|\/+$/g, "") || "overview";
  const hash = "#/" + clean;
  if (location.hash === hash) {
    window.dispatchEvent(new HashChangeEvent("hashchange"));
    return;
  }
  if (replace) {
    history.replaceState(null, "", hash);
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  } else {
    location.hash = hash;
  }
}

export interface EditorState {
  id: string | null;
  name: string;
  note: string;
  courseId: number | string;
  courseName: string;
  items: AnyObj[];
  createdAt?: string;
  updatedAt?: string;
  lastUsedAt?: string | null;
}

export const S = {
  route: parseRoute(),
  study: null as StudySnapshot | null,
  studyLoading: true,
  studyError: "",
  ui: {
    subjectId: "",
    lookupSubject: "",
    lookupChapterId: "" as string | null,
    quiz: null as QuizSession | null,
    wrongScope: "subject" as "subject" | "all",
    wrongIncludeMastered: false,
    wrongData: { items: [], count: 0, activeCount: 0, dueCount: 0, loading: false, error: "", key: "" } as WrongData,
    wrongReviewQid: "",
    wrongReviewRevealed: false,
    cardIndex: 0,
    cardRevealed: false,
    cardFilter: "all" as "all" | "unseen",
    scrollToReview: false
  },
  shuyuan: {
    boot: null as ShuyuanBoot | null,
    papers: [] as AnyObj[],
    loading: true,
    error: "",
    busy: "",
    courseId: "" as string | number,
    points: [] as AnyObj[],
    pointsFor: "",
    types: {} as Record<string, AnyObj[]>,
    editor: null as EditorState | null,
    editorDirty: false,
    editorLoading: false,
    paper: null as ShuyuanPaper | null,
    answers: {} as Record<string, string>,
    paperLoading: false,
    paperError: "",
    paperBusy: false,
    paperFromCache: false,
    imageCache: {} as Record<string, string>,
    records: [] as AnyObj[],
    recordsCourseId: "" as string | number,
    recordsLoaded: false,
    recordsLoading: false,
    recordsError: "",
    recordView: null as AnyObj | null,
    recordLoading: false,
    recordError: "",
    draftTimer: null as number | null,
    draftStatus: "",
    draftSaving: false,
    draftDirty: false,
    addedSnapshots: {} as Record<string, boolean>
  },
  assignments: {
    loaded: false,
    loading: false,
    error: "",
    platforms: [] as AnyObj[],
    list: [] as AnyObj[],
    importTab: "file" as "file" | "text" | "online",
    platform: "yuketang",
    cookie: "",
    url: "",
    courseId: "",
    host: "",
    onlineBusy: false,
    onlineError: "",
    onlineResult: null as AnyObj | null,
    loginUser: "",
    loginPass: "",
    loginBusy: false,
    loginError: "",
    loginStatus: "",
    loginProfile: null as AnyObj | null,
    loginCourses: [] as AnyObj[],
    qrImage: "",
    qrToken: "",
    qrStatus: "",
    qrBusy: false,
    fileBusy: false,
    parseText: "",
    parseTitle: "",
    textBusy: false,
    draft: null as AnyObj | null,
    draftDirty: false,
    draftError: "",
    saveBusy: false,
    quizId: "",
    quizIndex: 0,
    quizInputs: {} as Record<string, string>,
    quizBusy: false,
    wrongBusy: "",
    wrongAdded: {} as Record<string, boolean>
  },
  app: {
    info: null as AppInfo | null,
    infoError: "",
    migration: null as AnyObj | null,
    migrationError: "",
    migrationBusy: false,
    migrationLast: null as AnyObj | null,
    sync: null as SyncBundle | null,
    syncError: "",
    syncLoading: false,
    syncBusy: false,
    update: null as AnyObj | null,
    updateBusy: false,
    updateError: "",
    updateDownloading: false,
    updateDownload: null as AnyObj | null,
    backupBusy: false,
    backupResult: null as AnyObj | null,
    backupError: "",
    restoreBusy: false
  },
  booted: false
};

export function currentSubjectId(): string {
  return S.ui.subjectId || S.study?.bank.subjects[0]?.id || "";
}
