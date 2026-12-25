import { S, go } from "../state";
import { icon, esc } from "../ui";
import {
  blankRule, flattenTypes, formatWhen, knowledgeLabel, resultItems, isRightReview, normCmp,
  sumRules, templateScore, templateTotal
} from "../domain";
import {
  MATH_SNIPPETS, previewAnswerHtml, renderRichText
} from "../math";
import { demoRibbon, pageHead, shuyuanTabs } from "./shell";
import type { AnyObj, ShuyuanPaper, ShuyuanTemplate, ShuyuanTemplateItem } from "../types";

function authOk(): boolean {
  return !!S.shuyuan.boot?.auth?.ok;
}

function courses(): AnyObj[] {
  return S.shuyuan.boot?.courses || [];
}

function courseLabel(c: any): string {
  return String(c?.courseName || c?.name || c?.courseTitle || ("课程 " + (c?.courseId ?? c?.id ?? "")));
}

function courseIdOf(c: any): string | number {
  return c?.courseId ?? c?.id ?? "";
}

function activeCourse(): AnyObj | null {
  const cs = courses();
  if (!cs.length) return null;
  const found = cs.find((c) => String(courseIdOf(c)) === String(S.shuyuan.courseId));
  return found || cs[0];
}

function courseOptions(selected: string | number | undefined, withAll = false): string {
  const cs = courses();
  return (withAll ? `<option value="__all__" ${selected === "__all__" ? "selected" : ""}>全部课程</option>` : "") +
    cs.map((c) => `<option value="${esc(courseIdOf(c))}" ${String(courseIdOf(c)) === String(selected) ? "selected" : ""}>${esc(courseLabel(c))}</option>`).join("");
}

function loginPrompt(title: string, desc: string): string {
  return `<section class="card prompt-card">
    <div class="prompt-mark">${icon("shuyuan", 30)}</div>
    <h2>${esc(title)}</h2>
    <p>${esc(desc)}</p>
    <div class="btn-row">
      <a class="btn btn-primary" href="#/shuyuan/login">${icon("login", 17)} 登录数苑</a>
      <button type="button" class="btn btn-ghost" data-act="shy-demo-start">${icon("sparkles", 17)} 离线演示体验</button>
    </div>
    <small class="prompt-foot">离线演示使用虚构数据，不会读取真实账号信息，也不会联网。</small>
  </section>`;
}

/* ---------------- 组卷首页 ---------------- */

function paperRow(p: AnyObj, draftStyle = false): string {
  const submitted = p.status === "submitted";
  const logId = String(p.logId ?? "");
  return `<div class="paper-row card">
    <span class="paper-row-ico ${submitted ? "is-done" : "is-draft"}">${icon(submitted ? "checkCircle" : "edit", 19)}</span>
    <div class="paper-row-main">
      <b>${esc(p.templateName || "未命名模板")}</b>
      <small>#${esc(logId)} · ${esc(formatWhen(p.createdAt))} ${draftStyle || !p.createdAt ? "" : "· " + esc(p.questionCount ?? "—") + " 题 · " + esc(p.totalScore ?? "—") + " 分"}</small>
    </div>
    <span class="chip ${submitted ? "chip-green" : "chip-amber"}">${submitted ? "已提交" : "草稿"}</span>
    ${draftStyle ? `<span class="paper-row-meta">${esc(p.questionCount ?? "—")} 题 · ${esc(p.totalScore ?? "—")} 分</span>` : ""}
    <a class="btn btn-ghost btn-sm" href="#/shuyuan/paper/${encodeURIComponent(logId)}">${submitted ? "看解析" : "继续做"} ${icon("arrowRight", 15)}</a>
  </div>`;
}

function templateCard(t: ShuyuanTemplate): string {
  const items = t.items || [];
  const qn = templateTotal(t);
  const score = templateScore(t);
  const chips = items.slice(0, 4).map((it) =>
    `<span class="chip">${esc(it.knowledgeName || ("知识点 " + it.knowledgeId))} · ${esc(it.titleTypeName || "题型")} · ${esc(it.levelName || "难度")} × ${esc(it.questionNum)}</span>`
  ).join("");
  const more = items.length > 4 ? `<span class="chip">+${items.length - 4}</span>` : "";
  return `<article class="tcard card">
    <div class="tcard-head">
      <span class="tcard-ico">${icon("grid", 19)}</span>
      <div class="tcard-copy">
        <h3>${esc(t.name)}</h3>
        <p class="t-note">${esc(t.note || "暂无备注")}</p>
      </div>
    </div>
    <div class="chips">${chips || '<span class="chip">还没有规则</span>'}${more}</div>
    <div class="tcard-meta">
      <span><b>${qn}</b> 题 · ${items.length} 条规则</span>
      <span>满分 <b>${score}</b></span>
      ${t.courseName ? `<span class="tcard-course">${esc(t.courseName)}</span>` : ""}
    </div>
    <div class="tcard-foot">
      <button type="button" class="btn btn-primary btn-sm" data-act="build-template" data-id="${esc(t.id)}" ${S.shuyuan.busy === "build:" + t.id ? "disabled" : ""}>${S.shuyuan.busy === "build:" + t.id ? "组卷中…" : "用它组卷"} ${S.shuyuan.busy === "build:" + t.id ? "" : icon("arrowRight", 15)}</button>
      <div class="tcard-links">
        <button type="button" class="text-btn" data-act="edit-template" data-id="${esc(t.id)}">${icon("edit", 14)} 编辑</button>
        <button type="button" class="text-btn" data-act="duplicate-template" data-id="${esc(t.id)}">${icon("copy", 14)} 复制</button>
        <button type="button" class="text-btn is-danger" data-act="delete-template" data-id="${esc(t.id)}">${icon("trash", 14)} 删除</button>
      </div>
    </div>
    <div class="tcard-last">${t.lastUsedAt ? `上次使用 ${esc(formatWhen(t.lastUsedAt))}` : "还没有用来组过卷"}</div>
  </article>`;
}

function buildView(): string {
  const sh = S.shuyuan;
  const boot = sh.boot;
  if (!boot) {
    return sh.loading || !sh.error
      ? `<div class="page-skeleton"><div class="skeleton sk-hero"></div><div class="skeleton sk-list"></div></div>`
      : `<section class="error-state card"><div class="error-mark">${icon("alert", 28)}</div><h2>数苑数据暂时没读出来</h2><p>${esc(sh.error)}</p><button type="button" class="btn btn-primary" data-act="shy-refresh">${icon("refresh", 17)} 重试</button></section>`;
  }
  if (!authOk()) {
    return loginPrompt("登录数苑，开始按模板组卷", "挑一个自己的考点模板，知识点、题型、难度和题数都由你决定；离线演示也能完整走一遍组卷、作答、提交和复盘。") +
      (sh.error ? `<div class="alert alert-warn">${icon("alert", 17)} ${esc(sh.error)}</div>` : "");
  }
  const cs = courses();
  if (cs.length && !cs.some((c) => String(courseIdOf(c)) === String(sh.courseId))) {
    S.shuyuan.courseId = courseIdOf(cs[0]);
  }
  const cid = S.shuyuan.courseId;
  const allTemplates = boot.templates || [];
  const templates = allTemplates.filter((t) => String(t.courseId) === String(cid));
  const drafts = sh.papers.filter((p) => p.status !== "submitted");
  const recentSubmitted = sh.papers.filter((p) => p.status === "submitted").slice(0, 3);
  return `<div class="build-view">
    <section class="build-hero card">
      <div class="build-hero-orbit"></div>
      <div class="build-hero-copy">
        <p class="eyebrow">SHUYUAN · SELF TRAINING</p>
        <h2>按考点模板，组一份自己的卷。</h2>
        <p>选中课程和模板，数苑会按规则抽题生成新卷；答题过程自动存草稿，交卷后逐题对照解析。</p>
        <div class="build-meta">
          <span>${icon("grid", 15)} <b>${allTemplates.length}</b> 个模板</span>
          <span>${icon("clock", 15)} <b>${sh.papers.length}</b> 份答卷</span>
          <span>${icon("sheet", 15)} <b>${templates.length}</b> 个当前课程模板</span>
        </div>
      </div>
      <div class="build-hero-actions">
        ${cs.length ? `<label class="select-wrap"><span>${icon("book", 15)} 当前课程</span><select class="select" data-shy-course aria-label="选择课程">${courseOptions(cid)}</select></label>` : ""}
        <button type="button" class="btn btn-primary" data-act="new-template">${icon("plus", 17)} 新建考点模板</button>
      </div>
    </section>
    ${drafts.length ? `<section class="block">
      <div class="section-head"><div><p class="eyebrow">CONTINUE</p><h2>继续作答</h2></div><span class="card-note">${drafts.length} 份草稿</span></div>
      <div class="paper-rows">${drafts.slice(0, 3).map((p) => paperRow(p, true)).join("")}</div>
    </section>` : ""}
    <section class="block">
      <div class="section-head">
        <div><p class="eyebrow">TEMPLATES</p><h2>${esc(courseLabel(activeCourse()) || "当前课程")} · 模板组卷</h2></div>
        <span class="card-note">选一个模板，一键生成新卷</span>
      </div>
      ${templates.length
        ? `<div class="tcard-grid">${templates.map(templateCard).join("")}</div>`
        : `<div class="empty-state card">
            <div class="empty-mark">${icon("grid", 30)}</div>
            <h3>这个课程还没有考点模板</h3>
            <p>${allTemplates.length ? "你还有其他课程的模板，可以切换上方课程；也可以为当前课程新建一个。" : "把常练的知识点、题型、难度和题数存成模板，下次一键组卷。"}</p>
            <div class="btn-row"><button type="button" class="btn btn-primary btn-sm" data-act="new-template">${icon("plus", 16)} 新建考点模板</button>${allTemplates.length ? `<a class="btn btn-ghost btn-sm" href="#/shuyuan/templates">查看全部模板</a>` : ""}</div>
          </div>`}
    </section>
    ${recentSubmitted.length ? `<section class="block">
      <div class="section-head"><div><p class="eyebrow">RECENT</p><h2>最近提交</h2></div><a class="text-link" href="#/shuyuan/records">全部记录 ${icon("arrowRight", 14)}</a></div>
      <div class="paper-rows">${recentSubmitted.map((p) => paperRow(p)).join("")}</div>
    </section>` : ""}
  </div>`;
}

/* ---------------- 模板列表 ---------------- */

function templatesView(): string {
  const boot = S.shuyuan.boot;
  const ts = boot?.templates || [];
  const canUse = authOk();
  return `<div class="templates-view">
    <div class="section-head">
      <div><p class="eyebrow">TEMPLATES</p><h2>我的考点模板</h2><p class="lead-sm">知识点 × 题型 × 难度 × 题数 × 分值，配一次反复用。模板保存在本机。</p></div>
      <button type="button" class="btn btn-primary" data-act="new-template" ${canUse ? "" : "disabled"}>${icon("plus", 17)} 新建考点模板</button>
    </div>
    ${!canUse ? `<div class="alert alert-info">${icon("info", 17)} 登录数苑或开启离线演示后，就能新建模板并一键组卷。<a class="link-btn" href="#/shuyuan/login">去登录</a></div>` : ""}
    ${boot?.error ? `<div class="alert alert-warn">${icon("alert", 17)} ${esc(boot.error)}</div>` : ""}
    ${ts.length
      ? `<div class="tcard-grid">${ts.map(templateCard).join("")}</div>`
      : `<div class="empty-state card">
          <div class="empty-mark">${icon("copy", 30)}</div>
          <h3>还没有考点模板</h3>
          <p>${canUse ? "先想一想期末常考、自己常错的知识点，把它们组合成第一张模板。" : "登录数苑或开启离线演示后，就可以开始编辑模板。"}</p>
          ${canUse ? `<button type="button" class="btn btn-primary btn-sm" data-act="new-template">${icon("plus", 16)} 新建第一个模板</button>` : `<a class="btn btn-primary btn-sm" href="#/shuyuan/login">去登录 / 体验演示</a>`}
        </div>`}
    <p class="foot-note">${icon("info", 14)} 删除只影响本机保存的模板，不会改动数苑上的训练记录。</p>
  </div>`;
}

/* ---------------- 模板编辑器 ---------------- */

function ruleRow(it: ShuyuanTemplateItem, i: number, courseId: string | number): string {
  const cacheKey = `${courseId}:${it.knowledgeId}`;
  const combos = it.knowledgeId ? flattenTypes(S.shuyuan.types[cacheKey] || []) : [];
  const curKey = it.knowledgeId && it.titleTypeId ? `${it.titleTypeId}:${it.levelId}` : "";
  return `<div class="rule-row" data-i="${i}">
    <span class="rule-n">${String(i + 1).padStart(2, "0")}</span>
    <div class="rule-field k">
      <label class="m-label">知识点</label>
      <input class="input" data-ef="k" data-i="${i}" list="knowledge-list" value="${esc(it.knowledgeId ? knowledgeLabel(it) : "")}" placeholder="搜索 / 选择知识点" autocomplete="off" aria-label="知识点">
      <small class="k-label">${it.knowledgeId ? "已选知识点 #" + esc(it.knowledgeId) : "输入关键字，从下拉里选择"}</small>
    </div>
    <div class="rule-field type">
      <label class="m-label">题型 · 难度</label>
      <select class="input" data-ef="type" data-i="${i}" ${it.knowledgeId ? "" : "disabled"} aria-label="题型与难度">
        <option value="">${it.knowledgeId ? (combos.length ? "选择题型与难度" : "暂无可用题型") : "先选知识点"}</option>
        ${combos.map((c) => `<option value="${esc(c.key)}" ${c.key === curKey ? "selected" : ""}>${esc(c.titleTypeName)} · ${esc(c.levelName)}${c.totalNum != null ? "（" + esc(c.totalNum) + " 题）" : ""}</option>`).join("")}
      </select>
    </div>
    <div class="rule-field qnum">
      <label class="m-label">题数</label>
      <input class="input num" type="number" min="1" max="200" data-ef="qnum" data-i="${i}" value="${esc(it.questionNum || 1)}" aria-label="题数">
    </div>
    <div class="rule-field score">
      <label class="m-label">每题分</label>
      <input class="input num" type="number" min="1" max="100" data-ef="score" data-i="${i}" value="${esc(it.score || 1)}" aria-label="每题分值">
    </div>
    <button type="button" class="icon-btn rule-del" data-act="remove-rule" data-i="${i}" aria-label="删除第 ${i + 1} 条规则" title="删除这一条">${icon("trash", 17)}</button>
  </div>`;
}

function editorView(): string {
  const sh = S.shuyuan;
  const back = `<a class="btn btn-ghost btn-sm" href="#/shuyuan/templates">${icon("arrowLeft", 16)} 回模板列表</a>`;
  if (sh.editorLoading || !sh.editor) {
    return `<div class="editor-page">
      ${pageHead({ eyebrow: "考点模板", title: sh.editor?.id ? "编辑考点模板" : "新建考点模板", desc: "正在准备知识点目录…", actions: back })}
      <div class="page-skeleton"><div class="skeleton sk-list"></div><div class="skeleton sk-list"></div></div>
    </div>`;
  }
  const e = sh.editor;
  const cs = courses();
  const sum = sumRules(e.items as ShuyuanTemplateItem[]);
  const dl = `<datalist id="knowledge-list">${sh.points.map((p) => `<option value="${esc(knowledgeLabel(p))}"></option>`).join("")}</datalist>`;
  const rows = e.items.length
    ? e.items.map((it, i) => ruleRow(it as ShuyuanTemplateItem, i, e.courseId)).join("")
    : `<div class="rule-empty">还没有规则，点下面的按钮加一条考点规则。</div>`;
  return `<div class="editor-page">
    ${pageHead({
      eyebrow: e.id ? "EDIT TEMPLATE" : "NEW TEMPLATE",
      title: e.id ? "调整这张考点模板。" : "做一张自己的考点模板。",
      desc: "挑好知识点、题型、难度和题数，保存后就能随时一键组卷。",
      actions: back
    })}
    ${dl}
    <div class="editor-basic-grid">
      <section class="card editor-basic">
        <div class="field">
          <label for="tpl-name">模板名称 <em>*</em></label>
          <input id="tpl-name" class="input" data-editor-field="name" maxlength="60" value="${esc(e.name || "")}" placeholder="例如：不定积分 · 期末冲刺" autocomplete="off">
        </div>
        <div class="field">
          <label for="tpl-note">备注</label>
          <textarea id="tpl-note" class="input" data-editor-field="note" maxlength="300" placeholder="想练什么、什么时候用（可不填）">${esc(e.note || "")}</textarea>
        </div>
        <div class="field">
          <label for="tpl-course">适用课程</label>
          <select id="tpl-course" class="input" data-editor-course>${courseOptions(e.courseId)}</select>
          <p class="helper">换课程会重新加载知识点目录，并重置当前规则。</p>
        </div>
      </section>
      <aside class="card guide-card">
        <div class="guide-head"><div><p class="eyebrow">HOW IT WORKS</p><h3>一条规则 = 一次抽题</h3></div><span class="g-num">?</span></div>
        <ol class="guide-steps">
          <li><b>01</b><span>选<b>知识点</b>，如「不定积分」</span></li>
          <li><b>02</b><span>选题型和难度，如填空题 · 易</span></li>
          <li><b>03</b><span>填题数和每题分值</span></li>
        </ol>
        <p>保存后模板会一直留在本机，组卷时系统按这些规则去数苑抽题。</p>
      </aside>
    </div>
    <section class="rules card">
      <div class="rules-head"><div><p class="eyebrow">RULES</p><h2>考点规则</h2></div><span class="sum" id="rule-summary">共 ${e.items.length} 条 · ${sum.q} 题 · 满分 ${sum.s}</span></div>
      <div class="rules-table">
        <div class="rule-headrow"><span></span><span>知识点</span><span>题型 · 难度</span><span>题数</span><span>每题分</span><span></span></div>
        <div class="rule-rows">${rows}</div>
      </div>
      <button type="button" class="add-row" data-act="add-rule" ${e.items.length >= 120 ? "disabled" : ""}>${icon("plus", 17)} 加一条考点规则</button>
    </section>
    <div class="editor-foot card">
      <span class="e-msg">${icon("info", 15)} ${e.id ? "保存后会覆盖原来的模板内容。" : "模板保存在本机，下次打开还在。"}</span>
      <div class="btn-row">
        <a class="btn btn-ghost" href="#/shuyuan/templates">取消</a>
        <button type="button" class="btn btn-ghost" data-act="save-template">${icon("save", 16)} 保存模板</button>
        <button type="button" class="btn btn-primary" data-act="save-template-build">${icon("edit", 16)} 保存并去组卷 ${icon("arrowRight", 15)}</button>
      </div>
    </div>
  </div>`;
}

/* ---------------- 作答 / 解析 ---------------- */

function answerOf(q: AnyObj): string {
  return S.shuyuan.answers[String(q.idx)] == null ? "" : String(S.shuyuan.answers[String(q.idx)]);
}

function imgsOfPaper(paper: ShuyuanPaper, idx: number | string): AnyObj[] {
  const arr = paper.images?.[String(idx)];
  return Array.isArray(arr) ? arr : [];
}

function imageSrc(logId: string, im: AnyObj): string {
  if (typeof im?.data_url === "string" && /^data:image\//i.test(im.data_url)) return im.data_url;
  if (typeof im?.dataUrl === "string" && /^data:image\//i.test(im.dataUrl)) return im.dataUrl;
  const id = String(im?.id ?? "");
  if (!id) return "";
  return S.shuyuan.imageCache[`${logId}:${id}`] || "";
}

function imageThumbs(imgs: AnyObj[], removable: boolean, qa: number | string, logId: string): string {
  return `<div class="thumb-grid">${imgs.map((im, i) => {
    const src = imageSrc(logId, im);
    const id = String(im.id ?? "");
    const name = im.name || `作答图片 ${i + 1}`;
    return `<figure class="thumb">
      ${src
        ? `<button type="button" class="thumb-view" data-act="view-image" data-log="${esc(logId)}" data-id="${esc(id)}" aria-label="查看作答图片：${esc(name)}"><img src="${esc(src)}" alt="${esc(name)}" loading="lazy"></button>`
        : `<span class="thumb-missing">${icon("image", 20)}<small>暂不可见</small></span>`}
      ${removable ? `<button type="button" class="thumb-del" data-act="del-image" data-qa="${esc(qa)}" data-id="${esc(id)}" aria-label="移除图片：${esc(name)}" title="移除这张图片">${icon("x", 15)}</button>` : ""}
    </figure>`;
  }).join("")}</div>`;
}

function optionImageGood(q: AnyObj, logId: string, idx: number): AnyObj[] {
  const own = Array.isArray(q.images) ? q.images : [];
  if (own.length) return own;
  return imgsOfPaper(S.shuyuan.paper || ({} as ShuyuanPaper), idx);
}

function qImageHtml(q: AnyObj, idx: number, logId: string): string {
  const paper = S.shuyuan.paper || ({} as ShuyuanPaper);
  const imgs = imgsOfPaper(paper, idx);
  return `<div class="ans-media">
    <div class="ans-media-head">
      <span class="ans-media-title">${icon("image", 16)} 作答图片 <small>每题最多 6 张 · 仅存本机，交卷后对照解析</small></span>
      <label class="upload-btn ${imgs.length >= 6 ? "is-disabled" : ""}">${imgs.length ? `继续添加 ${imgs.length}/6` : "添加作答图片"}<input type="file" class="ans-file" data-qa="${idx}" accept="image/*" capture="environment" multiple ${imgs.length >= 6 ? "disabled" : ""}></label>
    </div>
    ${imgs.length ? imageThumbs(imgs, true, idx, logId) : `<p class="media-empty">${icon("image", 15)} 可以拍下手写过程或草稿照片，每题最多 6 张、单张不超过 8 MB。</p>`}
  </div>`;
}

function qOptionsHtml(q: AnyObj, logId: string): string {
  const a = answerOf(q);
  const paper = S.shuyuan.paper || ({} as ShuyuanPaper);
  const imgs = imgsOfPaper(paper, Number(q.idx));
  const stemImgs = q.stemImages || q.imagesStem || [];
  return `${(q.stemImages || []).length ? imageThumbs(q.stemImages, false, q.idx, logId) : ""}
    <div class="options">${(q.options || []).map((o: AnyObj) => `<label class="option ${a === o.key ? "is-checked" : ""}">
      <input type="radio" name="q-${esc(q.idx)}" value="${esc(o.key)}" data-qa="${esc(q.idx)}" ${a === o.key ? "checked" : ""}>
      <span class="okey">${esc(o.key)}</span><span class="otext rich">${renderRichText(o.text)}</span>
    </label>`).join("")}</div>
    <div class="ans-media ans-media-compact">
      <div class="ans-media-head"><span class="ans-media-title">${icon("image", 16)} 作答图片 <small>主观点可以在图片里补充过程</small></span><label class="upload-btn ${imgs.length >= 6 ? "is-disabled" : ""}">${imgs.length ? `继续添加 ${imgs.length}/6` : "添加图片"}<input type="file" class="ans-file" data-qa="${esc(q.idx)}" accept="image/*" capture="environment" multiple ${imgs.length >= 6 ? "disabled" : ""}></label></div>
      ${imgs.length ? imageThumbs(imgs, true, q.idx, logId) : ""}
    </div>`;
}

function mathToolsHtml(qa: number | string): string {
  return `<div class="math-tools" aria-label="数学公式工具"><span class="math-tools-label">${icon("sigma", 16)} 公式</span>${MATH_SNIPPETS.map((s) => `<button type="button" class="math-tool" data-math-insert="${esc(s.insert)}" data-qa="${esc(qa)}" title="插入${esc(s.label)}">${esc(s.label)}</button>`).join("")}</div>`;
}

function qTextHtml(q: AnyObj, logId: string): string {
  const a = answerOf(q);
  const long = String(q.typeName || "").includes("解答") || Number(q.score || 1) >= 5;
  const ph = long
    ? "写下答案或解题过程，公式用 $…$ 包起来，例如 $\\int_0^1 x^2\\,dx$"
    : "在这里写答案，公式用 $…$ 包起来…";
  const preview = previewAnswerHtml(a);
  return `<div class="qtxt-wrap">
    ${mathToolsHtml(q.idx)}
    <textarea class="ans-input paper-answer-input ${long ? "" : "is-short"}" data-qa="${esc(q.idx)}" rows="${long ? 4 : 2}" placeholder="${esc(ph)}">${esc(a)}</textarea>
    <div class="ans-preview" data-preview="${esc(q.idx)}" ${preview.show ? "" : "hidden"}>${preview.html}</div>
    ${qImageHtml(q, Number(q.idx), logId)}
  </div>`;
}

function qCardHtml(q: AnyObj, logId: string): string {
  return `<article class="qcard card paper-qcard" id="paper-q-${esc(q.idx)}">
    <div class="q-meta">
      <span class="qnum">${esc(q.number ?? (Number(q.idx) + 1))}</span>
      <span class="chip chip-blue">${esc(q.typeName || (q.type === "single" ? "单选题" : "作答题"))}</span>
      <span class="q-score">${esc(q.score ?? 1)} 分</span>
      <span class="q-answered" id="qb-${esc(q.idx)}">${isPaperAnswered(q) ? "已作答" : ""}</span>
    </div>
    <div class="rich q-stem">${renderRichText(q.stem)}</div>
    ${q.type === "single" ? qOptionsHtml(q, logId) : qTextHtml(q, logId)}
  </article>`;
}

function isPaperAnswered(q: AnyObj): boolean {
  return answerOf(q).trim() !== "";
}

function paperAnsweredCount(paper: ShuyuanPaper): number {
  return (paper.questions || []).filter((q) => isPaperAnswered(q)).length;
}

function reviewImgs(q: AnyObj, idx: number, logId: string): AnyObj[] {
  if (Array.isArray(q.images) && q.images.length) return q.images;
  const paper = S.shuyuan.paper;
  if (paper) return imgsOfPaper(paper, idx);
  return [];
}

function qReviewHtml(q: AnyObj, idx: number, logId: string): string {
  const imgs = reviewImgs(q, idx, logId);
  const ur = q.userAnswer ? String(q.userAnswer) : (imgs.length ? "见下方作答图片" : "（未作答）");
  const hasRef = !!normCmp(q.answer);
  const ok = isRightReview(q);
  const ua = normCmp(q.userAnswer);
  const aa = normCmp(q.answer);
  const opts = (q.type === "single" && Array.isArray(q.options) && q.options.length) ? `<div class="options review-options">${q.options.map((o: AnyObj) => {
    const k = normCmp(o.key);
    const cls = ["option"];
    if (aa && k === aa) cls.push("is-correct");
    if (ua && k === ua) cls.push("is-picked");
    if (ua && k === ua && aa && k !== aa) cls.push("is-wrong");
    return `<div class="${cls.join(" ")}"><span class="okey">${esc(o.key)}</span><span class="otext rich">${renderRichText(o.text)}</span></div>`;
  }).join("")}</div>` : "";
  const qid = snapshotWrongId(q, idx, logId);
  const added = !!S.shuyuan.addedSnapshots[qid];
  return `<article class="qcard card review-qcard" id="review-q-${esc(idx)}">
    <div class="q-meta">
      <span class="qnum">${esc(q.number ?? (idx + 1))}</span>
      <span class="chip chip-blue">${esc(q.typeName || (q.type === "single" ? "单选题" : "作答题"))}</span>
      <span class="q-score">${esc(q.score ?? 1)} 分${q.got != null ? ` · 得分 ${esc(q.got)}` : ""}</span>
      ${hasRef ? `<span class="chip ${ok ? "chip-green" : "chip-red"}">${ok ? "答对" : "待订正"}</span>` : ""}
    </div>
    <div class="rich q-stem">${renderRichText(q.stem)}</div>
    ${opts}
    <div class="ans-box">
      <div class="ans-cell ${hasRef ? (ok ? "is-right" : "is-wrong") : ""}"><small>你的作答</small><div class="rich">${renderRichText(ur)}</div></div>
      <div class="ans-cell"><small>参考答案</small><div class="rich">${renderRichText(q.answer || "—")}</div></div>
    </div>
    ${imgs.length ? `<div class="ans-media review-media"><div class="ans-media-head"><span class="ans-media-title">${icon("image", 16)} 作答图片 <small>本机留存 · 对照参考答案自查</small></span></div>${imageThumbs(imgs, false, "", logId)}</div>` : ""}
    <div class="analysis ${q.analysis ? "" : "is-empty"}"><small>解析</small><div class="rich">${q.analysis ? renderRichText(q.analysis) : "这道题暂无解析"}</div></div>
    <div class="review-add-row">
      <span class="helper">${icon("wrong", 15)} 把这道题收进期末错题本，之后可按间隔重练。</span>
      <button type="button" class="btn btn-ghost btn-sm ${added ? "is-added" : ""}" data-act="add-snapshot-wrong" data-qid="${esc(qid)}" data-log="${esc(logId)}" data-idx="${idx}" ${added ? "disabled" : ""}>${icon(added ? "checkCircle" : "plus", 15)} ${added ? "已加入错题本" : "加入错题本"}</button>
    </div>
  </article>`;
}

function snapshotWrongId(q: AnyObj, idx: number, logId: string): string {
  const key = String(q.titleInforId || q.id || q.idx || idx);
  return `sy-${logId}-${key}`;
}

function reviewList(items: AnyObj[], logId: string): string {
  if (!items.length) return `<div class="empty-state card"><div class="empty-mark">${icon("book", 28)}</div><h3>暂时拿不到题目详情</h3><p>作答记录可能还没同步完成，稍后重新打开试试。</p></div>`;
  return `<div class="qlist">${items.map((q, i) => qReviewHtml(q, i, logId)).join("")}</div>`;
}

function paperHead(paper: ShuyuanPaper, submitted: boolean): string {
  return `<header class="page-head paper-head">
    <div class="page-head-copy">
      <p class="eyebrow">数苑 · 试卷 #${esc(paper.logId)}</p>
      <h1>${esc(paper.templateName || "自组答卷")}</h1>
      <div class="paper-meta">
        <span>${icon("calendar", 14)} ${esc(formatWhen(paper.createdAt))}</span>
        <span>${icon("quiz", 14)} ${esc(paper.questionCount ?? (paper.questions || []).length)} 题</span>
        <span>${icon("target", 14)} 满分 ${esc(paper.totalScore ?? "—")}</span>
        <span class="chip ${submitted ? "chip-green" : "chip-amber"}">${submitted ? "已提交" : "草稿"}</span>
      </div>
    </div>
    <div class="page-actions">
      <a class="btn btn-ghost btn-sm" href="#/shuyuan/build">${icon("arrowLeft", 16)} ${submitted ? "回组卷" : "再组一份"}</a>
      ${submitted ? `<a class="btn btn-ghost btn-sm" href="#/shuyuan/records">训练记录</a>` : ""}
    </div>
  </header>`;
}

function paperDraftView(paper: ShuyuanPaper, logId: string): string {
  const qs = paper.questions || [];
  const c = paperAnsweredCount(paper);
  const preview = (value: string) => {
    const p = previewAnswerHtml(value);
    return { ...p, value };
  };
  void preview;
  const qHtml = qs.map((q) => qCardHtml(q, logId)).join("");
  return `<div class="paper-page">
    ${paperHead(paper, false)}
    ${paper.demoNote ? `<div class="alert alert-info">${icon("info", 17)} ${esc(paper.demoNote)}</div>` : ""}
    <div class="paper-note">
      <span class="paper-note-ico">${icon("info", 18)}</span>
      <span><b>答题说明</b> 单选题直接点选项；填空、解答题在框内作答，公式用 $…$ 包住，也可以点公式按钮在光标处插入。改动会自动保存草稿，作答图片仅存本机。</span>
    </div>
    <div class="paper-shell">
      <div class="qlist">${qHtml || `<div class="empty-state card"><div class="empty-mark">${icon("quiz", 28)}</div><h3>这份试卷暂时没有题目</h3><p>回到组卷页重新生成一份试试。</p></div>`}</div>
    </div>
    ${qs.length ? `<div class="paper-actionbar card" id="paper-actionbar">
      <div class="paper-action-left">
        <span class="p-progress">已答 <b id="answered-count">${c}</b> / ${qs.length}</span>
        <span class="autosave-note" id="autosave-note">${esc(S.shuyuan.draftStatus || "改动会自动保存为草稿")}</span>
      </div>
      <div class="p-actions">
        <button type="button" class="btn btn-ghost btn-sm" data-act="save-draft" ${S.shuyuan.paperBusy ? "disabled" : ""}>${icon("save", 15)} 保存草稿</button>
        <button type="button" class="btn btn-primary" data-act="submit-paper" ${S.shuyuan.paperBusy ? "disabled" : ""}>${S.shuyuan.paperBusy ? "提交中…" : `提交答卷 ${icon("arrowRight", 16)}`}</button>
      </div>
    </div>` : ""}
  </div>`;
}

function paperResultView(paper: ShuyuanPaper, logId: string): string {
  const items = resultItems(paper);
  if (!items) {
    return `<div class="paper-page">
      ${paperHead(paper, true)}
      <div class="empty-state card"><div class="empty-mark">${icon("checkCircle", 30)}</div><h3>这份答卷已提交</h3><p>暂时还没有拿到逐题解析，可能仍在同步。稍后重试，或到训练记录里查看。</p><div class="btn-row"><button type="button" class="btn btn-primary btn-sm" data-act="retry-paper" data-id="${esc(logId)}">${icon("refresh", 16)} 刷新解析</button><a class="btn btn-ghost btn-sm" href="#/shuyuan/records">去训练记录</a></div></div>
    </div>`;
  }
  const correct = items.filter(isRightReview).length;
  const total = items.length;
  const hasGot = items.some((r) => r && r.got != null && !isNaN(Number(r.got)));
  const gotSum = items.reduce((n, r) => n + (Number(r?.got) || 0), 0);
  return `<div class="paper-page">
    ${paperHead(paper, true)}
    <div class="result-banner card">
      <div class="rb-num">${correct}<small>/${total}</small></div>
      <div class="rb-copy">
        <b>对照参考答案，把解析也看一遍。</b>
        <span>按你的作答与参考答案自动对照；${paper.demo ? "这是离线演示结果，" : ""}原始得分以数苑记录为准。</span>
      </div>
      ${hasGot ? `<span class="chip chip-blue rb-got">本题卷得分 ${gotSum} / ${esc(paper.totalScore ?? "—")}</span>` : ""}
    </div>
    ${paper.submitMessage ? `<div class="alert alert-info">${icon("info", 17)} ${esc(paper.submitMessage)}</div>` : ""}
    ${paper.demoNote ? `<div class="alert alert-info">${icon("info", 17)} ${esc(paper.demoNote)}</div>` : ""}
    <div class="paper-shell">${reviewList(items, logId)}</div>
    <div class="paper-result-foot"><a class="btn btn-primary" href="#/shuyuan/build">${icon("plus", 16)} 再组一份卷</a><a class="btn btn-ghost" href="#/shuyuan/records">看全部记录</a></div>
  </div>`;
}

function paperPage(): string {
  const sh = S.shuyuan;
  const paper = sh.paper;
  const routeId = S.route.id;
  if (sh.paperLoading || !paper || (routeId && String(paper.logId) !== routeId)) {
    if (sh.paperError && !sh.paperLoading) {
      return `<div class="paper-page">
        ${pageHead({ eyebrow: "数苑 · 试卷", title: "这份试卷暂时打不开", desc: esc(sh.paperError), actions: `<a class="btn btn-ghost btn-sm" href="#/shuyuan/build">${icon("arrowLeft", 16)} 回组卷</a><button type="button" class="btn btn-primary btn-sm" data-act="retry-paper" data-id="${esc(routeId)}">${icon("refresh", 16)} 重试</button>` })}
      </div>`;
    }
    return `<div class="paper-page">
      ${pageHead({ eyebrow: "数苑 · 试卷", title: "正在打开试卷…", actions: `<a class="btn btn-ghost btn-sm" href="#/shuyuan/build">${icon("arrowLeft", 16)} 回组卷</a>` })}
      <div class="page-skeleton"><div class="skeleton sk-list"></div><div class="skeleton sk-list"></div></div>
    </div>`;
  }
  const logId = String(paper.logId);
  return paper.status === "submitted" ? paperResultView(paper, logId) : paperDraftView(paper, logId);
}

/* ---------------- 训练记录 ---------------- */

function recordsView(): string {
  const sh = S.shuyuan;
  if (!authOk()) return loginPrompt("登录数苑，查看训练记录", "提交过的自主训练卷会汇总在这里，可以逐题回看作答、参考答案和解析。");
  const cs = courses();
  if (cs.length && !cs.some((c) => String(courseIdOf(c)) === String(sh.recordsCourseId))) {
    S.shuyuan.recordsCourseId = courseIdOf(cs[0]);
  }
  let body = "";
  if (sh.recordsLoading && !sh.records.length) {
    body = `<div class="wrong-skeleton">${Array.from({ length: 3 }, () => '<div class="skeleton sk-wrong"></div>').join("")}</div>`;
  } else if (sh.recordsError) {
    body = `<div class="alert alert-error">${icon("alert", 18)} <span>读取训练记录失败：${esc(sh.recordsError)}</span><button type="button" class="btn btn-ghost btn-sm" data-act="refresh-records">${icon("refresh", 15)} 重试</button></div>`;
  } else if (!sh.records.length) {
    body = `<div class="empty-state card"><div class="empty-mark">${icon("clock", 30)}</div><h3>还没有训练记录</h3><p>去组卷页选一个模板组卷，提交后这里就会有记录和逐题解析。</p><a class="btn btn-primary btn-sm" href="#/shuyuan/build">${icon("edit", 16)} 去组卷</a></div>`;
  } else {
    body = `<div class="rec-list">${sh.records.map((r) => {
      const logId = String(r.logId ?? "");
      const detailCount = Array.isArray(r.titleDetail) ? r.titleDetail.length : (r.questionCount ?? r.titleCount ?? 0);
      const when = r.createdAt || r.createTime || r.submitTime || r.examTime || "";
      return `<div class="rec-card card">
        <span class="rec-ico">${icon("sheet", 22)}</span>
        <div class="rec-main">
          <b>${esc(r.recordTitle || r.title || ("训练记录 #" + logId))}</b>
          <small>#${esc(logId)} · ${esc(detailCount || "—")} 题${when ? " · " + esc(formatWhen(when)) : ""}</small>
        </div>
        <button type="button" class="btn btn-ghost btn-sm" data-act="open-record" data-log="${esc(logId)}" data-course="${esc(r.courseId ?? sh.recordsCourseId)}">看详情 ${icon("arrowRight", 15)}</button>
      </div>`;
    }).join("")}</div>`;
  }
  return `<div class="records-view">
    <div class="section-head">
      <div><p class="eyebrow">RECORDS</p><h2>训练记录</h2><p class="lead-sm">做过的卷子都在这里。点开可回看做答、参考答案和解析。</p></div>
      <div class="head-controls">
        ${cs.length ? `<select class="select select-sm" data-records-course aria-label="记录所属课程">${courseOptions(sh.recordsCourseId)}</select>` : ""}
        <button type="button" class="btn btn-ghost btn-sm" data-act="refresh-records" ${sh.recordsLoading ? "disabled" : ""}>${icon("refresh", 15)} ${sh.recordsLoading ? "读取中…" : "刷新"}</button>
      </div>
    </div>
    ${body}
    <p class="foot-note">${icon("info", 14)} 共 ${sh.records.length} 条记录，来自数苑「自主训练」只读接口。</p>
  </div>`;
}

function recordPage(): string {
  const sh = S.shuyuan;
  const rv = sh.recordView;
  const routeId = S.route.id;
  if (sh.recordLoading || !rv || (routeId && String(rv.logId || rv.record?.logId || "") !== routeId)) {
    if (sh.recordError && !sh.recordLoading) {
      return `<div class="record-page">
        ${pageHead({ eyebrow: "数苑 · 训练记录", title: "这条记录暂时打不开", desc: esc(sh.recordError), actions: `<a class="btn btn-ghost btn-sm" href="#/shuyuan/records">${icon("arrowLeft", 16)} 回记录</a><button type="button" class="btn btn-primary btn-sm" data-act="retry-record" data-id="${esc(routeId)}">${icon("refresh", 16)} 重试</button>` })}
      </div>`;
    }
    return `<div class="record-page">
      ${pageHead({ eyebrow: "数苑 · 训练记录", title: "正在打开记录…", actions: `<a class="btn btn-ghost btn-sm" href="#/shuyuan/records">${icon("arrowLeft", 16)} 回记录</a>` })}
      <div class="page-skeleton"><div class="skeleton sk-list"></div><div class="skeleton sk-list"></div></div>
    </div>`;
  }
  const rec = rv.record || {};
  const items = Array.isArray(rv.items) ? rv.items : [];
  const logId = String(rv.logId || rec.logId || routeId);
  return `<div class="record-page">
    ${pageHead({ eyebrow: `数苑 · 训练记录 #${logId}`, title: rec.recordTitle || rec.title || ("记录 #" + logId), desc: `共 ${items.length} 题。下面是这次训练的作答、参考答案与解析。`, actions: `<a class="btn btn-ghost btn-sm" href="#/shuyuan/records">${icon("arrowLeft", 16)} 回记录</a>` })}
    <div class="paper-shell">${reviewList(items, logId)}</div>
  </div>`;
}

/* ---------------- 数苑设置 ---------------- */

function loginFormHtml(prefix: "login" | "set"): string {
  const saved = S.shuyuan.boot?.savedUser || "";
  const id = (s: string) => (prefix === "login" ? `login-${s}` : `set-login-${s}`);
  return `<form class="login-form ${prefix === "set" ? "is-compact" : ""}" id="${prefix === "login" ? "login-form" : "set-login-form"}" autocomplete="on">
    <div class="field">
      <label for="${id("user")}">学号</label>
      <div class="input-icon-wrap">${icon("profile", 18)}<input id="${id("user")}" name="username" type="text" autocomplete="username" placeholder="输入数苑学号" value="${esc(saved)}" required></div>
    </div>
    <div class="field">
      <label for="${id("password")}">密码</label>
      <div class="input-icon-wrap">${icon("lock", 18)}<input id="${id("password")}" name="password" type="password" autocomplete="current-password" placeholder="输入数苑校园密码" required></div>
    </div>
    <label class="check-line"><input id="${id("remember")}" type="checkbox" checked><span>在本机加密记住账号密码</span></label>
    <div class="form-error" id="${prefix === "login" ? "login-error" : "set-login-error"}" role="alert" hidden></div>
    <button class="btn btn-primary btn-lg login-submit" type="submit">${prefix === "login" ? `登录数苑 ${icon("arrowRight", 17)}` : "登录账号"}</button>
  </form>`;
}

function loginPage(): string {
  const boot = S.shuyuan.boot;
  const connected = authOk() && !boot?.demo;
  const demo = !!boot?.demo;
  let right = "";
  if (connected) {
    const user = boot?.auth?.user || {};
    right = `<div class="login-panel">
      <p class="eyebrow">ALREADY SIGNED IN</p>
      <h1>已经连接数苑。</h1>
      <p class="lead">当前账号 <b>${esc(user.userName || boot?.savedUser || "同学")}</b>，可以直接去组卷或查看训练记录。</p>
      <div class="btn-stack">
        <a class="btn btn-primary btn-lg" href="#/shuyuan/build">进入组卷 ${icon("arrowRight", 17)}</a>
        <a class="btn btn-ghost btn-lg" href="#/shuyuan/settings">账号与登录设置</a>
      </div>
    </div>`;
  } else if (demo) {
    right = `<div class="login-panel">
      <p class="eyebrow">OFFLINE DEMO</p>
      <h1>离线演示已开启。</h1>
      <p class="lead">正在使用虚构演示数据体验完整流程，不会读取真实账号信息，也不会联网。可以继续组卷，或到设置里切换成真实账号。</p>
      <div class="btn-stack">
        <a class="btn btn-primary btn-lg" href="#/shuyuan/build">继续体验组卷 ${icon("arrowRight", 17)}</a>
        <a class="btn btn-ghost btn-lg" href="#/shuyuan/settings">切换演示 / 真实账号</a>
      </div>
    </div>`;
  } else {
    right = `<div class="login-panel">
      <p class="eyebrow">学号登录 · SIGN IN</p>
      <h1>欢迎回来。</h1>
      <p class="lead">用数苑校园的学号和密码登录。登录失效时，如果已加密保存凭证，会自动续登。</p>
      ${loginFormHtml("login")}
      <div class="login-or"><span>或者，不登录先体验</span></div>
      <button type="button" class="btn btn-ghost btn-lg demo-start-btn" data-act="shy-demo-start">${icon("sparkles", 18)} 离线演示 · 免登录体验</button>
      <div class="login-alt">
        <a class="link-btn" href="#/shuyuan/settings">用 Token / HAR 登录</a>
        <span>离线演示使用虚构数据，不会访问数苑服务器</span>
      </div>
    </div>`;
  }
  return `<div class="login-page">
    <div class="login-card-wrap card">
      <section class="login-brand-panel">
        <div class="login-brand-top">
          <span class="login-brand-mark">${icon("shuyuan", 24)}</span>
          <div><p class="login-brand-eyebrow">数苑校园 · 自主训练</p><h2>把常练的考点，<br>留成自己的模板。</h2></div>
        </div>
        <div class="login-points">
          <div><b>01</b><span>学号密码直接登录，不用每周抓一次 HAR。</span></div>
          <div><b>02</b><span>账号密码用本机密钥加密，只留在这台设备。</span></div>
          <div><b>03</b><span>数学公式本地渲染，不联网、不加载外部字体。</span></div>
        </div>
        <div class="login-brand-art">
          <div class="art-card"><span>知识点</span><b>×</b><span>题型</span><b>×</b><span>难度</span></div>
          <div class="art-line"></div>
          <p>选好规则，一键组卷；做完的卷子自动留下草稿与记录。</p>
        </div>
        <div class="login-brand-foot">${icon("lock", 14)} 本地保存 · 离线演示随时可用</div>
      </section>
      ${right}
    </div>
  </div>`;
}

function settingsView(): string {
  const sh = S.shuyuan;
  const boot = sh.boot;
  const auth = boot?.auth || {};
  const demo = !!boot?.demo;
  const loggedIn = !!auth.ok && !demo;
  const savedUser = boot?.savedUser || "";
  let status = "";
  if (demo) {
    status = `<div class="auth-line"><span class="chip chip-amber">${icon("sparkles", 13)} 离线演示</span><b>正在使用虚构演示数据</b></div>
      <p class="desc">不会向数苑发真实请求，组卷、作答、提交与记录都可以完整体验。要使用自己的账号，可在下方登录或导入 Token / HAR。</p>`;
  } else if (auth.ok) {
    const u = auth.user || {};
    const ai = auth.appInfo || {};
    const jwt = auth.jwt || {};
    status = `<div class="auth-line"><span class="chip chip-green">${icon("checkCircle", 13)} 已连接</span><b>${esc(u.userName || "同学")}</b></div>
      <dl class="kv">
        <dt>学校</dt><dd>${esc(ai.school || ai.schoolName || "—")}</dd>
        <dt>班级</dt><dd>${esc(u.className || "—")}${u.college ? " · " + esc(u.college) : ""}</dd>
        <dt>学号</dt><dd>${esc(u.userId || u.userName || "—")}</dd>
        <dt>学期</dt><dd>${esc(ai.currTermId || ai.termId || "—")}</dd>
        <dt>凭证到期</dt><dd>${esc(jwt.expiresAt || "—")}${jwt.daysLeft != null ? `（还剩 ${esc(jwt.daysLeft)} 天）` : ""}</dd>
      </dl>`;
  } else {
    status = `<div class="auth-line"><span class="chip chip-red">${icon("alert", 13)} 未登录</span><b>${esc(auth.error || "请用学号密码登录")}</b></div>`;
  }
  const account = loggedIn
    ? `<section class="card set-card">
        <div class="set-head"><span class="set-ico">${icon("profile", 20)}</span><h2>账号登录</h2></div>
        <p class="desc">当前账号 <b>${esc(savedUser || auth.user?.userName || "")}</b>。${savedUser ? "账号和密码已用本机密钥加密保存，token 失效时会尝试自动续登。" : "本次登录没有在本机保存密码，token 失效后需要重新登录。"}</p>
        <div class="btn-row">
          <button type="button" class="btn btn-ghost btn-sm" data-act="shy-logout" data-clear="0">${icon("logout", 16)} 退出登录</button>
          ${savedUser ? `<button type="button" class="btn btn-ghost btn-sm is-danger-text" data-act="shy-logout" data-clear="1">退出并清除本机凭证</button>` : ""}
        </div>
      </section>`
    : `<section class="card set-card">
        <div class="set-head"><span class="set-ico">${icon("login", 20)}</span><h2>${demo ? "登录真实账号" : "学号密码登录"}</h2></div>
        <p class="desc">${demo ? "登录真实账号后会关闭离线演示；这里使用数苑校园学号和密码。" : "不用每周再抓 HAR。登录后账号密码可以加密保存在本机，只有这台设备能解开。"}</p>
        ${loginFormHtml("set")}
        <div class="btn-row set-login-alt"><button type="button" class="btn btn-ghost btn-sm" data-act="shy-demo-start">${icon("sparkles", 15)} 离线演示体验</button></div>
      </section>`;
  const dataDir = demo ? "离线演示中不显示本机目录" : (boot?.dataDir || S.app.info?.dataDir || "由应用管理的数据目录");
  return `<div class="settings-grid">
    <div class="settings-col">
      <section class="card set-card">
        <div class="set-head"><span class="set-ico">${icon("shuyuan", 20)}</span><h2>登录状态</h2></div>
        ${status}
        <div class="btn-row set-status-actions">
          <button type="button" class="btn btn-ghost btn-sm" data-act="shy-recheck">${icon("refresh", 15)} 重新检测</button>
          <a class="btn btn-ghost btn-sm" href="#/shuyuan/login">打开登录页</a>
        </div>
      </section>
      ${account}
      <details class="card set-card advanced-auth">
        <summary><span class="set-ico">${icon("key", 20)}</span><span><b>高级：用 Token / HAR 登录</b><small>兼容旧方式，导入后会替换当前登录</small></span>${icon("chevronDown", 18, "summary-chev")}</summary>
        <div class="advanced-body">
          <p class="desc">Token 是浏览器请求 <b>Authorization</b> 头里的 JWT，通常约 7 天有效。HAR 只在本机读取，不会上传到别处。</p>
          <div class="field">
            <label for="token-input">粘贴 Token</label>
            <textarea id="token-input" class="input mono-input" rows="3" placeholder="eyJ0eXAiOiJKV1Qi..."></textarea>
            <div class="btn-row"><button type="button" class="btn btn-primary btn-sm" data-act="shy-token-save">${icon("key", 15)} 验证并保存 Token</button></div>
          </div>
          <div class="field">
            <label for="har-file">选择 ProxyPin / 浏览器导出的 .har 文件</label>
            <div class="file-row">
              <label class="file-pick">${icon("upload", 16)} 选择 HAR 文件<input id="har-file" type="file" accept=".har,.json,application/json"></label>
              <span class="helper">仅在本机读取 Authorization 头</span>
            </div>
          </div>
          <div class="field">
            <label for="har-path-input">或者输入 HAR 文件路径</label>
            <div class="path-row"><input id="har-path-input" class="input" type="text" placeholder="例如 D:\\capture\\shuyuan.har" autocomplete="off"><button type="button" class="btn btn-ghost btn-sm" data-act="shy-har-path-save">从路径导入</button></div>
          </div>
          <div class="form-error" id="advanced-error" role="alert" hidden></div>
        </div>
      </details>
      <section class="card set-card">
        <div class="set-head"><span class="set-ico">${icon("folder", 20)}</span><h2>数据放在哪里</h2></div>
        <p class="desc">模板、每份答卷和作答图片都保存在这台设备的本机数据目录；删除应用前建议先到「我的」导出备份。</p>
        <dl class="kv"><dt>数苑数据目录</dt><dd><code class="code">${esc(dataDir)}</code></dd></dl>
      </section>
    </div>
    <aside class="settings-col">
      <section class="card set-card demo-card">
        <div class="set-head"><span class="set-ico is-amber">${icon("sparkles", 20)}</span><h2>离线演示</h2></div>
        <p class="desc">没有登录凭证或网络不稳定时，用虚构演示数据体验完整流程：模板、组卷、作答、交卷与记录都能用，不读取真实账号信息。</p>
        <div class="demo-switch-row">
          <label class="switch"><input id="demo-check" type="checkbox" ${demo ? "checked" : ""}><span></span></label>
          <div><b>${demo ? "已开启 · 正在用虚构演示数据" : "关着 · 使用真实账号接口"}</b><small>${demo ? "不会向数苑发送真实请求" : "打开即可免登录体验"}</small></div>
        </div>
        <p class="helper">切换到演示不会动你的真实记录；关掉演示后，如果 token 仍然有效就会继续用真实数据。</p>
      </section>
      <section class="card set-card">
        <div class="set-head"><span class="set-ico">${icon("info", 20)}</span><h2>小提示</h2></div>
        <ul class="tip-list">
          <li>模板最多 120 条规则，每条的题数范围 1–200、每题分值 1–100。</li>
          <li>作答时改动会自动存草稿，也可以手动点「保存草稿」。</li>
          <li>提交答卷前会再确认一次；提交后可在「记录」里回看逐题解析。</li>
          <li>每题最多 6 张作答图片，超过 8 MB 时会先在本地压缩。</li>
        </ul>
      </section>
    </aside>
  </div>`;
}

/* ---------------- 组装 ---------------- */

export function renderShuyuan(sub: string, _id: string): string {
  if (sub === "login") return loginPage();
  if (sub === "editor") return editorView();
  if (sub === "paper") return paperPage();
  if (sub === "record") return recordPage();
  const active = ["build", "records", "templates", "settings"].includes(sub) ? sub : "build";
  const head = pageHead({
    eyebrow: "SHUYUAN · 自主训练",
    title: "数苑 · 把常练的考点留成模板。",
    desc: "按自己的考点模板组卷，在线作答或离线演示，交卷后逐题对照解析，记录留在本机。",
    actions: `<button type="button" class="btn btn-ghost btn-sm" data-act="shy-refresh" ${S.shuyuan.loading ? "disabled" : ""}>${icon("refresh", 16)} ${S.shuyuan.loading ? "刷新中…" : "刷新状态"}</button>`
  });
  let body = "";
  if (active === "build") body = buildView();
  else if (active === "records") body = recordsView();
  else if (active === "templates") body = templatesView();
  else body = settingsView();
  return `<div class="shuyuan-page">
    ${head}
    <div class="shuyuan-nav-row">${shuyuanTabs(active)}${S.shuyuan.boot?.demo ? `<span class="chip chip-amber">${icon("sparkles", 13)} 离线演示</span>` : ""}</div>
    ${demoRibbon()}
    ${body}
  </div>`;
}
