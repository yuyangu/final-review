import { S, currentSubjectId } from "../state";
import { icon, esc } from "../ui";
import {
  TYPE_NAMES, allFormulas, allPoints, bankCounts, chapterOf, chaptersOf, chaptersWithQuestions,
  examCountdown, examDateOf, normCmp, questionsOf, questionById, subjectStat, typeNameOf
} from "../domain";
import { MATH_SNIPPETS, previewAnswerHtml, renderFormulaBody, renderRichText } from "../math";
import { finalsTabs, pageHead, subjectStrip } from "./shell";
import type { AnyObj, Question, QuizSession } from "../types";

function typeTag(type: string): string {
  return TYPE_NAMES[type] || "题目";
}

function chapterName(q: Question): string {
  return chapterOf(S.study!.bank, q.ch || q.chapterId || "")?.name || "";
}

function correctAnswerText(q: Question | undefined): string {
  if (!q) return "—";
  if (q.type === "choice" && Array.isArray(q.opts) && typeof q.ans === "number") {
    const i = Math.max(0, Math.min(q.opts.length - 1, q.ans));
    return `${String.fromCharCode(65 + i)}. ${q.opts[i] ?? ""}`;
  }
  return String(q.ansText ?? q.answer ?? q.ans ?? "—");
}

/* ---------------- 速查 ---------------- */

function lookupView(): string {
  const st = S.study;
  if (!st) return "";
  const bank = st.bank;
  const sid = currentSubjectId();
  const chapters = chaptersOf(bank, sid);
  const mastered = new Set(st.state.masteredPoints || []);
  const remembered = new Set(st.state.rememberedCards || []);
  const points = allPoints(bank, sid);
  const formulas = allFormulas(bank, sid);
  const pointsDone = points.filter((p) => mastered.has(p.id)).length;
  const formulasDone = formulas.filter((f) => remembered.has(f.id)).length;
  const pct = points.length ? Math.round(pointsDone * 100 / points.length) : 0;
  if (S.ui.lookupSubject !== sid || S.ui.lookupChapterId === null) {
    S.ui.lookupSubject = sid;
    S.ui.lookupChapterId = chapters[0]?.id || "";
  }
  const expandedId = S.ui.lookupChapterId;
  const chapterHtml = chapters.map((ch, ci) => {
    const open = expandedId === ch.id;
    const cp = ch.points || [];
    const cf = ch.formulas || [];
    const cm = cp.filter((p) => mastered.has(p.id)).length;
    const pointsHtml = cp.length ? cp.map((p) => {
      const on = mastered.has(p.id);
      return `<div class="point-item ${on ? "is-mastered" : ""}">
        <div class="point-copy">
          <h4>${esc(p.title)}</h4>
          <div class="rich point-body">${renderRichText(p.body)}</div>
        </div>
        <button type="button" class="master-check ${on ? "is-on" : ""}" data-act="toggle-point" data-id="${esc(p.id)}" aria-pressed="${on}" aria-label="${on ? "取消掌握" : "标记掌握"}：${esc(p.title)}" title="${on ? "已掌握，点击取消" : "标记为已掌握"}">${on ? icon("check", 18) : ""}</button>
      </div>`;
    }).join("") : `<div class="empty-inline">本章暂无知识点</div>`;
    const formulasHtml = cf.length ? `<div class="formula-grid">${cf.map((f) => {
      const on = remembered.has(f.id);
      return `<div class="formula-card ${on ? "is-remembered" : ""}">
        <div class="formula-head">
          <b>${esc(f.name)}</b>
          <button type="button" class="mini-toggle ${on ? "is-on" : ""}" data-act="remember-formula" data-id="${esc(f.id)}" aria-pressed="${on}">
            ${icon(on ? "check" : "plus", 14)} ${on ? "已记住" : "记住"}
          </button>
        </div>
        <div class="rich formula-body">${renderFormulaBody(f.body)}</div>
      </div>`;
    }).join("")}</div>` : `<div class="empty-inline">本章暂无公式卡</div>`;
    return `<article class="chapter-card card ${open ? "is-open" : ""}">
      <button type="button" class="chapter-head" data-act="toggle-chapter" data-id="${esc(ch.id)}" aria-expanded="${open}">
        <span class="chapter-index">${String(ci + 1).padStart(2, "0")}</span>
        <span class="chapter-title"><b>${esc(ch.name)}</b><small>${cp.length} 个知识点 · ${cf.length} 张公式卡</small></span>
        <span class="chapter-progress"><b>${cm}/${cp.length}</b><small>知识点已掌握</small></span>
        <span class="chapter-chevron">${icon("chevronDown", 20)}</span>
      </button>
      ${open ? `<div class="chapter-body">
        <div class="chapter-block">
          <div class="section-mini"><span>${icon("book", 17)} 知识点</span><small>点右侧圆勾标记掌握</small></div>
          <div class="point-list">${pointsHtml}</div>
        </div>
        <div class="chapter-block">
          <div class="section-mini"><span>${icon("sparkles", 17)} 公式与结论</span><small>公式卡可顺手标记记住</small></div>
          ${formulasHtml}
        </div>
      </div>` : ""}
    </article>`;
  }).join("");
  return `<div class="lookup-view">
    <section class="lookup-summary card">
      <div class="lookup-summary-main">
        <span class="summary-ico">${icon("lookup", 22)}</span>
        <div><b>${esc(chapters.length)} 章 · ${esc(points.length)} 个知识点 · ${esc(formulas.length)} 张公式卡</b><small>已掌握 ${pointsDone} 个知识点，记住 ${formulasDone} 张公式卡</small></div>
      </div>
      <div class="lookup-summary-bar"><div class="bar"><i style="width:${pct}%"></i></div><b>${pct}%</b></div>
    </section>
    ${chapters.length ? `<div class="chapter-list">${chapterHtml}</div>` : `<div class="empty-state card"><div class="empty-mark">${icon("book", 28)}</div><h3>这科还没有章节内容</h3><p>切换其他科目，或检查题库数据是否已经导入。</p></div>`}
  </div>`;
}

/* ---------------- 刷题 ---------------- */

function chapterAcc(qids: string[]): { answered: number; correct: number; pct: number } {
  const answeredMap = S.study?.state.answered || {};
  let answered = 0;
  let correct = 0;
  for (const id of qids) {
    const a = answeredMap[id];
    if (!a) continue;
    const total = Number(a.total ?? ((Number(a.right) || 0) + (Number(a.wrong) || 0)));
    if (total > 0 || a.right != null || a.wrong != null) answered++;
    if ((Number(a.right ?? a.correct) || 0) > 0 && (Number(a.wrong) || 0) === 0) correct++;
  }
  return { answered, correct, pct: answered ? Math.round(correct * 100 / answered) : 0 };
}

function quizSetupView(): string {
  const st = S.study;
  if (!st) return "";
  const bank = st.bank;
  const sid = currentSubjectId();
  const subject = bank.subjects.find((s) => s.id === sid);
  const qs = questionsOf(bank, sid);
  const stat = chapterAcc(qs.map((q) => q.id));
  const chapters = chaptersWithQuestions(bank, sid);
  const chapterCards = chapters.map((ch) => {
    const cq = questionsOf(bank, sid, ch.id);
    const cs = chapterAcc(cq.map((q) => q.id));
    return `<article class="chapter-quiz-card card">
      <div class="cq-top">
        <span class="cq-ico">${icon("book", 19)}</span>
        <span class="chip chip-plain">${cq.length} 题</span>
      </div>
      <h3>${esc(ch.name)}</h3>
      <p>${cs.answered ? `已练 ${cs.answered} 题 · 正确率 ${cs.pct}%` : "还没练过，从这一章开始"}</p>
      <div class="bar"><i style="width:${cq.length ? Math.round(cs.answered * 100 / cq.length) : 0}%"></i></div>
      <div class="cq-foot">
        <small>${cs.answered}/${cq.length} 已练</small>
        <button type="button" class="btn btn-soft btn-sm" data-act="quiz-start" data-scope="chapter" data-chapter="${esc(ch.id)}">${icon("play", 15)} 开始练习</button>
      </div>
    </article>`;
  }).join("");
  return `<div class="quiz-setup">
    <section class="quiz-hero">
      <div class="quiz-hero-copy">
        <span class="eyebrow">${esc(subject?.name || "当前科目")} · PRACTICE</span>
        <h2>按章突破，或者整科连刷。</h2>
        <p>选择、判断、填空由系统自动判分，简答题对照参考答案自评；答错自动进入错题本。</p>
        <div class="quiz-hero-meta">
          <span>${icon("quiz", 15)} 共 ${qs.length} 题</span>
          <span>${icon("checkCircle", 15)} 已练 ${stat.answered} 题</span>
          <span>${icon("chart", 15)} 正确率 ${stat.pct}%</span>
        </div>
      </div>
      <button type="button" class="btn btn-primary btn-lg" data-act="quiz-start" data-scope="subject" ${qs.length ? "" : "disabled"}>${icon("play", 18)} 整科开始</button>
    </section>
    ${chapters.length ? `<div class="section-head"><div><p class="eyebrow">BY CHAPTER</p><h2>按章节练习</h2></div><span class="card-note">${chapters.length} 个章节</span></div><div class="chapter-quiz-grid">${chapterCards}</div>` : `<div class="empty-state card"><div class="empty-mark">${icon("quiz", 28)}</div><h3>这科还没有可练的题</h3><p>切换其他科目看看。</p></div>`}
  </div>`;
}

function questionMeta(q: Question, number: string | number): string {
  return `<div class="q-meta">
    <span class="qnum">${esc(number)}</span>
    <span class="chip chip-blue">${esc(typeTag(q.type))}</span>
    <span class="q-chapter">${esc(chapterName(q))}</span>
  </div>`;
}

function mathToolsButtonHtml(): string {
  return `<div class="math-tools" aria-label="数学公式工具">
    <span class="math-tools-label">${icon("sigma", 16)} 公式</span>
    ${MATH_SNIPPETS.map((s) => `<button type="button" class="math-tool" data-math-insert="${esc(s.insert)}" title="插入${esc(s.label)}">${esc(s.label)}</button>`).join("")}
  </div>`;
}

function quizFeedback(quiz: QuizSession, q: Question): string {
  const res = quiz.result || {};
  if ((res.needsSelf || res.needs_self || res.needsSelfReview || res.recorded === false) && res.correct == null) {
    const answer = String(res.correctAnswer ?? q.ansText ?? "—");
    const exp = String(res.explanation ?? res.analysis ?? res.exp ?? q.exp ?? "");
    return `<section class="feedback is-review">
      <div class="feedback-head"><span class="feedback-ico">${icon("edit", 22)}</span><div><b>对照参考答案，给自己评个分</b><small>自评会记入正确率和错题本</small></div></div>
      <div class="answer-box"><small>参考答案</small><div class="rich">${renderRichText(answer)}</div></div>
      ${exp ? `<div class="analysis"><small>解析</small><div class="rich">${renderRichText(exp)}</div></div>` : ""}
      <div class="self-actions">
        <button type="button" class="btn btn-success" data-act="quiz-self" data-ok="1" ${quiz.submitting ? "disabled" : ""}>${icon("check", 17)} 我答对了</button>
        <button type="button" class="btn btn-ghost" data-act="quiz-self" data-ok="0" ${quiz.submitting ? "disabled" : ""}>${icon("x", 17)} 还不会，记错题</button>
      </div>
      <p class="feedback-note">按自己的实际作答与参考答案对照即可，不用过分宽松。</p>
    </section>`;
  }
  const ok = !!res.correct;
  const ans = String(res.correctAnswer ?? correctAnswerText(q));
  const exp = String(res.explanation ?? res.analysis ?? res.exp ?? q.exp ?? "");
  const last = quiz.index + 1 >= quiz.ids.length;
  const wrongNote = !ok
    ? (res.graduated ? "连对 3 次，已从错题本毕业。" : `已收入错题本${res.due ? ` · 下次复习：${esc(String(res.due))}` : " · 连对 3 次自动毕业"}`)
    : "";
  return `<section class="feedback ${ok ? "is-correct" : "is-wrong"}">
    <div class="feedback-head">
      <span class="feedback-ico">${icon(ok ? "checkCircle" : "x", 22)}</span>
      <div><b>${ok ? "答对了" : "答错了"}</b><small>${ok ? "保持这个手感，继续下一题。" : "别急，把解析看一遍再走。"}</small></div>
      <span class="feedback-score">${ok ? "+1" : "+0"}</span>
    </div>
    <div class="answer-box ${ok ? "is-correct" : "is-wrong"}"><small>${ok ? "你的作答" : "正确答案"}</small><div class="rich">${renderRichText(ok ? (res.userAnswer || quiz.input || ans) : ans)}</div></div>
    ${exp ? `<div class="analysis"><small>解析</small><div class="rich">${renderRichText(exp)}</div></div>` : `<div class="analysis"><small>解析</small><div class="muted-text">这道题暂无解析</div></div>`}
    ${wrongNote ? `<div class="srs-note">${icon("refresh", 15)} ${esc(wrongNote)}</div>` : ""}
    <div class="feedback-actions">
      <button type="button" class="btn btn-primary" data-act="quiz-next">${last ? `查看本轮总结 ${icon("chart", 17)}` : `下一题 ${icon("arrowRight", 17)}`}</button>
    </div>
  </section>`;
}

function quizQuestionView(quiz: QuizSession): string {
  const st = S.study!;
  const q = questionById(st.bank, quiz.ids[quiz.index]);
  if (!q) {
    return `<div class="empty-state card"><div class="empty-mark">${icon("alert", 28)}</div><h3>这道题暂时找不到</h3><p>题库可能已更新，回到刷题首页重新选择吧。</p><button type="button" class="btn btn-primary" data-act="quiz-exit">回到刷题</button></div>`;
  }
  const answered = quiz.index + quiz.correct + quiz.wrong;
  const pct = quiz.ids.length ? Math.round(((quiz.index + (quiz.submitted ? 1 : 0)) * 100) / quiz.ids.length) : 0;
  const res = quiz.result || {};
  const preview = previewAnswerHtml(quiz.input);
  const submitted = quiz.submitted;
  const selfPending = !!(res.needsSelf || res.needs_self || res.needsSelfReview || res.recorded === false) && res.correct == null;
  const showInput = !submitted && q.type !== "choice" && q.type !== "tf";
  const correctLetter = q.type === "choice"
    ? String(res.correctOptionLetter ?? (typeof res.correctOption === "number" ? String.fromCharCode(65 + res.correctOption) : (typeof res.correctIndex === "number" ? String.fromCharCode(65 + res.correctIndex) : (typeof q.ans === "number" ? String.fromCharCode(65 + q.ans) : "")))).toUpperCase()
    : "";
  const correctTf = typeof res.correctOption === "boolean" ? (res.correctOption ? "对" : "错")
    : /\s*(错|错误|否|×|f)/i.test(String(res.correctAnswer ?? q.ansText ?? "").trim()) ? "错" : "对";
  let answerArea = "";
  if (q.type === "choice") {
    const letters = ["A", "B", "C", "D", "E", "F"];
    answerArea = `<div class="options" role="group" aria-label="单选选项">${(q.opts || []).map((opt, i) => {
      const key = letters[i] || String(i + 1);
      let cls = "option";
      if (quiz.input === key) cls += " is-selected";
      if (submitted) {
        if (correctLetter && key === correctLetter) cls += " is-correct";
        if (quiz.input === key && !res.correct) cls += " is-wrong";
        if (quiz.input === key && res.correct) cls += " is-correct";
      }
      return `<button type="button" class="${cls}" data-act="quiz-option" data-val="${key}" ${submitted || quiz.submitting ? "disabled" : ""}>
        <span class="okey">${key}</span><span class="otext rich">${renderRichText(opt)}</span>
      </button>`;
    }).join("")}</div>`;
  } else if (q.type === "tf") {
    answerArea = `<div class="options options-tf" role="group" aria-label="判断选项">${["对", "错"].map((key) => {
      let cls = "option";
      if (quiz.input === key) cls += " is-selected";
      if (submitted) {
        if (key === correctTf) cls += " is-correct";
        if (quiz.input === key && !res.correct) cls += " is-wrong";
      }
      return `<button type="button" class="${cls}" data-act="quiz-option" data-val="${key}" ${submitted || quiz.submitting ? "disabled" : ""}>
        <span class="okey">${key === "对" ? "√" : "×"}</span><span class="otext">${key === "对" ? "正确" : "错误"}</span>
      </button>`;
    }).join("")}</div>`;
  } else if (showInput) {
    const long = q.type === "short";
    answerArea = `<div class="qtxt-wrap">
      ${mathToolsButtonHtml()}
      <textarea class="ans-input quiz-answer-input ${long ? "" : "is-short"}" data-quiz-input rows="${long ? 5 : 2}" placeholder="${long ? "写下答案或解题过程，公式用 $…$ 包起来，例如 $\\int_0^1 x^2\\,dx$" : "在这里写答案，公式用 $…$ 包起来…"}" ${quiz.submitting ? "disabled" : ""}>${esc(quiz.input)}</textarea>
      <div class="ans-preview" id="quiz-preview" ${preview.show ? "" : "hidden"}>${preview.html}</div>
    </div>`;
  } else {
    answerArea = `<div class="own-answer"><small>你的作答</small><div class="rich">${renderRichText(quiz.input || "（未作答）")}</div></div>`;
  }
  return `<div class="quiz-shell">
    <div class="quiz-top">
      <button type="button" class="icon-btn" data-act="quiz-exit" aria-label="退出本轮刷题">${icon("arrowLeft", 20)}</button>
      <div class="quiz-top-copy"><b>${esc(quiz.label)}</b><small>第 ${quiz.index + 1} / ${quiz.ids.length} 题 · 答对 ${quiz.correct} · 答错 ${quiz.wrong}</small></div>
      <div class="quiz-top-score"><span>${icon("checkCircle", 15)} ${quiz.correct}</span><span>${icon("x", 15)} ${quiz.wrong}</span></div>
    </div>
    <div class="bar quiz-progress"><i style="width:${pct}%"></i></div>
    <article class="qcard quiz-card card">
      ${questionMeta(q, q.number ?? quiz.index + 1)}
      <div class="rich q-stem quiz-stem">${renderRichText(q.stem)}</div>
      ${answerArea}
      ${submitted ? "" : `<div class="quiz-actions">
        <p class="quiz-hint">${q.type === "choice" ? "选一个选项，再点提交。" : q.type === "tf" ? "判断正误，再点提交。" : "公式用 $…$ 包住；点上方按钮可在光标处插入。"}</p>
        <button type="button" class="btn btn-primary btn-lg" data-act="quiz-submit" ${quiz.submitting || !String(quiz.input || "").trim() ? "disabled" : ""}>${quiz.submitting ? "判分中…" : q.type === "short" ? `提交并看参考答案 ${icon("arrowRight", 17)}` : `提交答案 ${icon("arrowRight", 17)}`}</button>
      </div>`}
    </article>
    ${submitted ? quizFeedback(quiz, q) : ""}
  </div>`;
}

function quizSummaryView(quiz: QuizSession): string {
  const done = quiz.correct + quiz.wrong;
  const pct = done ? Math.round(quiz.correct * 100 / done) : 0;
  const skipped = Math.max(0, quiz.ids.length - done);
  const title = pct >= 90 ? "手感很稳，继续保持。" : pct >= 75 ? "大部分都拿下了。" : pct >= 60 ? "基础有了，再练一轮更稳。" : "先把错题吃透，再回来。";
  const subject = S.study?.bank.subjects.find((s) => s.id === quiz.subjectId);
  return `<div class="quiz-summary-wrap">
    <section class="quiz-summary card">
      <div class="summary-top"><p class="eyebrow">ROUND SUMMARY</p><h2>${esc(quiz.label)} · 本轮总结</h2></div>
      <div class="summary-main">
        <div class="score-ring" style="background:conic-gradient(var(--primary) ${pct * 3.6}deg, var(--primary-soft) 0deg)">
          <div class="score-ring-in"><b>${pct}%</b><small>正确率</small></div>
        </div>
        <div class="summary-copy">
          <h3>${title}</h3>
          <p>${done ? `共完成 ${done} 题，其中答对 ${quiz.correct} 题、答错 ${quiz.wrong} 题。${quiz.wrong > 0 ? "答错的题已经进入错题本，稍后可以按间隔重练。" : "这一轮没有新增错题。"}` : "这轮还没有完成题目，回去再练一轮吧。"}</p>
          <div class="summary-stats">
            <span class="sum-stat is-green"><b>${quiz.correct}</b><small>答对</small></span>
            <span class="sum-stat is-red"><b>${quiz.wrong}</b><small>答错</small></span>
            <span class="sum-stat"><b>${skipped}</b><small>未做</small></span>
          </div>
        </div>
      </div>
      <div class="summary-actions">
        <button type="button" class="btn btn-primary" data-act="quiz-restart">${icon("refresh", 17)} 再练一轮</button>
        ${quiz.wrong > 0 ? `<button type="button" class="btn btn-ghost" data-act="quiz-goto-wrong" data-subject="${esc(quiz.subjectId)}">${icon("wrong", 17)} 去错题本重练</button>` : ""}
        <button type="button" class="btn btn-ghost" data-act="quiz-exit">换一组题</button>
      </div>
      <p class="summary-foot">${icon("book", 14)} ${esc(subject?.name || "当前科目")} · 本轮作答已自动保存</p>
    </section>
  </div>`;
}

function quizView(): string {
  const quiz = S.ui.quiz;
  if (!quiz) return quizSetupView();
  if (quiz.phase === "summary" || quiz.finished) return quizSummaryView(quiz);
  return quizQuestionView(quiz);
}

/* ---------------- 错题本 ---------------- */

function correctAnswerFromItem(item: AnyObj): string {
  const q = item.question || {};
  const snap = item.snapshot || {};
  const raw = q.correctText ?? q.answer ?? q.correctAnswer ?? q.ansText
    ?? (typeof snap === "object" ? (snap.answer ?? snap.correctAnswer ?? snap.ansText ?? snap.answerText) : "");
  if (raw != null && String(raw).trim()) {
    if (q.type === "choice" && typeof q.ans === "number" && Array.isArray(q.opts) && raw === q.ansText) {
      return correctAnswerText(q as Question);
    }
    return String(raw);
  }
  if (q.type === "choice" && Array.isArray(q.opts) && typeof q.ans === "number" && q.opts[q.ans] != null) {
    return `${String.fromCharCode(65 + q.ans)}. ${q.opts[q.ans]}`;
  }
  if (typeof snap === "string") return "请参考原数苑记录";
  return "—";
}

function explanationFromItem(item: AnyObj): string {
  const q = item.question || {};
  const snap = item.snapshot && typeof item.snapshot === "object" ? item.snapshot : {};
  return String(q.exp ?? q.analysis ?? q.explanation ?? snap.exp ?? snap.analysis ?? snap.explanation ?? "");
}

function isSnapshotItem(item: AnyObj): boolean {
  const q = item.question || {};
  const snap = item.snapshot;
  return item.source === "snapshot" || item.source === "shuyuan" || q.source === "snapshot" || q.source === "shuyuan" ||
    !!(snap && typeof snap === "object" && (snap.source === "shuyuan" || snap.source === "snapshot"));
}

function snapshotTexts(item: AnyObj): string[] {
  if (!isSnapshotItem(item)) return [];
  const snap = item.snapshot;
  if (!snap) return [];
  if (typeof snap === "string") return [snap];
  if (typeof snap !== "object") return [];
  const out: string[] = [];
  const seen = new Set<string>();
  for (const k of ["stem", "title", "question", "text", "content", "body", "summary"]) {
    const v = snap[k];
    if (typeof v === "string" && v.trim() && !seen.has(v.trim())) { seen.add(v.trim()); out.push(v); }
  }
  return out;
}

function snapshotMeta(item: AnyObj): string {
  if (!isSnapshotItem(item)) return "";
  const snap = item.snapshot;
  if (!snap || typeof snap !== "object") return "";
  const parts: string[] = [];
  if (snap.recordTitle) parts.push(`来自记录：${snap.recordTitle}`);
  else if (snap.title && item.question?.stem && snap.title !== item.question.stem) parts.push(`来源：${snap.title}`);
  if (snap.createdAt) parts.push(String(snap.createdAt).slice(0, 16).replace("T", " "));
  return parts.join(" · ");
}

function snapshotImages(item: AnyObj): string[] {
  if (!isSnapshotItem(item)) return [];
  const snap = item.snapshot && typeof item.snapshot === "object" ? item.snapshot : {};
  const raw = Array.isArray(snap.images) ? snap.images : (Array.isArray(item.question?.images) ? item.question.images : []);
  const urls: string[] = [];
  for (const im of raw) {
    const u = typeof im === "string" ? im : (im && typeof im === "object" ? (im.data_url || im.dataUrl || im.url || "") : "");
    if (typeof u === "string" && /^data:image\//i.test(u)) urls.push(u);
  }
  return urls;
}

function wrongStemHtml(item: AnyObj): string {
  const q = item.question || {};
  const texts = snapshotTexts(item);
  const stem = String(q.stem || texts[0] || "（这道快照错题没有可显示的题干）");
  return renderRichText(stem);
}

function dueLabel(item: AnyObj): { text: string; cls: string } {
  const rec = item.record || {};
  const due = item.due ?? rec.due;
  if (rec.mastered) return { text: "已掌握", cls: "chip-green" };
  if (due === true) return { text: "已到期 · 该练了", cls: "chip-amber" };
  if (due === false) {
    const dueAt = Number(rec.dueAt ?? rec.due_at ?? 0);
    if (dueAt > Date.now()) {
      const days = Math.ceil((dueAt - Date.now()) / 86400000);
      return { text: days <= 1 ? "今天到期" : `${days} 天后到期`, cls: "chip-plain" };
    }
  }
  return { text: "待重练", cls: "chip-plain" };
}

function wrongCard(item: AnyObj): string {
  const q = item.question || {};
  const rec = item.record || {};
  const qid = String(item.questionId || item.qid || q.id || "");
  const snap = isSnapshotItem(item);
  const type = q.type || q.typeName || "";
  const typeLabel = TYPE_NAMES[type] || type || "题目";
  const subjId = item.subjectId || q.subjectId || "";
  const sub = S.study?.bank.subjects.find((s) => s.id === subjId);
  const ch = chapterOf(S.study!.bank, item.chapterId || q.ch || q.chapterId || "");
  const streak = Math.max(0, Math.min(3, Number(rec.streak ?? 0) || 0));
  const mastered = !!rec.mastered;
  const due = dueLabel(item);
  const extra = snapshotTexts(item).slice(1);
  const metaLine = snapshotMeta(item);
  const imgs = snapshotImages(item);
  return `<article class="wrong-card card ${mastered ? "is-mastered" : ""}" id="wrong-${esc(qid)}">
    <div class="wrong-top">
      <div class="wrong-chips">
        <span class="chip chip-blue">${esc(typeLabel)}</span>
        ${sub ? `<span class="chip chip-plain"><i class="chip-dot" style="background:${esc(sub.color || "#2f6fed")}"></i>${esc(sub.name)}</span>` : ""}
        ${ch ? `<span class="wrong-chapter">${esc(ch.name)}</span>` : ""}
        ${snap ? `<span class="chip chip-purple">${icon("shuyuan", 12)} 数苑快照</span>` : ""}
        ${mastered ? `<span class="chip chip-green">已掌握</span>` : `<span class="chip ${due.cls}">${esc(due.text)}</span>`}
      </div>
      <div class="streak ${streak >= 3 ? "is-full" : ""}" title="连续答对 ${streak} / 3 次自动毕业">
        <span class="streak-label">连对</span>
        <span class="streak-dots">${[0, 1, 2].map((i) => `<i class="${i < streak ? "is-on" : ""}"></i>`).join("")}</span>
        <b>${streak}/3</b>
      </div>
    </div>
    <div class="rich wrong-stem">${wrongStemHtml(item)}</div>
    ${metaLine || extra.length || imgs.length ? `<div class="snapshot-box">
      <div class="snapshot-head"><span>${icon("shuyuan", 14)} 数苑快照补充</span>${metaLine ? `<small>${esc(metaLine)}</small>` : ""}</div>
      ${extra.map((t) => `<div class="rich snapshot-text">${renderRichText(t)}</div>`).join("")}
      ${imgs.length ? `<div class="snapshot-images">${imgs.map((u, i) => `<button type="button" class="snap-img-btn" data-act="open-snapshot-image" data-src="${esc(u)}" data-name="快照图片 ${i + 1}"><img src="${esc(u)}" alt="快照图片 ${i + 1}" loading="lazy"></button>`).join("")}</div>` : ""}
    </div>` : ""}
    <div class="wrong-foot">
      <button type="button" class="btn btn-primary btn-sm" data-act="wrong-review-open" data-qid="${esc(qid)}">${icon("play", 15)} 重练这道</button>
      <button type="button" class="btn btn-ghost btn-sm" data-act="toggle-wrong-mastered" data-qid="${esc(qid)}" data-mastered="${mastered ? "1" : "0"}">${icon(mastered ? "undo" : "check", 15)} ${mastered ? "取消掌握" : "标记已掌握"}</button>
    </div>
  </article>`;
}

function wrongReviewPanel(item: AnyObj): string {
  const q = item.question || {};
  const rec = item.record || {};
  const qid = String(item.questionId || item.qid || q.id || "");
  const snap = isSnapshotItem(item);
  const answer = correctAnswerFromItem(item);
  const exp = explanationFromItem(item);
  const revealed = S.ui.wrongReviewRevealed;
  const streak = Number(rec.streak ?? 0) || 0;
  return `<section class="card wrong-review-card" id="wrong-review" data-qid="${esc(qid)}">
    <div class="review-head">
      <div class="review-title"><span class="review-ico">${icon("target", 20)}</span><div><p class="eyebrow">RETRY · 错题重练</p><h2>先独立做一遍，再核对答案。</h2></div></div>
      <button type="button" class="icon-btn" data-act="wrong-review-close" aria-label="关闭重练">${icon("x", 20)}</button>
    </div>
    <div class="review-meta">
      <span class="chip chip-blue">${esc(TYPE_NAMES[q.type] || q.type || "题目")}</span>
      ${snap ? `<span class="chip chip-purple">数苑快照</span>` : ""}
      <span class="chip chip-plain">当前连对 ${Math.min(3, streak)}/3</span>
      ${rec.mastered ? `<span class="chip chip-green">已掌握 · 可再巩固</span>` : `<span class="chip chip-amber">答对一次，下次间隔拉长</span>`}
    </div>
    <div class="rich review-stem">${wrongStemHtml(item)}</div>
    ${!revealed ? `<div class="review-cover">
      <div class="review-cover-ico">${icon("eye", 26)}</div>
      <b>答案先藏起来</b>
      <p>在草稿纸上写一写，或者把思路说出来，准备好了再翻开。</p>
      <button type="button" class="btn btn-primary" data-act="wrong-review-reveal">${icon("eye", 17)} 显示参考答案与解析</button>
    </div>` : `<div class="review-answer">
      <div class="answer-box"><small>参考答案</small><div class="rich">${renderRichText(answer)}</div></div>
      ${exp ? `<div class="analysis"><small>解析</small><div class="rich">${renderRichText(exp)}</div></div>` : ""}
      <div class="review-grade-row">
        <div><b>对照参考答案，你答对了吗？</b><small>“答对了”会增加连对次数，连对 3 次自动毕业。</small></div>
        <div class="btn-row">
          <button type="button" class="btn btn-success" data-act="wrong-review-grade" data-ok="1">${icon("check", 17)} 我答对了</button>
          <button type="button" class="btn btn-ghost" data-act="wrong-review-grade" data-ok="0">${icon("x", 17)} 还不会</button>
        </div>
      </div>
    </div>`}
  </section>`;
}

function wrongView(): string {
  if (!S.study) return "";
  const d = S.ui.wrongData;
  const totals = S.study.overview.totals || {};
  const activeCount = d.key ? d.activeCount : Number(totals.wrongActive ?? 0);
  const dueCount = d.key ? d.dueCount : Number(totals.wrongDue ?? 0);
  const totalCount = d.key ? d.count : Number(totals.wrongActive ?? 0);
  const subjectName = S.study.bank.subjects.find((s) => s.id === currentSubjectId())?.name || "";
  const unclassified = Number(S.study.overview.wrong?.unclassifiedActive ?? 0) + Number(S.study.overview.wrong?.unclassifiedDue ?? 0);
  const reviewItem = S.ui.wrongReviewQid ? (S.ui as any).wrongReviewItem || d.items.find((x) => String(x.questionId || x.qid || x.question?.id) === S.ui.wrongReviewQid) : null;
  let listHtml = "";
  if (S.ui.wrongReviewQid && !reviewItem) {
    listHtml += `<div class="alert alert-warn">${icon("alert", 17)} 这道错题暂不在当前列表中。<button class="link-btn" data-act="wrong-review-close">关闭重练</button></div>`;
  }
  if (d.loading || (!d.key && !d.error)) {
    listHtml += `<div class="wrong-skeleton">${Array.from({ length: 3 }, () => '<div class="skeleton sk-wrong"></div>').join("")}</div>`;
  } else if (d.error) {
    listHtml += `<div class="alert alert-error">${icon("alert", 18)} <span>读取错题本失败：${esc(d.error)}</span><button type="button" class="btn btn-ghost btn-sm" data-act="wrong-reload">${icon("refresh", 15)} 重试</button></div>`;
  } else if (!d.items.length) {
    listHtml += `<div class="empty-state card">
      <div class="empty-mark">${icon("checkCircle", 30)}</div>
      <h3>${S.ui.wrongScope === "all" ? "错题本是空的" : `${esc(subjectName)} 暂时没有错题`}</h3>
      <p>${S.ui.wrongScope === "all" ? "去刷几题，答错的题会自动出现在这里；数苑快照错题也会一并汇总。" : "可以刷几道题检验一下，或查看其他科目的错题。"}</p>
      <div class="btn-row">
        <a class="btn btn-primary btn-sm" href="#/finals/quiz">${icon("quiz", 16)} 去刷题</a>
        ${S.ui.wrongScope !== "all" && unclassified > 0 ? `<button type="button" class="btn btn-ghost btn-sm" data-act="wrong-toggle-all">查看全部错题（含快照）</button>` : ""}
      </div>
    </div>`;
  } else {
    listHtml += `<div class="wrong-list">${d.items.map(wrongCard).join("")}</div>`;
  }
  return `<div class="wrong-view">
    <section class="srs-banner card">
      <div class="srs-copy">
        <span class="srs-ico">${icon("refresh", 22)}</span>
        <div><b>间隔重现，把错题真正练会。</b><small>答对后下次间隔 1 → 2 → 4 → 7 → 15 天；连对 3 次自动毕业，也可以手动标记掌握。</small></div>
      </div>
      <div class="srs-nums">
        <div><b>${dueCount}</b><small>今日待练</small></div>
        <div><b>${activeCount}</b><small>未掌握</small></div>
        <div><b>${totalCount}</b><small>错题总数</small></div>
      </div>
    </section>
    <div class="wrong-toolbar">
      <div class="segmented" role="group" aria-label="错题范围">
        <button type="button" class="${S.ui.wrongScope === "subject" ? "is-active" : ""}" data-act="wrong-scope" data-scope="subject">当前科目 · ${esc(subjectName)}</button>
        <button type="button" class="${S.ui.wrongScope === "all" ? "is-active" : ""}" data-act="wrong-scope" data-scope="all">全部错题（含快照）</button>
      </div>
      <label class="check-inline"><input type="checkbox" id="wrong-mastered-toggle" ${S.ui.wrongIncludeMastered ? "checked" : ""}><span>显示已掌握</span></label>
    </div>
    ${reviewItem ? wrongReviewPanel(reviewItem) : ""}
    ${listHtml}
  </div>`;
}

/* ---------------- 速记卡 ---------------- */

function cardsView(): string {
  const st = S.study;
  if (!st) return "";
  const sid = currentSubjectId();
  const chapters = chaptersOf(st.bank, sid);
  const rememberedSet = new Set(st.state.rememberedCards || []);
  const allCards = chapters.flatMap((ch) => (ch.formulas || []).map((f) => ({ ...f, chapterId: ch.id, chapterName: ch.name })));
  const deck = S.ui.cardFilter === "unseen" ? allCards.filter((f) => !rememberedSet.has(f.id)) : allCards;
  const done = allCards.filter((f) => rememberedSet.has(f.id)).length;
  const pct = allCards.length ? Math.round(done * 100 / allCards.length) : 0;
  const controls = `<div class="deck-toolbar">
    <div class="segmented" role="group" aria-label="速记卡筛选">
      <button type="button" class="${S.ui.cardFilter === "all" ? "is-active" : ""}" data-act="card-filter" data-value="all">全部 ${allCards.length}</button>
      <button type="button" class="${S.ui.cardFilter === "unseen" ? "is-active" : ""}" data-act="card-filter" data-value="unseen">只看未记住 ${allCards.length - done}</button>
    </div>
    <span class="deck-count">已记住 <b>${done}</b> / ${allCards.length}</span>
  </div>`;
  if (!deck.length) {
    return `<div class="cards-view">
      <section class="deck-summary card">
        <div class="deck-summary-ico">${icon("cards", 24)}</div>
        <div><b>${esc(st.bank.subjects.find((s) => s.id === sid)?.name || "当前科目")} · 速记卡</b><small>共 ${allCards.length} 张 · 已记住 ${done} 张 · ${pct}%</small></div>
        <div class="bar deck-bar"><i style="width:${pct}%"></i></div>
      </section>
      ${controls}
      <div class="empty-state card">
        <div class="empty-mark">${allCards.length ? icon("sparkles", 30) : icon("cards", 30)}</div>
        <h3>${allCards.length ? "这一科未记住的卡片已经清空" : "这科暂时没有速记卡"}</h3>
        <p>${allCards.length ? "可以切回「全部」随便翻几张巩固一下，或者换一科继续。" : "切换其他科目看看。"}</p>
        ${allCards.length ? `<button type="button" class="btn btn-primary btn-sm" data-act="card-filter" data-value="all">看全部卡片</button>` : ""}
      </div>
    </div>`;
  }
  const idx = ((S.ui.cardIndex % deck.length) + deck.length) % deck.length;
  S.ui.cardIndex = idx;
  const card = deck[idx];
  const remembered = rememberedSet.has(card.id);
  const revealed = S.ui.cardRevealed;
  return `<div class="cards-view">
    <section class="deck-summary card">
      <div class="deck-summary-ico">${icon("cards", 24)}</div>
      <div><b>${esc(st.bank.subjects.find((s) => s.id === sid)?.name || "当前科目")} · 速记卡</b><small>共 ${allCards.length} 张 · 已记住 ${done} 张 · ${pct}%</small></div>
      <div class="bar deck-bar"><i style="width:${pct}%"></i></div>
    </section>
    ${controls}
    <div class="deck-stage">
      <div class="deck-topline">
        <span class="chip chip-blue">${icon("book", 13)} ${esc(card.chapterName)}</span>
        <span class="deck-index">第 <b>${idx + 1}</b> / ${deck.length} 张</span>
      </div>
      <div class="flashcard-wrap">
        <div class="flashcard ${revealed ? "is-flipped" : ""}" id="flashcard" data-act="card-flip" role="button" tabindex="0" aria-label="${revealed ? "点击翻回卡片正面" : "点击翻面查看公式"}">
          <div class="flashcard-inner">
            <div class="flashcard-face flashcard-front">
              <div class="fc-top">
                <span class="fc-kicker">${icon("cards", 15)} 速记卡 · 先回忆再翻面</span>
                ${remembered ? `<span class="chip chip-green">${icon("check", 12)} 已记住</span>` : `<span class="chip chip-plain">未记住</span>`}
              </div>
              <div class="fc-front-main">
                <span class="fc-mark">${icon("sparkles", 30)}</span>
                <small>看到题目，能想起公式吗？</small>
                <h2>${esc(card.name)}</h2>
                <p>想好了就翻面，对照公式给自己一个真实的判断。</p>
              </div>
              <div class="fc-bottom"><span>${icon("refresh", 15)} 点击卡片或下方按钮翻面</span></div>
            </div>
            <div class="flashcard-face flashcard-back">
              <div class="fc-top">
                <span class="fc-kicker">${icon("sparkles", 15)} 参考答案</span>
                <span class="chip chip-blue">${esc(card.chapterName)}</span>
              </div>
              <h3>${esc(card.name)}</h3>
              <div class="rich fc-formula">${renderFormulaBody(card.body)}</div>
              <div class="fc-bottom"><span>${icon("refresh", 15)} 再点一次翻回正面</span></div>
            </div>
          </div>
        </div>
      </div>
      <div class="deck-actions">
        <button type="button" class="icon-btn deck-nav" data-act="card-prev" aria-label="上一张">${icon("arrowLeft", 20)}</button>
        ${!revealed
          ? `<button type="button" class="btn btn-primary btn-lg deck-flip-btn" data-act="card-flip">${icon("refresh", 18)} 翻面看公式</button>`
          : `<div class="deck-grade">
              <button type="button" class="btn btn-success btn-lg" data-act="card-grade" data-remembered="1">${icon("check", 18)} 记住了</button>
              <button type="button" class="btn btn-ghost btn-lg" data-act="card-grade" data-remembered="0">${icon("refresh", 17)} 忘了，再记一次</button>
            </div>`}
        <button type="button" class="icon-btn deck-nav" data-act="card-next" aria-label="下一张">${icon("arrowRight", 20)}</button>
      </div>
      <p class="deck-hint">${revealed ? "觉得记住了就点「记住了」，系统会翻到下一张；没记住也不会扣分，多翻几次。" : "先在心里默写或复述一遍公式，再翻面核对，记忆会更牢。"}</p>
    </div>
  </div>`;
}

/* ---------------- 期末主视图 ---------------- */

export function renderFinals(sub: string): string {
  if (!S.study) {
    return `<div class="finals-page">
      ${pageHead({ eyebrow: "FINALS", title: "期末冲刺", desc: "五科重点，先看懂，再练熟。" })}
      ${S.studyError
        ? `<section class="error-state card"><div class="error-mark">${icon("alert", 28)}</div><h2>题库暂时没读出来</h2><p>${esc(S.studyError)}</p><button type="button" class="btn btn-primary" data-act="load-study">${icon("refresh", 17)} 重新读取</button></section>`
        : `<div class="page-skeleton"><div class="skeleton sk-title"></div><div class="skeleton sk-list"></div></div>`}
    </div>`;
  }
  const bank = S.study.bank;
  const sid = currentSubjectId();
  const subj = bank.subjects.find((s) => s.id === sid);
  const stat = subjectStat(S.study.overview, sid);
  const date = examDateOf(S.study.overview, subj, sid);
  const cd = examCountdown(date);
  const counts = bankCounts(bank);
  let body = "";
  if (!sub || sub === "lookup") body = lookupView();
  else if (sub === "quiz") body = quizView();
  else if (sub === "wrong") body = wrongView();
  else if (sub === "cards") body = cardsView();
  else body = lookupView();
  return `<div class="finals-page">
    ${pageHead({
      eyebrow: "FINALS · 期末冲刺",
      title: "把五科重点，练成自己的。",
      desc: `题库共 ${counts.subjects} 科 · ${counts.chapters} 章 · ${counts.points} 个知识点 · ${counts.questions} 道题。当前：<b>${esc(subj?.name || "—")}</b> <span class="head-dot">·</span> 考试 ${esc(date || "待定")} <span class="chip ${cd.state === "future" ? "chip-blue" : cd.state === "today" ? "chip-amber" : "chip-plain"}">${esc(cd.label)}</span>`,
      actions: `<button type="button" class="btn btn-ghost btn-sm" data-act="open-exam-modal">${icon("calendar", 16)} 调整考期</button>`
    })}
    ${subjectStrip(sid)}
    <div class="finals-nav-row">${finalsTabs(sub || "lookup")}<span class="finals-stat">掌握 ${Number(stat.masteredPct ?? 0)}% · 正确率 ${Number(stat.accuracyPct ?? 0)}%</span></div>
    <div class="finals-body">${body}</div>
  </div>`;
}
