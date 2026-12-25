# FinalReview v2.0.3 · 期末冲刺 × 数苑自主训练

一套 **Tauri 2 + Rust + Vite/TypeScript** 代码，产出 Windows 桌面端与 Android 移动端。
把原「期末冲刺 FinalReview」和本机网页版「数苑 · 自主训练」合进同一个 App，并把课程作业导入与作答收进同一处；明亮蓝白 / 暗色深蓝两套界面（默认跟随系统自动切换），手机底栏 / 电脑侧栏（总览 / 期末 / 数苑 / 作业 / 我的）。

## 功能

- **明暗主题 · 跟随系统**：用 `prefers-color-scheme` 自动切换，系统改深浅色后页面实时换肤、无需重启；语义色板覆盖所有页面、弹窗、表单、公式与学习状态色。首屏内联脚本同步着色防白闪；Windows 同步窗口与 WebView2 背景色，Android 同步状态栏/导航栏图标、WebView 背景与冷启动窗口背景，并关闭 WebView 算法暗化避免二次反色。
- **总览**：五科考试倒计时与自定义考期、掌握进度、正确率、错题待练、速记进度、数苑最近草稿、WebDAV 同步状态、快捷入口。
- **期末（五科 · 速查 / 刷题 / 错题 / 速记）**：高等数学、数字电路、程序设计(C)、大学英语、软件工程专业导读；36 章、195 知识点、276 题、122 速记卡。选择/判断/填空自动判分，简答题对照参考答案自评；答错自动进错题本，SRS 间隔 1→2→4→7→15 天、连对 3 次毕业，支持手动掌握与错题重练；闪卡翻面、记住/忘了。
- **数苑（组卷 / 记录 / 模板 / 设置）**：学号密码登录（RSA + App userPost 回退）、记住账号、HAR/token 导入、离线演示；模板 CRUD/复制；按模板真实组卷；单选/填空/解答作答、公式按钮与实时预览、作答图片（每题 ≤6 张 / ≤8 MB，仅存本机）、草稿自动保存、提交与逐题解析、训练记录与详情。
- **离线演示脱敏与隔离**：演示使用虚构账号「演示同学」（DEMO-0001）、虚构模板与两条演示记录，不出现真实姓名、学号、学院/班级、头像、真实训练历史或真实模板名；演示模式不读取真实本地模板/试卷/记录/保存的账号，演示内新增修改模板、组卷作答只在内存生效，不写入真实数据，也不清除真实凭据。
- **作业（作业中心 / 导入 / 作答）**：把老师布置的课程作业导进来按题练习。三种导入方式：本地文件（docx / pdf / md / txt / html / json / har，单文件 ≤32MB，本机解析不上传，docx 走 OOXML、pdf 走内容流 + ToUnicode 映射，扫描版 PDF 明确提示改用粘贴）、粘贴文本（按「1. / 第 N 题 / （N）」拆题，识别【答案：C】【答案】C.…等行内答案，兼容「第 N 题 · 解答题 / 题目 / 标准答案 / 解析」与编程题的【问题描述】+ 参考代码）、在线平台（App 内直接登录：雨课堂、学习通用 Cookie 校验登录；U校园支持学号/手机号 + 密码登录，也可粘贴 Cookie；知到用知到 App 扫码登录。登录成功后显示头像/昵称/学号等个人信息并读取课程列表，再选课程或粘贴作业页面链接抓取题面；会话仅在本次运行内有效，不落盘；CourseGrading 为校内系统暂不支持，引导改用本地或粘贴）。导入先进草稿：题干、选项、答案、解析、题型、截止时间都能逐题改，识别不到的可手工补；保存后选择/判断/填空自动判分、解答与编程题对照参考答案自评，支持题号导航、单题重做、整体重置；答错的题可一键加入期末错题本走同一套 SRS。
- **错题回流**：数苑已提交/解析页每题可「加入错题本」，保存题干/选项/答案/解析/作答图片快照，自动按课程名映射五科（识别不了可选五科），进入 FinalReview 统一错题本按同一套 SRS 离线重练。
- **公式**：本地 KaTeX（无 CDN/外部字体）；支持相邻公式、花括号内误插 `$`、`\(...\)` / `\[...\]`、未闭合实时预览、递归 `\root`、常见嵌套函数与粘连命令兼容；期末题库公式统一用 KaTeX。
- **WebDAV 同步（明文）**：通用 WebDAV（坚果云可用），同步期末学习数据 + 数苑模板/草稿/试卷/作答图片；启动/回前台自动同步 + 改动后延迟上传 + 手动同步。集合 3-way 合并/新增取并集、单条记录取更新时间较新者、同一草稿两边都改保留「冲突副本」，不静默覆盖。**学校账号密码、token、HAR、WebDAV 密码永不上传**，只存本机安全存储。
- **我的**：账号、WebDAV 配置、旧数苑数据导入、备份导出/恢复（不含凭据）、检查更新、关于。
- **迁移**：Android 旧版 FinalReview `progress.json`/`wrongbook.json` 自动迁移；桌面首次启动自动把相邻 `shuyuan-selftraining/data` 的模板、试卷/草稿、图片与 `~/.shuyuan-campus` 登录配置/token 复制进新 App 并尝试迁移 DPAPI 加密凭证，旧目录原封不动；也可在「我的」手动填旧目录导入。

## 已构建产物（dist/）

- `FinalReview_2.0.3_x64-setup.exe`：Windows NSIS 安装包（x64，未代码签名）
- `FinalReview_2.0.3_windows_x64.zip`：Windows 绿色便携 zip
- `FinalReview.apk`：Android arm64 签名 APK（包名沿用 `com.xiaobu.finalreview` 与原签名，可覆盖升级）
- `version.json`：更新清单（根目录同内容；下载地址指向正式 Release `v2.0.3`）
- `release_note.txt`：本版发布说明（与 GitHub Release 正文、应用内更新弹窗同源）

Windows 未做代码签名，可能提示“未知发布者”，选「仍要运行」即可；Windows 11 自带 WebView2，旧系统需安装 Microsoft Edge WebView2 Runtime。同步内容为明文，只靠网盘账号权限保护。

## 构建

依赖：Node 24、Rust（本机 `x86_64-pc-windows-gnu` + w64devkit MinGW GCC）、JDK 17、Android SDK（platform 36 / 37.0 + build-tools 36.0.0 / 37.0.0）、NDK r27c、Gradle wrapper。

```bat
python scripts\build_release.py windows
python scripts\build_release.py android
python scripts\build_release.py manifest
```

或手动：

```bash
npm run build
cd src-tauri && cargo build --release --features tauri/custom-protocol
cd .. && npx tauri bundle --bundles nsis --ci
npx tauri android build --apk --target aarch64 --ci
```

Android 签名从仓库外 `%USERPROFILE%\.finalreview\keystore.properties` 读取，不进 Git。本机 w64devkit 已补 `libgcc_eh.a`，NDK bin 已补 GNU `dlltool/as/ld` 供 Tauri Android 的 host 构建脚本使用（脚本 `ensure_tools` 会自动补齐）。Gradle wrapper 当前使用本地 `D:/TOOLS/gradle-9.9.2-bin.zip`（校园网 services.gradle.org 超时，由腾讯镜像下载）。

## 测试

```bash
cd src-tauri && cargo test --lib          # Rust：迁移、判分/SRS、作业解析（docx/pdf/html/md/JSON）、在线连接器、数苑 demo/图片/凭证/HAR/RSA、WebDAV mock 全链路与冲突合并
npm run build                            # 前端 tsc + Vite
```

验收：Rust 单元测试（57 项，含作业解析、在线平台域名白名单、U校园加密向量、知到扫码字段解析、Cookie 匹配与演示隔离）+ 前端 mock 浏览器 E2E（71/71，1280px 与 390px）+ 真实 Windows 发布版 WebView2 E2E + Android 真机安装验收（离线演示组卷/作答/提交/解析、加入错题本，并确认演示界面不出现真实用户信息、真实数据不被改写）。

## 数据与安全

- Windows：`%APPDATA%\com.xiaobu.finalreview\`；Android：应用私有数据目录（覆盖升级保留旧数据，首次启动自动迁移旧 `progress.json`/`wrongbook.json`）。
- 凭据：Windows DPAPI；Android Keystore（`SecretBox.kt`，AES-GCM）；WebDAV 密码同在本机保险箱。备份 zip 不含凭据。
- 仓库不保存签名密钥与口令；旧 `legacy-v1/build.py` 已去除硬编码口令。

## 目录

```text
src/                 统一 Web 前端（Vite + TS，无框架）
  views/             shell / overview / finals / shuyuan / assignments / profile
  math.ts            本地 KaTeX 渲染与公式预览/插入
public/vendor/katex  本地 KaTeX 0.16.11 资源与字体
src-tauri/           Tauri 2 Rust 核心
  src/lib.rs         入口与通用命令注册
  src/study_impl.rs  期末题库/判分/SRS/统计/迁移/数苑快照错题
  src/shuyuan.rs + shuyuan_api.rs  数苑业务与平台接口
  src/assignments.rs               作业存储 / 草稿归一 / 判分 / 自评 / 重置
  src/assign_parse.rs              本地文档解析（docx/pdf/md/txt/html/json/har）与题面拆题
  src/assign_online.rs             在线学习平台连接器与域名白名单
  src/sync.rs + sync_engine.rs     WebDAV 与语义合并/冲突副本
  src/secrets.rs/storage.rs/migration.rs/backup.rs/update.rs
  gen/android/       Android 工程（含 SecretBox.kt / Platform.kt 与 release 签名配置）
assets/bank.json     期末五科题库（Rust include_str 内嵌）
legacy-v1/           旧 Java Android 工程、旧 APK 与说明（只作历史/回滚参考）
scripts/build_release.py  双端构建 + 清单生成
dist/                最终安装包 / APK / version.json
```

## 已知范围

- 实际构建验收 Android arm64 与 Windows x64；iOS/macOS/Linux 保留 Tauri 跨平台工程结构，未出包。
- 外观固定跟随系统（明亮 / 暗色自动切换），不提供应用内手动切换开关。
- 真实数苑仅完成接口移植、纯函数/离线演示与本地数据验收；没有用真实账号提交试卷（避免动账号记录）。
- 更新检查清单已含 windows 与 android 产物信息并兼容旧 Android 字段；正式发 Release 后生效。
