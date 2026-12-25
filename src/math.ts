/* 本地 KaTeX：普通公式渲染、题库裸 TeX 混排、实时预览与公式按钮。 */

export interface RenderOpts {
  live?: boolean;
  block?: boolean;
}

export function escapeHtml(value: unknown): string {
  return String(value == null ? "" : value).replace(/[&<>"']/g, (c) => (
    { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c] || c
  ));
}

const TEX_ALIAS: Record<string, string> = { smallcup: "cup", smallcap: "cap" };
const TEX_KEEP = new Set(["left", "right", "limits", "nolimits"]);
const TEX_KNOWN = [
  "smallcup", "smallcap", "infty", "mathrm", "mathbf", "mathit", "mathbb", "mathcal", "mathfrak",
  "operatorname", "overline", "underline", "overbrace", "underbrace", "frac", "dfrac", "tfrac", "sqrt", "root",
  "left", "right", "limits", "nolimits", "mathop", "begin", "end", "text", "mbox", "quad", "qquad",
  "kern", "hspace", "phantom", "space", "iff", "oplus", "odot", "otimes", "Big", "big", "Bigg", "bigg",
  "nRightarrow", "nLeftarrow", "nleftrightarrow", "Rightarrow", "Leftarrow", "leftrightarrow",
  "alpha", "beta", "gamma", "delta", "Delta", "epsilon", "varepsilon", "zeta", "eta", "theta", "vartheta",
  "iota", "kappa", "lambda", "mu", "nu", "xi", "pi", "rho", "sigma", "tau", "upsilon", "phi", "varphi",
  "chi", "psi", "omega", "Gamma", "Theta", "Lambda", "Xi", "Pi", "Sigma", "Upsilon", "Phi", "Psi", "Omega",
  "partial", "nabla", "int", "iint", "iiint", "oint", "sum", "prod", "lim", "limsup", "liminf", "sup", "inf",
  "max", "min", "det", "log", "ln", "lg", "exp", "sin", "cos", "tan", "cot", "sec", "csc",
  "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
  "pm", "mp", "times", "div", "cdot", "ast", "star", "circ", "bullet", "le", "leq", "ge", "geq", "ne", "neq",
  "ll", "gg", "approx", "equiv", "sim", "simeq", "cong", "propto", "leqslant", "geqslant",
  "to", "gets", "rightarrow", "leftarrow", "mapsto", "in", "notin", "ni", "subset", "supset", "subseteq",
  "supseteq", "emptyset", "varnothing", "forall", "exists", "neg", "land", "lor", "angle", "triangle",
  "perp", "parallel", "because", "therefore", "ldots", "cdots", "vdots", "ddots", "dots", "hat", "tilde",
  "bar", "vec", "dot", "ddot", "prime", "binom", "choose", "displaystyle", "textstyle", "scriptstyle",
  "color", "textcolor", "boxed", "not", "mid", "nmid", "lt", "gt", "colon", "bigcup", "bigcap", "bigvee",
  "bigwedge", "langle", "rangle", "lfloor", "rfloor", "lceil", "rceil", "vert", "Vert", "lvert", "rvert",
  "uparrow", "downarrow", "Uparrow", "Downarrow", "implies", "impliedby", "iff", "mathrm", "tfrac"
];
const TEX_KNOWN_SET = new Set(TEX_KNOWN);
const TEX_OPNAMES = [
  "sgn", "arccot", "arcsec", "arccsc", "sech", "csch", "arsinh", "arcosh", "artanh", "rank", "tr",
  "diag", "cov", "Var", "Cov", "erf", "erfc"
];

function getKatex(): any {
  return (globalThis as any).katex;
}

export function splitGluedTex(name: string): string | null {
  const s = String(name || "");
  if (TEX_ALIAS[s]) return "\\" + TEX_ALIAS[s];
  if (TEX_KEEP.has(s) || TEX_KNOWN_SET.has(s)) return null;
  let best = "";
  for (const cmd of TEX_KNOWN) {
    if (s.startsWith(cmd) && s.length > cmd.length && cmd.length > best.length) best = cmd;
  }
  if (!best) return null;
  return "\\" + best + " " + s.slice(best.length);
}

interface TexGroup {
  inner: string;
  end: number;
}

function readTexGroup(s: string, open: number): TexGroup | null {
  if (s[open] !== "{") return null;
  let depth = 0;
  for (let i = open; i < s.length; i++) {
    const c = s[i];
    if (c === "\\") { i++; continue; }
    if (c === "{") depth++;
    else if (c === "}") {
      depth--;
      if (depth === 0) return { inner: s.slice(open + 1, i), end: i + 1 };
    }
  }
  return null;
}

function convertRoots(s: string, depth = 0): string {
  if (depth > 12 || s.indexOf("\\root") < 0) return s;
  let out = "";
  let i = 0;
  let changed = false;
  while (i < s.length) {
    const k = s.indexOf("\\root", i);
    if (k < 0) { out += s.slice(i); break; }
    const after = s[k + 5];
    if (after && /[A-Za-z]/.test(after)) { out += s.slice(i, k + 5); i = k + 5; continue; }
    out += s.slice(i, k);
    let j = k + 5;
    while (j < s.length && /\s/.test(s[j])) j++;
    const g1 = readTexGroup(s, j);
    let g2: TexGroup | null = null;
    if (g1) {
      let p = g1.end;
      while (p < s.length && /\s/.test(s[p])) p++;
      g2 = readTexGroup(s, p);
    }
    if (g1 && g2) {
      out += "\\sqrt[" + convertRoots(g1.inner, depth + 1) + "]{" + convertRoots(g2.inner, depth + 1) + "}";
      i = g2.end;
      changed = true;
    } else {
      out += "\\root";
      i = k + 5;
    }
  }
  return changed ? convertRoots(out, depth + 1) : out;
}

function convertOpNames(s: string): string {
  return s.replace(/\\([A-Za-z]+)\b/g, (m, name: string) => (
    TEX_OPNAMES.indexOf(name) >= 0 ? "\\operatorname{" + name + "}" : m
  ));
}

export function balanceTex(tex: string): string {
  let s = String(tex == null ? "" : tex);
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "\\") { i++; continue; }
    if (c === "{") depth++;
    else if (c === "}" && depth > 0) depth--;
  }
  if (depth > 0) s += "}".repeat(Math.min(depth, 24));
  const tail = /\\+$/.exec(s);
  if (tail && tail[0].length % 2 === 1) s = s.slice(0, -1);
  return s;
}

export function hasMathInput(text: unknown): boolean {
  return /\$|\\[([]/.test(String(text == null ? "" : text));
}

export function preprocessTex(tex: string): string {
  let s = String(tex == null ? "" : tex);
  s = convertRoots(s);
  s = s.replace(/\\kern\s*\{\s*([+-]?(?:\d+\.?\d*|\.\d+))\s*px\s*\}/g, (_m, v: string) => {
    const em = (parseFloat(v) / 16).toFixed(4).replace(/0+$/, "").replace(/\.$/, "");
    return "\\kern" + em + "em";
  });
  s = s.replace(/\\smallcup\b/g, "\\cup").replace(/\\smallcap\b/g, "\\cap");
  s = s.replace(/\\left\s*\{/g, "\\left\\{").replace(/\\right\s*\}/g, "\\right\\}");
  return convertOpNames(s);
}

export function mathHtml(tex: string, display: boolean): string {
  const katex = getKatex();
  if (!katex || typeof katex.renderToString !== "function") return escapeHtml(tex);
  let s = preprocessTex(tex);
  for (let round = 0; round < 8; round++) {
    try {
      return katex.renderToString(s, { displayMode: !!display, throwOnError: true, strict: "ignore" });
    } catch (e) {
      const m = /Undefined control sequence: \\([A-Za-z]+)/.exec(String((e && (e as Error).message) || e || ""));
      if (!m) break;
      const fixed = splitGluedTex(m[1]);
      if (!fixed) break;
      s = s.split("\\" + m[1]).join(fixed);
    }
  }
  return '<code class="math-fallback">' + escapeHtml(tex) + "</code>";
}

function stripMathDollars(s: string): string {
  let out = "";
  let i = 0;
  while (i < s.length) {
    if (s[i] === "\\" && s[i + 1] === "$") { out += "\\$"; i += 2; continue; }
    if (s[i] === "$") { i++; continue; }
    out += s[i++];
  }
  return out;
}

/** 渲染带 $…$ / $$…$$ / \(…\) / \[…\] 的文本；同时负责相邻公式与花括号内 $。 */
export function renderMath(text: unknown, opts: RenderOpts = {}): string {
  const s = String(text == null ? "" : text);
  if (!hasMathInput(s)) return escapeHtml(s);
  const live = !!opts.live;
  let out = "";
  let buf = "";
  let i = 0;
  const flush = () => { if (buf) { out += escapeHtml(buf); buf = ""; } };
  const emit = (tex: string, display: boolean) => {
    flush();
    let t = stripMathDollars(tex);
    if (live) t = balanceTex(t);
    const html = mathHtml(t, display);
    out += display
      ? '<span class="math-block">' + html + "</span>"
      : '<span class="math-inline">' + html + "</span>";
  };
  while (i < s.length) {
    const c = s[i];
    if (c === "\\" && s[i + 1] === "$") { buf += "$"; i += 2; continue; }
    if (c === "\\" && (s[i + 1] === "(" || s[i + 1] === "[")) {
      const display = s[i + 1] === "[";
      const close = display ? "\\]" : "\\)";
      const end = s.indexOf(close, i + 2);
      if (end >= 0) { emit(s.slice(i + 2, end), display); i = end + 2; continue; }
      if (live) {
        const rest = s.slice(i + 2);
        if (rest) emit(rest, display);
        i = s.length;
        break;
      }
      buf += c; i++; continue;
    }
    if (c === "$") {
      const display = s[i + 1] === "$";
      const delim = display ? "$$" : "$";
      let j = i + delim.length;
      let end = -1;
      let depth = 0;
      while (j < s.length) {
        const cj = s[j];
        if (cj === "\\") { j += 2; continue; }
        if (cj === "{") { depth++; j++; continue; }
        if (cj === "}" && depth > 0) { depth--; j++; continue; }
        if (cj === "$" && depth === 0) {
          if (!display) { end = j; break; }
          if (s[j + 1] === "$") { end = j; break; }
        }
        j++;
      }
      if (end >= 0) {
        if (end > i + delim.length || live) emit(s.slice(i + delim.length, end), display);
        else buf += delim;
        i = end + delim.length;
        continue;
      }
      if (live) {
        const rest = s.slice(i + delim.length);
        if (rest) emit(rest, display);
        i = s.length;
        break;
      }
      buf += delim;
      i += delim.length;
      continue;
    }
    buf += c;
    i++;
  }
  flush();
  return out;
}

/* ---------------- 题库 / 平台裸 TeX 混排 ---------------- */

const CJK_BOUNDARY = /[\u2460-\u24ff\u3000-\u303f\u2e80-\u9fff\uf900-\ufaff\uff00-\uffef\u2014\u2018\u2019\u201c\u201d\u2026]/;
const PROTECT_CMD = /^\\(?:text|textrm|textbf|textit|mathrm|mathbf|mathit|mathsf|mathtt|mathbb|mathcal|mathfrak|operatorname|mbox|hbox)\s*\{/;

function protectCjkGroups(s: string): { text: string; map: string[] } {
  const map: string[] = [];
  let out = "";
  let i = 0;
  while (i < s.length) {
    if (s[i] === "{") {
      let p = i - 1;
      while (p >= 0 && /\s/.test(s[p])) p--;
      if (p >= 0 && (s[p] === "_" || s[p] === "^")) {
        const g = readTexGroup(s, i);
        if (g) {
          const inner = g.inner.replace(/[^\x00-\x7f]/g, (ch) => {
            map.push(ch);
            return String.fromCharCode(0xe000 + map.length - 1);
          });
          out += "{" + inner + "}";
          i = g.end;
          continue;
        }
      }
    }
    if (s[i] === "\\") {
      const m = PROTECT_CMD.exec(s.slice(i));
      if (m) {
        const braceStart = i + m[0].length - 1;
        const g = readTexGroup(s, braceStart);
        if (g) {
          const inner = g.inner.replace(/[^\x00-\x7f]/g, (ch) => {
            map.push(ch);
            return String.fromCharCode(0xe000 + map.length - 1);
          });
          out += s.slice(i, braceStart + 1) + inner + "}";
          i = g.end;
          continue;
        }
      }
    }
    out += s[i++];
  }
  return { text: out, map };
}

function restoreSentinels(s: string, map: string[]): string {
  return s.replace(/[\ue000-\uf8ff]/g, (ch) => map[ch.charCodeAt(0) - 0xe000] || "");
}

function looksLikeMath(run: string): boolean {
  const s = run.trim();
  if (!s || s.length > 1600) return false;
  if (/\\(?:[A-Za-z]{2,}|[A-Z]|[{}\\,;!%$&#_|])/.test(s)) return true;
  if (s.includes("^") && /[A-Za-z0-9)}\]]\s*\^\s*(?:\{|[A-Za-z0-9])/.test(s)) return true;
  if (s.includes("_")) {
    if (/[A-Za-z0-9)}\]]\s*_\s*\{/.test(s)) return true;
    if (/^\([^()]*\)\s*_\s*(?:\{|[A-Za-z0-9])/.test(s)) return true;
    if (/[()[\]{}=+\-*/×÷<>≤≥≈]/.test(s) && /[A-Za-z0-9)}\]]\s*_\s*(?:\{|[A-Za-z0-9])/.test(s)) return true;
    if (/[=+\-*/×÷<>≤≥≈]/.test(s) && /[A-Za-z0-9)}\]]\s*_\s*(?:\{|[A-Za-z0-9])/.test(s)) return true;
  }
  return false;
}

function bankTex(tex: string): string {
  let s = tex;
  s = s.replace(/_{2,}/g, "\\underline{\\qquad}");
  // 裸文本里的 %、# 不是注释/参数标记，转义后再交给 KaTeX。
  s = s.replace(/(^|[^\\])%/g, "$1\\%").replace(/(^|[^\\])#/g, "$1\\#");
  return s;
}

/** 渲染题库里的裸 TeX 混排文本（不含显式 $ 分隔符）。 */
export function renderBankText(text: unknown, opts: RenderOpts = {}): string {
  const original = String(text == null ? "" : text);
  if (!original) return "";
  if (hasMathInput(original)) return renderMath(original, opts);
  const { text: guarded, map } = protectCjkGroups(original);
  let out = "";
  let buf = "";
  const flushRaw = () => {
    if (!buf) return;
    const raw = buf;
    buf = "";
    if (!looksLikeMath(raw)) {
      out += escapeHtml(raw);
      return;
    }
    const startIdx = raw.search(/\S/);
    let endIdx = raw.length;
    while (endIdx > startIdx && /\s/.test(raw[endIdx - 1])) endIdx--;
    let core = raw.slice(startIdx, endIdx);
    const lead = raw.slice(0, startIdx);
    let trailing = raw.slice(endIdx);
    let tail = "";
    // 行尾的 "\ " 是 TeX 间距命令，不能把空格一起 trim 掉。
    const danglingBs = /\\+$/.exec(core);
    if (danglingBs && danglingBs[0].length % 2 === 1) {
      if (trailing && /\s/.test(trailing[0])) trailing = trailing.slice(1);
      core += " ";
    }
    const punct = /([.,;:!?]+)$/.exec(core);
    if (punct && !/\d[.,]$/.test(core)) {
      tail = punct[1];
      core = core.slice(0, -punct[1].length);
    } else {
      tail = "";
    }
    const tex = bankTex(restoreSentinels(core, map));
    const html = mathHtml(tex, !!opts.block);
    out += escapeHtml(lead)
      + (opts.block ? '<span class="math-block">' + html + "</span>" : '<span class="math-inline">' + html + "</span>")
      + escapeHtml(tail + trailing);
  };
  for (let i = 0; i < guarded.length; i++) {
    const ch = guarded[i];
    if (ch === "\n" || ch === "\r" || CJK_BOUNDARY.test(ch)) {
      flushRaw();
      out += escapeHtml(ch);
    } else {
      buf += ch;
    }
  }
  flushRaw();
  return out;
}

/** 平台/题库内容统一入口：有分隔符走 renderMath，没有分隔符时自动识别裸 TeX。 */
export function renderRichText(text: unknown, opts: RenderOpts = {}): string {
  const s = String(text == null ? "" : text);
  if (!s) return "";
  if (hasMathInput(s)) return renderMath(s, opts);
  return renderBankText(s, opts);
}

/** 公式卡 / 速记卡正文：纯公式时整段按独立公式排版。 */
export function renderFormulaBody(text: unknown): string {
  const original = String(text == null ? "" : text);
  if (!original) return "";
  if (hasMathInput(original)) return renderMath(original);
  const { text: guarded, map } = protectCjkGroups(original);
  if (!CJK_BOUNDARY.test(guarded) && looksLikeMath(guarded)) {
    const whole = mathHtml(bankTex(restoreSentinels(guarded, map)), true);
    if (!whole.includes("math-fallback")) return '<span class="math-block">' + whole + "</span>";
  }
  return renderBankText(original);
}

/** 实时预览：没写完的公式自动补齐花括号并显示提示。 */
export function previewAnswerHtml(raw: unknown): { show: boolean; html: string; incomplete: boolean } {
  const s = String(raw == null ? "" : raw);
  if (!hasMathInput(s)) return { show: false, html: "", incomplete: false };
  const html = renderMath(s, { live: true });
  const incomplete = html.includes("math-fallback");
  return {
    show: true,
    incomplete,
    html:
      "<small>公式预览" +
      (incomplete ? '<em class="preview-hint">还没写完或写法有误，继续输入会自动刷新</em>' : "") +
      "</small>" + html
  };
}

export const MATH_SNIPPETS: { label: string; insert: string }[] = [
  { label: "分式", insert: "$\\frac{▮}{}$" },
  { label: "根式", insert: "$\\sqrt{▮}$" },
  { label: "积分", insert: "$\\int_{▮}^{}$" },
  { label: "极限", insert: "$\\lim_{x \\to ▮}$" },
  { label: "上标", insert: "$x^{▮}$" },
  { label: "下标", insert: "$x_{▮}$" },
  { label: "π", insert: "$\\pi$" },
  { label: "∞", insert: "$\\infty$" },
  { label: "→", insert: "$\\to$" },
  { label: "≤", insert: "$\\le$" },
  { label: "≥", insert: "$\\ge$" }
];

export function insideMathAt(value: string, pos: number): boolean {
  const s = String(value || "");
  const upTo = s.slice(0, Math.max(0, Math.min(pos, s.length)));
  let i = 0;
  let mode = "";
  while (i < upTo.length) {
    const c = upTo[i];
    if (c === "\\") {
      const n = upTo[i + 1];
      if (!mode && (n === "(" || n === "[")) { mode = n === "(" ? "paren" : "bracket"; i += 2; continue; }
      if ((mode === "paren" && n === ")") || (mode === "bracket" && n === "]")) { mode = ""; i += 2; continue; }
      i += 2;
      continue;
    }
    if (!mode) {
      if (c === "$") {
        if (upTo[i + 1] === "$") { mode = "display"; i += 2; continue; }
        mode = "inline";
        i++;
        continue;
      }
    } else if (mode === "inline" && c === "$") {
      mode = "";
      i++;
      continue;
    } else if (mode === "display" && c === "$" && upTo[i + 1] === "$") {
      mode = "";
      i += 2;
      continue;
    }
    i++;
  }
  return !!mode;
}

/** 在光标处插入公式片段；已在公式内时只插裸 TeX。 */
export function insertSnippetText(value: string, start: number, end: number, snippet: string): { value: string; caret: number } {
  const marker = snippet.indexOf("▮");
  let clean = snippet.replace("▮", "");
  let caret = marker >= 0 ? marker : clean.length;
  if (insideMathAt(value, start)) {
    let cut = 0;
    if (clean.startsWith("$$") && clean.endsWith("$$")) cut = 2;
    else if (clean.startsWith("$") && clean.endsWith("$")) cut = 1;
    if (cut) {
      clean = clean.slice(cut, -cut);
      caret = Math.max(0, caret - cut);
    }
  }
  caret = Math.min(caret, clean.length);
  const next = value.slice(0, start) + clean + value.slice(end);
  return { value: next, caret: start + caret };
}
