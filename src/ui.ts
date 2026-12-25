const ICONS: Record<string, string> = {
  overview: '<rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/>',
  finals: '<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/><path d="M8 7h8M8 11h5"/>',
  shuyuan: '<path d="m12 2 9 5-9 5-9-5 9-5Z"/><path d="m3 12 9 5 9-5"/><path d="m3 17 9 5 9-5"/>',
  profile: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  lookup: '<path d="M2 4h6a4 4 0 0 1 4 4v13a3 3 0 0 0-3-3H2z"/><path d="M22 4h-6a4 4 0 0 0-4 4v13a3 3 0 0 1 3-3h7z"/>',
  quiz: '<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>',
  wrong: '<path d="M4 22V4"/><path d="M4 4h13l-2 4 2 4H4"/>',
  cards: '<rect x="3" y="6" width="14" height="15" rx="2"/><path d="M7 2h12a2 2 0 0 1 2 2v12"/><path d="M7 11h6M7 15h4"/>',
  arrowRight: '<path d="M5 12h14"/><path d="m13 6 6 6-6 6"/>',
  arrowLeft: '<path d="M19 12H5"/><path d="m11 18-6-6 6-6"/>',
  chevronRight: '<path d="m9 18 6-6-6-6"/>',
  chevronDown: '<path d="m6 9 6 6 6-6"/>',
  chevronLeft: '<path d="m15 18-6-6 6-6"/>',
  check: '<path d="m5 12 4 4L19 6"/>',
  checkCircle: '<circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  trash: '<path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14M10 11v5M14 11v5"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
  edit: '<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>',
  play: '<path d="M7 4.5v15l12-7.5-12-7.5Z"/>',
  refresh: '<path d="M20 11a8 8 0 0 0-14.9-4M4 4v5h5"/><path d="M4 13a8 8 0 0 0 14.9 4M20 20v-5h-5"/>',
  calendar: '<rect x="3" y="5" width="18" height="16" rx="3"/><path d="M8 3v4M16 3v4M3 10h18"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  target: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1"/>',
  chart: '<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>',
  alert: '<path d="M12 3 2.5 20h19L12 3Z"/><path d="M12 9v5M12 17.5v.2"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.2"/>',
  cloud: '<path d="M7 18a5 5 0 0 1-.8-9.9 6 6 0 0 1 11.5 1.6A4 4 0 0 1 17 18H7Z"/>',
  download: '<path d="M12 3v12M7 10l5 5 5-5M4 21h16"/>',
  upload: '<path d="M12 16V4M7 9l5-5 5 5M4 21h16"/>',
  lock: '<rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9M17 6l3 3M14 9l2 2"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"/>',
  image: '<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="m21 15-5-5L5 20"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1-2.8 2.8-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6v.2h-4V21a1.7 1.7 0 0 0-1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1L4.2 17l.1-.1a1.7 1.7 0 0 0 .3-1.9A1.7 1.7 0 0 0 3 14H2.8v-4H3a1.7 1.7 0 0 0 1.6-1 1.7 1.7 0 0 0-.3-1.9L4.2 7 7 4.2l.1.1a1.7 1.7 0 0 0 1.9.3A1.7 1.7 0 0 0 10 3V2.8h4V3a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1L19.8 7l-.1.1a1.7 1.7 0 0 0-.3 1.9 1.7 1.7 0 0 0 1.6 1h.2v4H21a1.7 1.7 0 0 0-1.6 1Z"/>',
  logout: '<path d="M10 4H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h5M15 8l4 4-4 4M19 12H9"/>',
  login: '<path d="M4 4h7v2H6v12h5v2H4V4ZM15 8l4 4-4 4M19 12H9"/>',
  sparkles: '<path d="m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3Z"/><path d="m19 16 .8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8L19 16Z"/>',
  grid: '<rect x="3" y="3" width="8" height="8" rx="2"/><rect x="13" y="3" width="8" height="8" rx="2"/><rect x="3" y="13" width="8" height="8" rx="2"/><rect x="13" y="13" width="8" height="8" rx="2"/>',
  send: '<path d="m22 2-7 20-4-9-9-4 20-7Z"/><path d="M22 2 11 13"/>',
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/>',
  save: '<path d="M5 3h11l3 3v15H5V3Z"/><path d="M8 3v6h7V3M8 21v-7h8v7"/>',
  graduation: '<path d="m2 9 10-5 10 5-10 5L2 9Z"/><path d="M6 11v5c3 3 9 3 12 0v-5M22 9v6"/>',
  book: '<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>',
  sigma: '<path d="M18 5H6l6 7-6 7h12"/>',
  sheet: '<path d="M6 3h9l4 4v14H6V3Z"/><path d="M14 3v5h5M9 12h7M9 16h7"/>',
  link: '<path d="M10 13a5 5 0 0 0 7 0l2-2a5 5 0 0 0-7-7l-1 1"/><path d="M14 11a5 5 0 0 0-7 0l-2 2a5 5 0 0 0 7 7l1-1"/>',
  undo: '<path d="M9 14 4 9l5-5"/><path d="M4 9h10a6 6 0 0 1 0 12h-3"/>'
};

export function icon(name: string, size = 20, cls = ""): string {
  const body = ICONS[name] || ICONS.info;
  return `<svg class="ico${cls ? " " + cls : ""}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

export function esc(value: unknown): string {
  return String(value == null ? "" : value).replace(/[&<>"']/g, (c) => (
    { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c] || c
  ));
}

export function fmtBytes(n: unknown): string {
  const v = Number(n) || 0;
  if (v >= 1048576) return (v / 1048576).toFixed(1) + " MB";
  if (v >= 1024) return (v / 1024).toFixed(1) + " KB";
  return v + " B";
}

function ensureRoot(id: string, cls: string): HTMLElement {
  let el = document.getElementById(id);
  if (!el) {
    el = document.createElement("div");
    el.id = id;
    el.className = cls;
    document.body.appendChild(el);
  }
  return el;
}

export function toast(message: string, type: "ok" | "err" = "ok"): void {
  const root = ensureRoot("toast-root", "toast-root");
  const node = document.createElement("div");
  node.className = "toast " + (type === "err" ? "toast-err" : "toast-ok");
  node.setAttribute("role", type === "err" ? "alert" : "status");
  node.innerHTML = icon(type === "err" ? "alert" : "checkCircle", 18);
  const span = document.createElement("span");
  span.textContent = message;
  node.appendChild(span);
  root.appendChild(node);
  window.setTimeout(() => {
    node.classList.add("is-leaving");
    window.setTimeout(() => node.remove(), 220);
  }, 3200);
}

let modalDismiss: (() => void) | null = null;

export function closeTopModal(): boolean {
  if (modalDismiss) {
    const fn = modalDismiss;
    modalDismiss = null;
    fn();
    return true;
  }
  return false;
}

export function confirmDialog(opts: {
  title: string;
  message: string;
  confirmText?: string;
  cancelText?: string;
  danger?: boolean;
}): Promise<boolean> {
  closeTopModal();
  const root = ensureRoot("modal-root", "modal-root");
  const wrap = document.createElement("div");
  wrap.className = "modal-backdrop";
  wrap.setAttribute("role", "dialog");
  wrap.setAttribute("aria-modal", "true");
  wrap.innerHTML =
    `<div class="modal-box" role="document">` +
      `<div class="modal-icon ${opts.danger ? "is-danger" : ""}">${icon(opts.danger ? "alert" : "info", 22)}</div>` +
      `<h3>${esc(opts.title)}</h3>` +
      `<p>${esc(opts.message).replace(/\n/g, "<br>")}</p>` +
      `<div class="modal-actions">` +
        `<button type="button" class="btn btn-ghost" data-modal-choice="cancel">${esc(opts.cancelText || "取消")}</button>` +
        `<button type="button" class="btn ${opts.danger ? "btn-danger" : "btn-primary"}" data-modal-choice="ok">${esc(opts.confirmText || "确定")}</button>` +
      `</div>` +
    `</div>`;
  root.appendChild(wrap);
  document.body.classList.add("modal-open");
  return new Promise<boolean>((resolve) => {
    let settled = false;
    const finish = (v: boolean) => {
      if (settled) return;
      settled = true;
      modalDismiss = null;
      wrap.classList.add("is-leaving");
      window.setTimeout(() => wrap.remove(), 150);
      document.body.classList.remove("modal-open");
      resolve(v);
    };
    modalDismiss = () => finish(false);
    wrap.addEventListener("click", (ev) => {
      const t = ev.target as HTMLElement | null;
      if (!t) return;
      if (t === wrap) { finish(false); return; }
      const btn = t.closest("[data-modal-choice]") as HTMLElement | null;
      if (btn) finish(btn.dataset.modalChoice === "ok");
    });
    const cancel = wrap.querySelector('[data-modal-choice="cancel"]') as HTMLElement | null;
    if (cancel) cancel.focus({ preventScroll: true });
  });
}

/** 通用表单弹层：内容由调用方拼装（动态字段必须已转义）。 */
export function showModal(contentHtml: string, opts: { wide?: boolean; cls?: string } = {}): { wrap: HTMLElement; close: () => void } {
  closeTopModal();
  const root = ensureRoot("modal-root", "modal-root");
  const wrap = document.createElement("div");
  wrap.className = "modal-backdrop";
  wrap.setAttribute("role", "dialog");
  wrap.setAttribute("aria-modal", "true");
  wrap.innerHTML = `<div class="modal-box ${opts.wide ? "modal-wide" : ""} ${opts.cls || ""}" role="document">${contentHtml}</div>`;
  root.appendChild(wrap);
  document.body.classList.add("modal-open");
  let settled = false;
  const finish = () => {
    if (settled) return;
    settled = true;
    if (modalDismiss === finish) modalDismiss = null;
    wrap.classList.add("is-leaving");
    window.setTimeout(() => wrap.remove(), 140);
    document.body.classList.remove("modal-open");
  };
  modalDismiss = finish;
  wrap.addEventListener("click", (ev) => {
    const t = ev.target as HTMLElement | null;
    if (t === wrap || (t && t.closest("[data-modal-close]"))) finish();
  });
  return { wrap, close: finish };
}

export function openImageModal(src: string, alt = "作答图片"): void {
  if (!src || !/^(data:image\/|blob:)/i.test(src)) {
    toast("图片暂时不可用", "err");
    return;
  }
  closeTopModal();
  const root = ensureRoot("modal-root", "modal-root");
  const wrap = document.createElement("div");
  wrap.className = "modal-backdrop image-backdrop";
  wrap.setAttribute("role", "dialog");
  wrap.setAttribute("aria-modal", "true");
  wrap.innerHTML =
    `<div class="image-viewer">` +
      `<button type="button" class="icon-btn image-viewer-close" aria-label="关闭图片预览">${icon("x", 22)}</button>` +
      `<img alt="${esc(alt)}">` +
      `<div class="image-viewer-cap">${esc(alt)}</div>` +
    `</div>`;
  const img = wrap.querySelector("img") as HTMLImageElement;
  img.src = src;
  root.appendChild(wrap);
  document.body.classList.add("modal-open");
  let settled = false;
  const finish = () => {
    if (settled) return;
    settled = true;
    modalDismiss = null;
    wrap.remove();
    document.body.classList.remove("modal-open");
  };
  modalDismiss = finish;
  wrap.addEventListener("click", (ev) => {
    const t = ev.target as HTMLElement | null;
    if (t === wrap || !t || !t.closest(".image-viewer") || t.closest(".image-viewer-close")) finish();
  });
  const close = wrap.querySelector(".image-viewer-close") as HTMLElement | null;
  if (close) close.focus({ preventScroll: true });
}

export function setButtonBusy(btn: HTMLElement | null, busy: boolean, busyText?: string): void {
  if (!btn) return;
  const b = btn as HTMLButtonElement;
  if (busy) {
    if (!b.dataset.label) b.dataset.label = b.textContent || "";
    b.disabled = true;
    b.textContent = busyText || "处理中…";
  } else {
    b.disabled = false;
    if (b.dataset.label) b.textContent = b.dataset.label;
  }
}
