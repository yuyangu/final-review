# 期末冲刺 FinalReview

期末复习辅助安卓 App（MVP）：高等数学1 / 数字电路 / 程序设计(C) 三科的知识点速查、
刷题与错题本、复习倒计时、公式卡速记。纯 Java 原生应用，零联网、零依赖安装。

## 功能

- **首页**：三科考试倒计时（点「距考试 N 天」可改日期）+ 知识点掌握进度 + 刷题正确率 + 错题待练提醒
- **刷题**：按科目/章节刷题（单选/判断/填空），自动判分、即时解析，答错自动进错题本
- **错题本**：间隔重现调度（1 → 2 → 4 → 7 → 15 天），连对 3 次自动毕业，支持单独练/批量重练/手动标记掌握
- **速查**：18 章知识点展开阅读、勾选掌握；57 张公式卡翻转记忆（记住/忘了）

## 构建（无需 Gradle / Android Studio）

依赖本机工具链：`D:\TOOLS\android-build`（aapt2/d8/apksigner）+ JDK17 + adb。
路径不同时用环境变量覆盖：`ANDROID_BUILD_TOOLS`、`ANDROID_PLATFORM`、`JDK_BIN`、`ADB_PATH`。

```bash
python build.py          # 产出 FinalReview.apk
python build.py install  # 构建并安装到已连接设备
```

## 单元测试（桌面 JDK 直接跑，无需设备）

核心规则（判分/统计/调度/模型/JSON）全部在 `core/` 纯函数包，不依赖 Android API：

```bash
# 任意临时目录编译运行
javac -encoding UTF-8 -d %TEMP%\frtest src\com\xiaobu\finalreview\core\*.java test\SelfTest.java
java -cp %TEMP%\frtest SelfTest
```

当前 62 项断言全绿。注意 `test/` 不参与 APK 构建。

## 公式排版（LaTeX 子集）

题库里公式一律用 **LaTeX 字符串**存（与 LaTeXSnipper 等识别工具的导出格式一致，可直接粘进来），
App 端用自研轻量渲染器（`core/MathText.java` + `MathView.java`）转成原生 Spannable：

- 支持 `\frac \dfrac \sqrt ^{} _{} \mathrm \overline \int \sum \lim`、希腊字母、
  `\to \le \ge \oplus \sim \approx \Rightarrow \Leftrightarrow \pm \cdot \times`
- 上下标用 Superscript/SubscriptSpan；分数用自定义 ReplacementSpan（分子/分母各一个
  StaticLayout，中间画分数线），所以 `\frac{x^{2}}{2}` 这种嵌套也正确
- 不依赖 WebView / MathJax，离线可用，包体只涨约 8 KB
- 未识别的反斜杠序列原样保留（C 语言的 `\0`、`\n` 不会被吞）

改题库公式后跑一次 `python tools/latexify_bank.py` 可批量规范（脚本幂等）。

## 真机 UI 回归工具

`test/ui_drive.py` 按**文本**找控件中心再点击（不依赖硬编码坐标），用于稳定的真机回归：

```bash
python test/ui_drive.py dump              # 列出当前屏幕全部文本与坐标
python test/ui_drive.py tap 刷题          # 点第一个含“刷题”的控件
python test/ui_drive.py tap "C. 3"        # 点选项
python test/ui_drive.py swipe 1900 800    # 滚动
python test/ui_drive.py shot fr_xxx       # 截图到 shots/
python test/ui_drive.py restart           # 重启应用
```

## 数据与持久化

- 题库：`assets/bank.json` 随 APK 分发（3 科 / 18 章 / 90 知识点 / 57 公式卡 / 119 题）
- 学习状态（内部存储，改一次落一次盘）：
  - `progress.json`：知识点掌握、公式卡记忆次数、答题统计、自定义考试日期
  - `wrongbook.json`：错题记录（答错次数/连对/下次重现时间/是否毕业）
- 换自己的资料：替换 `assets/bank.json`（结构照抄现有格式，字段 id 全局唯一）重新构建即可

## 目录结构

```
AndroidManifest.xml   单 Activity，无网络权限，NoActionBar 主题
build.py              手工构建管线 aapt2 → javac → d8 → zipalign → apksigner
assets/bank.json      题库内容
src/.../core/         纯函数：Json 解析、Model、Judge 判分、Srs 调度、Stats 统计
src/.../*.java        Android 层：MainActivity(4 Tab)、Store、Ui、四个页面
test/SelfTest.java    桌面单测（62 项断言）
shots/                真机验证截图
```
