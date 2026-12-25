import { invoke } from "@tauri-apps/api/core";
import { dataUrlFromImageData, normalizeStudySnapshot } from "./domain";
import type { AnyObj, AppInfo, ShuyuanPaper, ShuyuanTemplate, StudySnapshot, SyncBundle, SyncConfig } from "./types";

export function errorText(e: unknown): string {
  if (e == null) return "操作失败，请稍后再试";
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message || "操作失败，请稍后再试";
  if (typeof e === "object" && "message" in (e as AnyObj)) return String((e as AnyObj).message);
  try { return JSON.stringify(e); } catch { return String(e); }
}

/** 统一 Tauri invoke 包装：命令缺失、业务 reject、网络异常都转成可读中文。 */
export async function call<T = any>(cmd: string, args?: AnyObj): Promise<T> {
  try {
    return args === undefined ? await invoke<T>(cmd) : await invoke<T>(cmd, args);
  } catch (e) {
    const msg = errorText(e);
    if (/not found|unknown command|command .* not/i.test(msg)) {
      throw new Error(`当前版本暂未提供「${cmd}」能力（${msg}）`);
    }
    throw new Error(msg);
  }
}

/** 兼容 {ok:true,data:{...}} 与扁平 {ok:true,...} 两种包装。 */
export function flatten(raw: any): AnyObj {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return {};
  if (raw.data && typeof raw.data === "object" && !Array.isArray(raw.data)) {
    const merged: AnyObj = { ...raw, ...raw.data };
    if (raw.ok !== undefined) merged.ok = raw.ok;
    return merged;
  }
  return raw as AnyObj;
}

async function shy<T = AnyObj>(cmd: string, args: AnyObj = {}): Promise<T> {
  const res = await call<any>(cmd, args);
  const flat = flatten(res);
  if (flat && flat.ok === false) throw new Error(String(flat.error || flat.message || "操作失败"));
  return flat as T;
}

/* ---------------- 期末冲刺 study_* ---------------- */

export async function studyBootstrap(): Promise<StudySnapshot> {
  const raw = await call("study_bootstrap", {});
  return normalizeStudySnapshot(raw);
}

export async function studyAnswer(questionId: string, answer: string, selfCorrect?: boolean): Promise<AnyObj> {
  const args: AnyObj = { question_id: questionId, answer };
  if (typeof selfCorrect === "boolean") args.self_correct = selfCorrect;
  return flatten(await call("study_answer", args));
}

export async function studyWrongbook(params: { subject_id?: string; include_mastered?: boolean; chapter_id?: string }): Promise<AnyObj> {
  const args: AnyObj = {};
  if (params.subject_id) args.subject_id = params.subject_id;
  if (params.chapter_id) args.chapter_id = params.chapter_id;
  if (params.include_mastered) args.include_mastered = true;
  return flatten(await call("study_wrongbook", args));
}

export async function studyReviewWrong(questionId: string, correct: boolean): Promise<AnyObj> {
  return flatten(await call("study_review_wrong", { question_id: questionId, correct }));
}

export async function studyMarkMastered(pointId: string, mastered: boolean): Promise<AnyObj> {
  return flatten(await call("study_mark_mastered", { point_id: pointId, mastered }));
}

export async function studyMarkWrongMastered(questionId: string, mastered: boolean): Promise<AnyObj> {
  return flatten(await call("study_mark_wrong_mastered", { question_id: questionId, mastered }));
}

export async function studyCardReview(cardId: string, remembered: boolean): Promise<AnyObj> {
  return flatten(await call("study_card_review", { card_id: cardId, remembered }));
}

export async function studyUpdateSettings(payload: AnyObj): Promise<AnyObj> {
  return flatten(await call("study_update_settings", { patch: payload }));
}

export async function studyAddSnapshot(payload: AnyObj): Promise<AnyObj> {
  return flatten(await call("study_add_snapshot", { payload }));
}

export async function studyAddToWrongbook(questionId: string): Promise<AnyObj> {
  return flatten(await call("study_add_to_wrongbook", { question_id: questionId }));
}

/* ---------------- 数苑 shuyuan_* ---------------- */

export interface ShuyuanBoot {
  ok: boolean;
  demo: boolean;
  hasToken: boolean;
  auth: AnyObj;
  courses: AnyObj[];
  templates: ShuyuanTemplate[];
  papers: AnyObj[];
  savedUser: string;
  dataDir: string;
  error?: string;
}

export function normalizeShuyuanBoot(raw: any): ShuyuanBoot {
  const r = flatten(raw);
  const auth = r.auth && typeof r.auth === "object" ? r.auth : { ok: false, error: "还没有登录" };
  return {
    ok: r.ok !== false,
    demo: !!r.demo,
    hasToken: !!r.hasToken,
    auth,
    courses: Array.isArray(r.courses) ? r.courses : [],
    templates: Array.isArray(r.templates) ? r.templates : [],
    papers: Array.isArray(r.papers) ? r.papers : [],
    savedUser: String(r.savedUser ?? r.saved_user ?? ""),
    dataDir: String(r.dataDir ?? r.data_dir ?? "")
  };
}

export async function shuyuanBootstrap(): Promise<ShuyuanBoot> {
  return normalizeShuyuanBoot(await call("shuyuan_bootstrap", {}));
}

export async function shuyuanLogin(userName: string, password: string, remember: boolean): Promise<AnyObj> {
  return shy("shuyuan_login", { user_name: userName, password, remember });
}

export async function shuyuanLogout(clearSaved: boolean): Promise<AnyObj> {
  return shy("shuyuan_logout", { clear_saved: clearSaved });
}

export async function shuyuanSetToken(token: string): Promise<AnyObj> {
  return shy("shuyuan_set_token", { token });
}

export async function shuyuanImportHarText(text: string): Promise<AnyObj> {
  return shy("shuyuan_import_har_text", { text });
}

export async function shuyuanImportHarPath(path: string): Promise<AnyObj> {
  return shy("shuyuan_import_har_path", { path });
}

/** 兼容后端参数 on 与旧约定 enabled。 */
export async function shuyuanSetDemo(enabled: boolean): Promise<AnyObj> {
  try {
    return await shy("shuyuan_set_demo", { on: enabled });
  } catch (e) {
    const msg = errorText(e);
    if (/enabled|missing required key.*on|invalid args/i.test(msg)) {
      return shy("shuyuan_set_demo", { enabled });
    }
    throw e;
  }
}

export async function shuyuanAuthInfo(): Promise<AnyObj> {
  return flatten(await call("shuyuan_auth_info", {}));
}

export async function shuyuanCourses(): Promise<AnyObj[]> {
  const r = await shy("shuyuan_courses");
  return Array.isArray(r.courses) ? r.courses : [];
}

export async function shuyuanTemplates(): Promise<ShuyuanTemplate[]> {
  const r = await shy("shuyuan_templates");
  return Array.isArray(r.templates) ? r.templates : [];
}

export async function shuyuanCreateTemplate(payload: AnyObj): Promise<ShuyuanTemplate> {
  const r = await shy("shuyuan_create_template", { payload });
  return (r.template || r) as ShuyuanTemplate;
}

export async function shuyuanUpdateTemplate(templateId: string, payload: AnyObj): Promise<ShuyuanTemplate> {
  const r = await shy("shuyuan_update_template", { template_id: templateId, payload });
  return (r.template || r) as ShuyuanTemplate;
}

export async function shuyuanDeleteTemplate(templateId: string): Promise<void> {
  await shy("shuyuan_delete_template", { template_id: templateId });
}

export async function shuyuanDuplicateTemplate(templateId: string): Promise<ShuyuanTemplate> {
  const r = await shy("shuyuan_duplicate_template", { template_id: templateId });
  return (r.template || r) as ShuyuanTemplate;
}

export async function shuyuanPoints(courseId: string | number): Promise<AnyObj[]> {
  const r = await shy("shuyuan_points", { course_id: courseId });
  return Array.isArray(r.points) ? r.points : [];
}

export async function shuyuanTypes(courseId: string | number, knowledgeId: string | number): Promise<AnyObj[]> {
  const r = await shy("shuyuan_types", { course_id: courseId, knowledge_id: knowledgeId });
  return Array.isArray(r.types) ? r.types : [];
}

export async function shuyuanPapers(): Promise<AnyObj[]> {
  const r = await shy("shuyuan_papers");
  return Array.isArray(r.papers) ? r.papers : [];
}

export async function shuyuanPaper(logId: string): Promise<ShuyuanPaper> {
  const r = await shy("shuyuan_paper", { log_id: logId });
  return (r.paper || r) as ShuyuanPaper;
}

export async function shuyuanBuildPaper(courseId: string | number, templateId: string): Promise<ShuyuanPaper> {
  const r = await shy("shuyuan_build_paper", { course_id: courseId, template_id: templateId });
  return (r.paper || r) as ShuyuanPaper;
}

export async function shuyuanSaveDraft(logId: string, answers: Record<string, string>): Promise<AnyObj> {
  return shy("shuyuan_save_draft", { log_id: logId, answers });
}

export async function shuyuanSubmitPaper(logId: string, answers: Record<string, string>): Promise<{ paper: ShuyuanPaper; demo?: boolean; message?: string }> {
  const r = await shy("shuyuan_submit_paper", { log_id: logId, answers });
  return { paper: (r.paper || r) as ShuyuanPaper, demo: r.demo, message: r.message };
}

export async function shuyuanAddImage(logId: string, idx: number, name: string, mime: string, rawBase64: string): Promise<AnyObj> {
  const r = await shy("shuyuan_add_image", { log_id: logId, idx, name, mime, data: rawBase64 });
  return (r.image || r) as AnyObj;
}

export async function shuyuanRemoveImage(logId: string, imageId: string): Promise<void> {
  await shy("shuyuan_remove_image", { log_id: logId, image_id: imageId });
}

export async function shuyuanImageData(logId: string, imageId: string): Promise<string> {
  const r = await shy("shuyuan_image_data", { log_id: logId, image_id: imageId });
  return dataUrlFromImageData(r);
}

export async function shuyuanRecords(courseId: string | number): Promise<AnyObj[]> {
  const r = await shy("shuyuan_records", { course_id: courseId });
  return Array.isArray(r.records) ? r.records : [];
}

export async function shuyuanRecordDetail(courseId: string | number, logId: string): Promise<AnyObj> {
  return shy("shuyuan_record_detail", { course_id: courseId, log_id: logId });
}

/* ---------------- 应用通用 app_* / sync_* / update_* ---------------- */

export async function appInfo(): Promise<AppInfo> {
  const r = flatten(await call("app_info", {}));
  return {
    ...r,
    version: String(r.version || r.appVersion || r.versionName || "2.0.1"),
    platform: String(r.platform || r.os || r.target || ""),
    dataDir: String(r.dataDir || r.data_dir || r.dataPath || "")
  };
}

export async function appMigrationInfo(): Promise<AnyObj> {
  return flatten(await call("app_migration_info", {}));
}

export async function appImportLegacyShuyuan(path: string): Promise<AnyObj> {
  return flatten(await call("app_import_legacy_shuyuan", { path }));
}

export function normalizeSyncConfig(raw: any): SyncConfig {
  const c = raw && typeof raw === "object" ? raw : {};
  return {
    url: String(c.url || ""),
    username: String(c.username || ""),
    remote_path: String(c.remote_path || "/FinalReview/"),
    auto_sync: c.auto_sync !== false,
    has_password: !!c.has_password,
    password: ""
  };
}

export async function syncGetConfig(): Promise<SyncBundle> {
  const r = flatten(await call("sync_get_config", {}));
  return {
    config: normalizeSyncConfig(r.config || r),
    status: r.status && typeof r.status === "object" ? r.status : {}
  };
}

export async function syncSaveConfig(config: SyncConfig): Promise<AnyObj> {
  const payload: AnyObj = {
    url: config.url, username: config.username, password: config.password || "",
    remote_path: config.remote_path, auto_sync: !!config.auto_sync
  };
  try {
    return flatten(await call("sync_save_config", { config: payload }));
  } catch (e) {
    const msg = errorText(e);
    if (/missing required key.*config|invalid args.*config/i.test(msg)) {
      return flatten(await call("sync_save_config", payload));
    }
    throw e;
  }
}

export async function syncNow(): Promise<AnyObj> {
  return flatten(await call("sync_now", {}));
}

export async function syncStatus(): Promise<AnyObj> {
  return flatten(await call("sync_status", {}));
}

export async function updateCheck(): Promise<AnyObj> {
  return flatten(await call("update_check", {}));
}

export async function updateDownload(url: string, fileName: string, sha256?: string): Promise<AnyObj> {
  const args: AnyObj = { url, file_name: fileName };
  if (sha256) args.sha256 = sha256;
  return flatten(await call("update_download", args));
}

export async function openExternal(url: string): Promise<void> {
  await call("open_external", { url });
}

export async function openUpdateInstaller(path: string): Promise<void> {
  await call("open_update_installer", { path });
}

export async function dataExportBackup(): Promise<AnyObj> {
  return flatten(await call("data_export_backup", {}));
}

export async function dataImportBackup(path: string): Promise<AnyObj> {
  return flatten(await call("data_import_backup", { path }));
}

/* ---------------- 课程作业 assignments ---------------- */

export async function assignmentBootstrap(): Promise<AnyObj> {
  return flatten(await call("assignment_bootstrap", {}));
}

export async function assignmentParseLocal(path: string): Promise<AnyObj> {
  return flatten(await call("assignment_parse_local", { path }));
}

export async function assignmentParseUpload(fileName: string, dataBase64: string): Promise<AnyObj> {
  return flatten(await call("assignment_parse_upload", { file_name: fileName, data_base64: dataBase64 }));
}

export async function assignmentParseText(text: string, title = ""): Promise<AnyObj> {
  return flatten(await call("assignment_parse_text", { text, title }));
}

export async function assignmentFetchOnline(payload: {
  platform: string; cookie: string; url: string; course_id: string; host: string;
}): Promise<AnyObj> {
  return flatten(await call("assignment_fetch_online", payload));
}

export async function onlineLoginPassword(platform: string, username: string, password: string): Promise<AnyObj> {
  return flatten(await call("online_login_password", { platform, username, password }));
}

export async function onlineQrcodeStart(platform: string): Promise<AnyObj> {
  return flatten(await call("online_qrcode_start", { platform }));
}

export async function onlineQrcodePoll(platform: string, token: string): Promise<AnyObj> {
  return flatten(await call("online_qrcode_poll", { platform, token }));
}

export async function onlineLoginCookie(platform: string, cookie: string, host: string): Promise<AnyObj> {
  return flatten(await call("online_login_cookie", { platform, cookie, host }));
}

export async function assignmentSave(draft: AnyObj): Promise<AnyObj> {
  return flatten(await call("assignment_save", { draft }));
}

export async function assignmentDelete(id: string): Promise<AnyObj> {
  return flatten(await call("assignment_delete", { id }));
}

export async function assignmentAnswer(id: string, questionId: string, answer: unknown): Promise<AnyObj> {
  return flatten(await call("assignment_answer", { id, question_id: questionId, answer }));
}

export async function assignmentSelf(id: string, questionId: string, correct: boolean): Promise<AnyObj> {
  return flatten(await call("assignment_self", { id, question_id: questionId, correct }));
}

export async function assignmentReset(id: string, questionId?: string): Promise<AnyObj> {
  return flatten(await call("assignment_reset", { id, question_id: questionId || null }));
}
