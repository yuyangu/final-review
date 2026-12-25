import { S } from "../state";
import { icon, esc, fmtBytes } from "../ui";
import { bankCounts, formatWhen, pickUpdatePackage } from "../domain";

function platformLabel(): string {
  const p = String(S.app.info?.platform || "").toLowerCase();
  if (p.includes("android")) return "Android";
  if (p.includes("windows") || p === "win32") return "Windows";
  if (p.includes("mac") || p.includes("darwin")) return "macOS";
  if (p.includes("linux")) return "Linux";
  return S.app.info?.platform || "桌面端";
}

function accountCard(): string {
  const boot = S.shuyuan.boot;
  const auth = boot?.auth || {};
  const demo = !!boot?.demo;
  const ok = !!auth.ok;
  const user = auth.user || {};
  const school = auth.appInfo?.school || auth.appInfo?.schoolName || "";
  return `<section class="card profile-card" id="sec-account">
    <div class="pc-head">
      <div class="card-title-row"><span class="card-ico tone-blue">${icon("profile", 20)}</span><div><p class="eyebrow">ACCOUNT</p><h2>账号与登录</h2></div></div>
      <span class="chip ${demo ? "chip-amber" : ok ? "chip-green" : "chip-plain"}">${demo ? "离线演示" : ok ? "数苑已连接" : "未登录"}</span>
    </div>
    ${S.shuyuan.error ? `<div class="alert alert-warn">${icon("alert", 17)} ${esc(S.shuyuan.error)}</div>` : ""}
    ${ok
      ? `<div class="account-box">
          <span class="account-avatar">${icon("graduation", 23)}</span>
          <div><b>${esc(user.userName || boot?.savedUser || "同学")}</b><small>${esc(school || "数苑校园")}${user.className ? " · " + esc(user.className) : ""}${demo ? " · 离线演示账号" : ""}</small></div>
        </div>
        <p class="desc">${demo ? "离线演示使用虚构数据，不读取真实账号的模板、试卷、记录或登录信息。" : "登录凭证保存在本机；如果已记住账号密码，会用系统密钥加密保存。"}</p>`
      : `<div class="empty-inline is-tall">还没有登录数苑。登录后可以按模板组卷、同步训练记录；也可以先用离线演示体验完整流程。</div>`}
    <div class="btn-row">
      <a class="btn btn-primary btn-sm" href="${ok ? "#/shuyuan/settings" : "#/shuyuan/login"}">${icon(ok ? "settings" : "login", 16)} ${ok ? "账号与登录设置" : "去登录数苑"}</a>
      <a class="btn btn-ghost btn-sm" href="#/shuyuan/build">进入数苑</a>
    </div>
    <dl class="kv kv-separated">
      <dt>应用版本</dt><dd>FinalReview v${esc(S.app.info?.version || "2.0.1")}</dd>
      <dt>本地数据目录</dt><dd>${demo ? "离线演示中不显示本机路径" : `<code class="code">${esc(S.app.info?.dataDir || boot?.dataDir || "由应用管理")}</code>`}</dd>
    </dl>
  </section>`;
}

function conflictText(c: any, idx: number): string {
  if (c == null) return `冲突 ${idx + 1}`;
  if (typeof c === "string") return c;
  if (typeof c !== "object") return String(c);
  const pick = (keys: string[]) => {
    for (const k of keys) if (c[k] != null && String(c[k]).trim() !== "") return String(c[k]);
    return "";
  };
  const path = pick(["path", "file", "name", "key", "remotePath", "remote_path"]);
  const side = pick(["side", "type", "kind", "reason", "decision"]);
  const local = c.local != null && typeof c.local === "object" ? (c.local.modified || c.local.mtime || c.local.hash || "") : (c.local_mtime || c.localMtime || "");
  const remote = c.remote != null && typeof c.remote === "object" ? (c.remote.modified || c.remote.mtime || c.remote.hash || "") : (c.remote_mtime || c.remoteMtime || "");
  const pieces: string[] = [];
  if (path) pieces.push(path);
  if (side) pieces.push(`类型：${side}`);
  if (local) pieces.push(`本地：${String(local).slice(0, 24)}`);
  if (remote) pieces.push(`远程：${String(remote).slice(0, 24)}`);
  if (!pieces.length) {
    try { return JSON.stringify(c); } catch { return `冲突 ${idx + 1}`; }
  }
  return pieces.join(" · ");
}

function syncCard(): string {
  const bundle = S.app.sync;
  const cfg = bundle?.config;
  const st = bundle?.status || {};
  const loading = S.app.syncLoading && !bundle;
  const err = S.app.syncError;
  const conflicts = Array.isArray(st.conflicts) ? st.conflicts : [];
  const configured = !!cfg?.url;
  const hasPwd = !!cfg?.has_password;
  return `<section class="card profile-card" id="sec-sync">
    <div class="pc-head">
      <div class="card-title-row"><span class="card-ico tone-teal">${icon("cloud", 20)}</span><div><p class="eyebrow">WEBDAV SYNC</p><h2>WebDAV 云同步</h2></div></div>
      <span class="chip ${configured ? (st.last_error ? "chip-red" : "chip-green") : "chip-plain"}">${configured ? (st.last_error ? "上次同步失败" : "已配置") : "尚未配置"}</span>
    </div>
    <p class="desc">支持坚果云等标准 WebDAV 服务。同步学习进度、期末题库状态、数苑模板与试卷；账号密码不会写入 WebDAV。</p>
    ${loading
      ? `<div class="skeleton sk-form"></div>`
      : `<form id="sync-form" class="sync-form" autocomplete="off">
          ${err ? `<div class="alert alert-warn">${icon("alert", 17)} <span>读取同步配置失败：${esc(err)}</span><button type="button" class="link-btn" data-act="sync-reload">重试</button></div>` : ""}
          <div class="field span-2">
            <label for="sync-url">WebDAV 地址</label>
            <input id="sync-url" class="input" type="text" inputmode="url" value="${esc(cfg?.url || "")}" placeholder="https://dav.jianguoyun.com/dav/" autocomplete="off" spellcheck="false">
            <p class="helper">以 http:// 或 https:// 开头，例如坚果云的 WebDAV 地址。</p>
          </div>
          <div class="field">
            <label for="sync-username">用户名</label>
            <input id="sync-username" class="input" type="text" value="${esc(cfg?.username || "")}" placeholder="WebDAV 账号" autocomplete="off">
          </div>
          <div class="field">
            <label for="sync-password">应用密码</label>
            <input id="sync-password" class="input" type="password" value="" placeholder="${hasPwd ? "已保存，留空表示保留原密码" : "输入 WebDAV 应用密码"}" autocomplete="new-password">
            <p class="helper">${hasPwd ? "已加密保存密码；不修改时留空即可。" : "只在本机加密保存，不会上传或写入同步目录。"}</p>
          </div>
          <div class="field">
            <label for="sync-remote">远程目录</label>
            <input id="sync-remote" class="input" type="text" value="${esc(cfg?.remote_path || "/FinalReview/")}" placeholder="/FinalReview/" autocomplete="off" spellcheck="false">
          </div>
          <div class="field field-switch">
            <label>自动同步</label>
            <div class="sync-switch-row">
              <label class="switch"><input id="sync-auto" type="checkbox" ${cfg?.auto_sync !== false ? "checked" : ""}><span></span></label>
              <span>启动与修改后自动同步</span>
            </div>
          </div>
          <div class="form-error" id="sync-form-error" role="alert" hidden></div>
          <div class="form-actions span-2">
            <button type="submit" class="btn btn-primary" ${S.app.syncBusy ? "disabled" : ""}>${icon("save", 16)} 保存配置</button>
            <button type="button" class="btn btn-soft" data-act="sync-now" ${!configured || S.app.syncBusy ? "disabled" : ""}>${icon("refresh", 16)} ${S.app.syncBusy ? "同步中…" : "立即同步"}</button>
          </div>
        </form>`}
    <div class="sync-status-box">
      <div class="sync-status-head"><b>${icon("chart", 16)} 最近同步状态</b>${configured && !st.last_sync_at ? `<span class="chip chip-plain">等待首次同步</span>` : ""}</div>
      <dl class="kv">
        <dt>上次同步</dt><dd>${esc(formatWhen(st.last_sync_at || st.lastSyncAt))}</dd>
        <dt>同步摘要</dt><dd>${st.last_summary ? esc(String(st.last_summary)) : (configured ? "还没有同步摘要" : "保存 WebDAV 配置后可立即同步")}</dd>
        <dt>最近错误</dt><dd class="${st.last_error ? "text-danger" : ""}">${st.last_error ? esc(String(st.last_error)) : "无"}</dd>
      </dl>
      <div class="conflict-block">
        <div class="conflict-head"><span>${icon("alert", 15)} 冲突列表</span><span class="chip ${conflicts.length ? "chip-amber" : "chip-plain"}">${conflicts.length} 个</span></div>
        ${conflicts.length
          ? `<ul class="conflict-list">${conflicts.map((c, i) => `<li><span class="conflict-dot"></span><span>${esc(conflictText(c, i))}</span></li>`).join("")}</ul>
            <p class="helper">冲突文件不会被直接覆盖；请到本机数据目录或 WebDAV 远程目录核对两份文件。</p>`
          : `<p class="conflict-empty">${configured ? "暂无冲突文件。" : "配置同步后，如本地与远程同时修改同一文件，冲突会列在这里。"}</p>`}
      </div>
    </div>
  </section>`;
}

function migrationCard(): string {
  const info = S.app.migration;
  const meta = info?.meta || {};
  const imported = !!(meta.legacy_shuyuan_imported ?? meta.legacyShuyuanImported);
  const source = meta.legacy_shuyuan_source || meta.legacyShuyuanSource || "";
  const at = meta.legacy_imported_at || meta.legacyImportedAt || "";
  const filesN = meta.legacy_imported_files ?? meta.legacyImportedFiles ?? 0;
  const loginMoved = meta.legacy_login_migrated ?? meta.legacyLoginMigrated;
  const candidates: string[] = Array.isArray(info?.legacyCandidates) ? info.legacyCandidates : (Array.isArray(info?.legacy_candidates) ? info.legacy_candidates : []);
  const oldConfig = info?.oldConfigDir || info?.old_config_dir || "";
  const last = S.app.migrationLast;
  const error = S.app.migrationError;
  return `<section class="card profile-card" id="sec-migration">
    <div class="pc-head">
      <div class="card-title-row"><span class="card-ico tone-purple">${icon("folder", 20)}</span><div><p class="eyebrow">LEGACY IMPORT</p><h2>旧数苑数据导入</h2></div></div>
      <span class="chip ${imported ? "chip-green" : "chip-plain"}">${imported ? "已自动导入" : "尚未导入"}</span>
    </div>
    <p class="desc">从旧版数苑软件复制本机模板、答卷和加密登录信息。导入只复制缺失或旧文件，不会删除原来的旧数据目录。</p>
    ${info
      ? `<div class="migration-status">
          <div class="migration-status-row"><span class="status-dot ${imported ? "is-on" : ""}"></span><b>${imported ? "自动导入状态：已导入" : "自动导入状态：未发现可自动导入的旧数据"}</b></div>
          ${imported ? `<dl class="kv">
            <dt>旧数据来源</dt><dd><code class="code">${esc(source || "—")}</code></dd>
            <dt>导入时间</dt><dd>${esc(formatWhen(at))}</dd>
            <dt>导入文件</dt><dd>${esc(filesN)} 个</dd>
            <dt>登录信息</dt><dd>${loginMoved ? "已迁移本机加密登录信息" : "未迁移登录信息，可在数苑设置里重新登录"}</dd>
          </dl>` : (oldConfig ? `<p class="helper">发现旧配置目录：<code class="code">${esc(oldConfig)}</code>，可尝试手动指定其数据目录导入。</p>` : "")}
        </div>` : `<div class="empty-inline">正在检查旧数据导入状态…</div>`}
    ${candidates.length ? `<div class="candidate-block">
      <span class="candidate-title">发现这些旧数苑数据目录，点击填入：</span>
      <div class="candidate-chips">${candidates.map((p) => `<button type="button" class="chip-btn" data-act="migration-fill" data-path="${esc(p)}">${icon("folder", 14)} ${esc(p)}</button>`).join("")}</div>
    </div>` : ""}
    ${error ? `<div class="alert alert-error">${icon("alert", 17)} ${esc(error)}</div>` : ""}
    ${last ? `<div class="alert alert-ok">${icon("checkCircle", 17)} 已导入 ${esc(last.files ?? last.importedFiles ?? "—")} 个文件${last.source ? `，来源：${esc(last.source)}` : ""}。${last.loginMigrated ? "登录信息已迁移。" : ""}</div>` : ""}
    <form id="legacy-form" class="migration-form">
      <div class="field">
        <label for="legacy-path">旧数苑数据目录或上级目录</label>
        <div class="path-row">
          <input id="legacy-path" class="input" type="text" placeholder="例如 D:\\...\\shuyuan-selftraining\\data" autocomplete="off" spellcheck="false">
          <button type="submit" class="btn btn-primary btn-sm" ${S.app.migrationBusy ? "disabled" : ""}>${icon("upload", 15)} ${S.app.migrationBusy ? "导入中…" : "导入数据"}</button>
        </div>
        <p class="helper">目录里应当有 templates.json 或 papers/；其上级目录包含 data/ 也可以。</p>
      </div>
    </form>
    ${S.app.migrationError === "" && S.app.migration == null ? `<button type="button" class="btn btn-ghost btn-sm" data-act="migration-reload">${icon("refresh", 15)} 重新检测</button>` : ""}
  </section>`;
}

function updateCard(): string {
  const u = S.app.update;
  const cur = String(u?.current || S.app.info?.version || "2.0.1").replace(/^v/i, "");
  const pkg = u ? pickUpdatePackage(u, S.app.info?.platform || "") : null;
  const dl = S.app.updateDownload;
  const hasUpdate = !!u?.hasUpdate;
  return `<section class="card profile-card" id="sec-update">
    <div class="pc-head">
      <div class="card-title-row"><span class="card-ico tone-amber">${icon("download", 20)}</span><div><p class="eyebrow">UPDATE</p><h2>检查更新</h2></div></div>
      <span class="chip chip-plain">当前 v${esc(cur)}</span>
    </div>
    <p class="desc">从官方发布页读取版本清单，有新版时可下载安装包；下载完成后会校验 SHA-256。</p>
    <div class="update-actions">
      <button type="button" class="btn btn-primary btn-sm" data-act="update-check" ${S.app.updateBusy ? "disabled" : ""}>${icon("refresh", 16)} ${S.app.updateBusy ? "正在检查…" : "检查更新"}</button>
      ${u?.releaseUrl ? `<button type="button" class="btn btn-ghost btn-sm" data-act="open-url" data-url="${esc(u.releaseUrl)}">${icon("link", 15)} 打开发布页</button>` : ""}
    </div>
    ${S.app.updateError ? `<div class="alert alert-error">${icon("alert", 17)} ${esc(S.app.updateError)}</div>` : ""}
    ${u ? (hasUpdate
      ? `<div class="update-box is-new">
          <div class="update-version"><span class="update-ico">${icon("sparkles", 21)}</span><div><b>发现新版本 v${esc(String(u.latest || "").replace(/^v/i, ""))}</b><small>当前 v${esc(cur)} → 最新 v${esc(String(u.latest || "").replace(/^v/i, ""))}</small></div></div>
          ${pkg?.note ? `<p class="update-note">${esc(pkg.note)}</p>` : ""}
          <div class="btn-row">
            ${pkg?.url
              ? `<button type="button" class="btn btn-primary btn-sm" data-act="update-download" ${S.app.updateDownloading ? "disabled" : ""}>${icon("download", 15)} ${S.app.updateDownloading ? "下载中…" : "下载并校验安装包"}</button>`
              : `<span class="helper">发布页暂未提供当前平台的直接下载地址，请打开发布页获取。</span>`}
          </div>
          ${pkg?.url ? `<p class="helper update-file">${esc(pkg.fileName)}${pkg.sha256 ? " · SHA-256 " + esc(pkg.sha256.slice(0, 18)) + "…" : ""}</p>` : ""}
        </div>`
      : `<div class="update-box is-ok"><span class="update-ico">${icon("checkCircle", 21)}</span><div><b>已经是最新版本</b><small>当前 v${esc(cur)}${u.latest ? " · 清单版本 v" + esc(String(u.latest).replace(/^v/i, "")) : ""}</small></div></div>`) : ""}
    ${dl ? `<div class="download-result">
      ${icon("checkCircle", 17)}<div><b>下载完成</b><div class="code-path">${esc(dl.path || dl.file || dl.filePath || "")}</div><small>${dl.size != null ? "文件大小 " + esc(fmtBytes(dl.size)) + " · " : ""}${dl.sha256 ? "SHA-256 已校验" : "下载完成"}</small></div>
      ${dl.path || dl.file ? `<button type="button" class="btn btn-ghost btn-sm" data-act="update-open-installer" data-path="${esc(dl.path || dl.file)}">打开安装包</button>` : ""}
    </div>` : ""}
  </section>`;
}

function backupCard(): string {
  const res = S.app.backupResult;
  return `<section class="card profile-card" id="sec-backup">
    <div class="pc-head">
      <div class="card-title-row"><span class="card-ico tone-blue">${icon("save", 20)}</span><div><p class="eyebrow">BACKUP</p><h2>数据与备份</h2></div></div>
    </div>
    <p class="desc">重装系统或换设备前，可以导出一份本机学习数据备份；导入备份会恢复学习进度与数苑本地数据。</p>
    <div class="backup-actions">
      <button type="button" class="btn btn-primary btn-sm" data-act="backup-export" ${S.app.backupBusy ? "disabled" : ""}>${icon("download", 16)} ${S.app.backupBusy ? "导出中…" : "导出备份"}</button>
      <span class="helper">备份保存在本机，不会自动上传到云端。</span>
    </div>
    ${S.app.backupError ? `<div class="alert alert-error">${icon("alert", 17)} ${esc(S.app.backupError)}</div>` : ""}
    ${res ? `<div class="download-result">
      ${icon("checkCircle", 17)}<div><b>备份已导出</b><div class="code-path">${esc(res.path || res.file || res.backupPath || res.backup_path || "")}</div><small>${res.size != null ? "大小 " + esc(fmtBytes(res.size)) : "请妥善保存上面的文件"}</small></div>
    </div>` : ""}
    <form id="backup-form" class="backup-form">
      <div class="field">
        <label for="backup-path">从备份文件恢复</label>
        <div class="path-row">
          <input id="backup-path" class="input" type="text" placeholder="输入备份文件完整路径，例如 D:\\FinalReview-backup.zip" autocomplete="off" spellcheck="false">
          <button type="submit" class="btn btn-ghost btn-sm" ${S.app.restoreBusy ? "disabled" : ""}>${icon("upload", 15)} ${S.app.restoreBusy ? "恢复中…" : "导入备份"}</button>
        </div>
        <p class="helper">导入前会再次确认；建议先导出当前数据，避免覆盖后无法回退。</p>
      </div>
    </form>
  </section>`;
}

function aboutCard(): string {
  const counts = S.study ? bankCounts(S.study.bank) : null;
  return `<section class="card profile-card about-card" id="sec-about">
    <div class="about-brand">
      <span class="about-mark">${icon("graduation", 24)}</span>
      <div><p class="eyebrow">ABOUT</p><h2>FinalReview <span>v${esc(S.app.info?.version || "2.0.1")}</span></h2><p>期末冲刺 · 数苑自主训练，一体化学习台。</p></div>
    </div>
    <div class="about-stats">
      <div><b>${esc(counts?.subjects ?? 5)}</b><small>考试科目</small></div>
      <div><b>${esc(counts?.chapters ?? 36)}</b><small>章节</small></div>
      <div><b>${esc(counts?.points ?? 195)}</b><small>知识点</small></div>
      <div><b>${esc(counts?.questions ?? 276)}</b><small>精选题目</small></div>
      <div><b>${esc(counts?.formulas ?? 122)}</b><small>速记卡</small></div>
    </div>
    <dl class="kv kv-separated">
      <dt>运行平台</dt><dd>${esc(platformLabel())} · Tauri 2</dd>
      <dt>公式渲染</dt><dd>本地 KaTeX · 无 CDN 与外部字体</dd>
      <dt>数据原则</dt><dd>学习数据优先保存在本机；仅在配置 WebDAV 后按配置同步</dd>
    </dl>
    <div class="btn-row about-actions">
      <button type="button" class="btn btn-ghost btn-sm" data-act="open-url" data-url="https://github.com/yuyangu/final-review">${icon("link", 15)} 项目主页</button>
      ${S.app.infoError ? `<span class="helper">应用信息：${esc(S.app.infoError)}</span>` : ""}
    </div>
  </section>`;
}

export function renderProfile(): string {
  const info = S.app.info;
  const platform = platformLabel();
  const demo = !!S.shuyuan.boot?.demo;
  const dir = demo ? "" : (info?.dataDir || S.shuyuan.boot?.dataDir || "");
  const demoNotice = `<section class="card profile-card demo-privacy-card" id="sec-demo-privacy">
    <div class="pc-head">
      <div class="card-title-row"><span class="card-ico tone-blue">${icon("sparkles", 20)}</span><div><p class="eyebrow">OFFLINE DEMO</p><h2>离线演示 · 虚构数据</h2></div></div>
      <span class="chip chip-amber">已隔离</span>
    </div>
    <p class="desc">当前演示使用虚构账号「演示同学」、虚构模板与两条演示记录。真实的账号资料、同步配置、迁移记录、备份路径与本机目录均已隐藏；演示内的模板编辑、组卷与作答只保存在内存，不会改动真实数据或清除真实凭据。</p>
  </section>`;
  return `<div class="profile-page">
    <section class="profile-hero card">
      <div class="profile-hero-main">
        <span class="profile-avatar">${icon("graduation", 30)}</span>
        <div class="profile-hero-copy">
          <p class="eyebrow">MY SPACE · 本地优先的学习台</p>
          <h1>我的与设置。</h1>
          <p>${demo ? "当前处于离线演示模式，这里只显示虚构演示数据与版本信息。" : "账号、云同步、旧数据迁移与备份，都在这一页管好。学习进度始终先保存在你自己的设备里。"}</p>
          <div class="profile-meta">
            <span class="chip chip-blue">FinalReview v${esc(info?.version || "2.0.1")}</span>
            <span class="chip chip-plain">${icon("settings", 13)} ${esc(platform)}</span>
            ${dir ? `<span class="chip chip-plain mono-chip">${esc(dir)}</span>` : ""}
          </div>
        </div>
      </div>
      <div class="profile-hero-actions">
        <a class="btn btn-primary btn-sm" href="#/overview">${icon("overview", 16)} 回总览</a>
        <a class="btn btn-ghost btn-sm" href="#/shuyuan/build">进入数苑</a>
      </div>
    </section>
    ${demo ? `<div class="profile-demo-wrap">${demoNotice}${accountCard()}${aboutCard()}</div>` : `<div class="profile-grid">
      <div class="profile-col">
        ${accountCard()}
        ${syncCard()}
        ${migrationCard()}
      </div>
      <div class="profile-col">
        ${updateCard()}
        ${backupCard()}
        ${aboutCard()}
      </div>
    </div>`}
  </div>`;
}
