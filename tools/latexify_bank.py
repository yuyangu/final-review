#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""把 bank.json 中高数题目/选项/解析、数学与数字电路公式卡改成 LaTeX 子集标记。

只改指定字段，其余原样保留；幂等（重复执行结果一致）。
LaTeX 子集：\\frac \\dfrac \\sqrt ^{} _{} \\mathrm \\overline \\lim \\int \\sum
希腊字母、\\to \\le \\ge \\oplus \\sim \\approx \\Rightarrow \\Leftrightarrow \\pm \\cdot \\times \\cdots
"""
import io
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BANK = os.path.join(ROOT, "assets", "bank.json")

Q = {
    # ---- 高数 第1章 ----
    "m1-q1": dict(
        stem=r"\lim_{x\to 0}\dfrac{\sin 3x}{x} = ",
        opts=["0", "1", "3", r"\dfrac{1}{3}"],
        exp=r"\sin 3x\sim 3x，故极限为 3。"),
    "m1-q2": dict(
        stem=r"\lim_{x\to\infty}(1+\dfrac{2}{x})^{x} = ",
        opts=["e", r"e^{2}", "2e", "1"],
        exp=r"(1+\dfrac{2}{x})^{x} 是 1^{\infty} 型，凑第二个重要极限得 e^{2}。"),
    "m1-q3": dict(
        stem=r"x\to 0 时，1-\cos x 与 \dfrac{x^{2}}{2} 是等价无穷小。",
        exp=r"1-\cos x\sim\dfrac{x^{2}}{2}。"),
    "m1-q4": dict(
        stem=r"f(x)=\sin\dfrac{1}{x} 在 x=0 处的间断点是"),
    "m1-q5": dict(
        stem=r"\lim_{x\to 0}\dfrac{\tan 2x}{\sin 5x} = ",
        exp=r"\tan 2x\sim 2x，\sin 5x\sim 5x，\dfrac{2x}{5x}=\dfrac{2}{5}。"),
    "m1-q8": dict(
        stem=r"\lim_{n\to\infty}(1+\dfrac{1}{n})^{n} = "),
    # ---- 高数 第2章 ----
    "m2-q1": dict(
        stem=r"f(x)=x^{2} 在 x=1 处的导数 = ",
        exp=r"f'=2x，f'(1)=2。"),
    "m2-q2": dict(
        stem=r"y=\ln 3x 的导数 y' = ",
        opts=[r"\dfrac{1}{3x}", r"\dfrac{3}{x}", r"\dfrac{1}{x}", "3x"],
        exp=r"(\ln 3x)'=\dfrac{3}{3x}=\dfrac{1}{x}。"),
    "m2-q3": dict(
        stem=r"y=e^{2x} 的导数 = ",
        opts=[r"e^{2x}", r"2e^{2x}", r"\dfrac{e^{2x}}{2}", r"2x\,e^{2x}"],
        exp="链式法则：外层 e^{u} 导数不变，内层 (2x)'=2。"),
    "m2-q6": dict(
        stem=r"y=\sin x，则 \mathrm{d}y = ",
        exp=r"\mathrm{d}y=f'(x)\mathrm{d}x=\cos x\,\mathrm{d}x。"),
    "m2-q7": dict(
        stem=r"(x\sin x)' = ",
        opts=[r"\sin x+x\cos x", r"\cos x", r"\sin x", r"x\cos x"],
        exp=r"乘积法则：(uv)'=u'v+uv'=1\cdot\sin x+x\cos x。"),
    "m2-q8": dict(
        stem=r"参数方程 x=t^{2}, y=t^{3}，则 \dfrac{\mathrm{d}y}{\mathrm{d}x} = ",
        exp=r"\dfrac{\mathrm{d}y}{\mathrm{d}x}=\dfrac{y'(t)}{x'(t)}=\dfrac{3t^{2}}{2t}=\dfrac{3t}{2}。"),
    # ---- 高数 第3章 ----
    "m3-q1": dict(
        stem=r"罗尔定理的结论是存在 \xi 使",
        opts=[r"f(\xi)=0", r"f'(\xi)=0", r"f''(\xi)=0", r"f'(\xi)=1"]),
    "m3-q2": dict(
        stem=r"拉格朗日中值定理：f(b)-f(a) = ",
        opts=[r"f'(\xi)(b-a)", r"f'(\xi)(b+a)", r"f(\xi)(b-a)", r"f'(a)(b-a)"],
        exp=r"标准形式 f(b)-f(a)=f'(\xi)(b-a)，\xi\in(a,b)。"),
    "m3-q4": dict(
        stem=r"y=x^{3}-3x 的极大值点在",
        exp=r"y'=3x^{2}-3=0 得 x=\pm 1；y''=6x，x=-1 时 y''=-6<0 为极大。"),
    "m3-q5": dict(
        stem=r"y=x^{2} 在全体实数上是凹（下凸）的，因为 y'' = ",
        exp=r"y''=2>0，曲线下凸。"),
    "m3-q6": dict(
        stem=r"曲线 y=\dfrac{1}{x} 的垂直渐近线是",
        exp=r"x\to 0 时 |y|\to\infty，故 x=0 是垂直渐近线；y=0 是水平渐近线。"),
    # ---- 高数 第4章 ----
    "m4-q1": dict(
        stem=r"\int x^{3}\,\mathrm{d}x = ",
        opts=[r"x^{4}+C", r"\dfrac{x^{4}}{4}+C", r"3x^{2}+C", r"\dfrac{x^{3}}{3}+C"],
        exp="幂函数积分：指数加 1 作分母。"),
    "m4-q2": dict(
        stem=r"\int \dfrac{1}{x}\,\mathrm{d}x = ",
        opts=[r"\ln x+C", r"\ln|x|+C", r"\dfrac{1}{x^{2}}+C", r"-\dfrac{1}{x^{2}}+C"],
        exp="被积函数定义域含负数，绝对值不能丢。"),
    "m4-q3": dict(
        stem=r"\int e^{x}\,\mathrm{d}x = ",
        exp=r"e^{x} 是自己的原函数。"),
    "m4-q4": dict(
        stem=r"\int \cos x\,\mathrm{d}x = ",
        opts=[r"\sin x+C", r"-\sin x+C", r"\cos x+C", r"\tan x+C"],
        exp=r"对 \sin x 求导还原出 \cos x。"),
    "m4-q5": dict(
        stem=r"计算 \int x e^{x}\,\mathrm{d}x 应使用",
        exp=r"取 u=x、\mathrm{d}v=e^{x}\mathrm{d}x，用分部积分。"),
    "m4-q6": dict(
        stem=r"\int \sec^{2}x\,\mathrm{d}x = ",
        exp=r"(\tan x)'=\sec^{2}x。"),
    # ---- 高数 第5章 ----
    "m5-q1": dict(
        stem=r"\int_{0}^{1} x^{2}\,\mathrm{d}x = ",
        exp=r"\left[\dfrac{x^{3}}{3}\right]_{0}^{1}=\dfrac{1}{3}。"),
    "m5-q2": dict(
        stem=r"\int_{0}^{\pi} \sin x\,\mathrm{d}x = ",
        exp=r"[-\cos x]_{0}^{\pi}=-(-1)-(-1)=2。"),
    "m5-q3": dict(
        stem=r"\dfrac{\mathrm{d}}{\mathrm{d}x}\int_{0}^{x}\cos t\,\mathrm{d}t = ",
        exp="变限积分求导：被积函数在上限处的值。"),
    "m5-q4": dict(
        stem=r"定积分换元积分时必须同时更换上下限。"),
    "m5-q5": dict(
        stem=r"直线 y=x\ (0\leq x\leq 1) 与 x 轴围成的面积 = ",
        exp=r"三角形面积 \dfrac{1}{2}，即 \int_{0}^{1}x\,\mathrm{d}x=\dfrac{1}{2}。"),
    "m5-q6": dict(
        stem=r"曲线 y=f(x) 绕 x 轴旋转一周的体积 V = ",
        opts=[r"\pi\int f\,\mathrm{d}x", r"\pi\int f^{2}\,\mathrm{d}x",
              r"2\pi\int f\,\mathrm{d}x", r"\int f^{2}\,\mathrm{d}x"],
        exp="圆盘法：每个截面是半径 f(x) 的圆。"),
    "m5-q7": dict(
        stem=r"\int_{1}^{e}\dfrac{1}{x}\,\mathrm{d}x = ",
        exp=r"[\ln x]_{1}^{e}=\ln e-\ln 1=1。"),
    # ---- 高数 第6章 ----
    "m6-q1": dict(
        stem=r"方程 y''+y=0 的通解是",
        opts=[r"C_{1}\cos x+C_{2}\sin x", r"C e^{x}",
              r"C_{1}e^{x}+C_{2}e^{-x}", r"C\cos x"],
        exp=r"特征方程 r^{2}+1=0，r=\pm i 为共轭复根，\alpha=0，\beta=1。"),
    "m6-q2": dict(
        stem=r"微分方程 y'=2xy 的通解是",
        opts=[r"y=C e^{x^{2}}", "y=2x+C", r"y=C e^{2x}", r"y=x^{2}+C"],
        exp=r"分离变量 \dfrac{\mathrm{d}y}{y}=2x\,\mathrm{d}x，积分得 \ln y=x^{2}+C_{1}。"),
    "m6-q3": dict(
        stem=r"一阶线性方程 y'+P(x)y=Q(x) 当 Q=0 时是可分离变量的齐次方程。"),
    "m6-q4": dict(
        stem=r"y''-y=0 的通解 y = （用 C_{1}、C_{2} 表示）",
        exp=r"特征方程 r^{2}-1=0，r=\pm 1，两个不同实根。"),
    "m6-q5": dict(
        stem=r"(x+1)y'=y 的通解是",
        opts=[r"y=C(x+1)", "y=x+C", r"y=C e^{x}", r"y=\ln(x+1)+C"],
        exp=r"分离变量 \dfrac{\mathrm{d}y}{y}=\dfrac{\mathrm{d}x}{x+1}，\ln y=\ln(x+1)+C_{1}。"),
}

F = {
    # ---- 高数公式卡 ----
    "m1-f1": r"\lim_{x\to 0}\dfrac{\sin x}{x}=1；\lim_{x\to\infty}(1+\dfrac{1}{x})^{x}=e",
    "m1-f2": r"\sin x\sim x；\tan x\sim x；1-\cos x\sim\dfrac{x^{2}}{2}；\ln(1+x)\sim x；e^{x}-1\sim x；(1+x)^{\alpha}-1\sim\alpha x",
    "m1-f3": r"\lim_{x\to x_{0}}f(x)=f(x_{0})\ \Leftrightarrow\ f 在 x_{0} 连续",
    "m1-f4": r"g(x)\leq f(x)\leq h(x)，且 g、h 极限同为 A\ \Rightarrow\ f 的极限也是 A",
    "m2-f1": r"f'(x_{0})=\lim_{h\to 0}\dfrac{f(x_{0}+h)-f(x_{0})}{h}",
    "m2-f2": r"(uv)'=u'v+uv'；\left(\dfrac{u}{v}\right)'=\dfrac{u'v-uv'}{v^{2}}",
    "m2-f3": r"(e^{x})'=e^{x}；(\ln x)'=\dfrac{1}{x}；(\sin x)'=\cos x；(\cos x)'=-\sin x；(\tan x)'=\sec^{2}x；(x^{a})'=ax^{a-1}",
    "m2-f4": r"\mathrm{d}y=f'(x)\mathrm{d}x；f(x_{0}+\Delta x)\approx f(x_{0})+f'(x_{0})\Delta x",
    "m3-f1": r"f(b)-f(a)=f'(\xi)(b-a)，\xi\in(a,b)",
    "m3-f2": r"f'(x_{0})=0 且两侧 f' 变号 \Rightarrow x_{0} 是极值点；f''(x_{0})>0 极小，f''(x_{0})<0 极大",
    "m3-f3": r"k=\lim_{x\to\infty}\dfrac{f(x)}{x}，b=\lim_{x\to\infty}[f(x)-kx]，渐近线 y=kx+b",
    "m4-f1": r"\int x^{a}\mathrm{d}x=\dfrac{x^{a+1}}{a+1}+C；\int\dfrac{1}{x}\mathrm{d}x=\ln|x|+C；\int e^{x}\mathrm{d}x=e^{x}+C；\int\cos x\,\mathrm{d}x=\sin x+C；\int\sin x\,\mathrm{d}x=-\cos x+C",
    "m4-f2": r"\int u\,\mathrm{d}v=uv-\int v\,\mathrm{d}u",
    "m4-f3": r"x\,\mathrm{d}x=\dfrac{1}{2}\mathrm{d}(x^{2})；\dfrac{\mathrm{d}x}{x}=\mathrm{d}(\ln x)；e^{x}\mathrm{d}x=\mathrm{d}(e^{x})；\cos x\,\mathrm{d}x=\mathrm{d}(\sin x)",
    "m4-f4": r"\sqrt{a^{2}-x^{2}}\to x=a\sin t；\sqrt{a^{2}+x^{2}}\to x=a\tan t；\sqrt{x^{2}-a^{2}}\to x=a\sec t",
    "m5-f1": r"\int_{a}^{b}f(x)\mathrm{d}x=F(b)-F(a)",
    "m5-f2": r"\left[\int_{a}^{x}f(t)\mathrm{d}t\right]'=f(x)；\left[\int_{a}^{g(x)}f(t)\mathrm{d}t\right]'=f(g(x))\cdot g'(x)",
    "m5-f3": r"绕 x 轴：V=\pi\int_{a}^{b}f^{2}(x)\mathrm{d}x",
    "m6-f1": r"y'+P(x)y=Q(x)\ \Rightarrow\ y=e^{-\int P\mathrm{d}x}\left[\int Q\,e^{\int P\mathrm{d}x}\mathrm{d}x+C\right]",
    "m6-f2": r"y''+py'+qy=0\ \Leftrightarrow\ r^{2}+pr+q=0",
    "m6-f3": r"y'=f(x)g(y)\ \Rightarrow\ \int\dfrac{\mathrm{d}y}{g(y)}=\int f(x)\mathrm{d}x",
    # ---- 数字电路公式卡 ----
    "d1-f1": r"每 4 位一组：1010=A，1011=B，1100=C，1101=D，1110=E，1111=F",
    "d1-f2": r"G(i)=B(i+1)\oplus B(i)（相邻位异或，最高位直接抄）",
    "d1-f3": r"补码 = 反码 + 1；符号位 1 表示负数",
    "d2-f1": r"(A\cdot B)'=A'+B'；(A+B)'=A'\cdot B'",
    "d2-f2": r"A+AB=A；A+A'B=A+B；AB+A'B=B",
    "d2-f3": r"A\oplus B=A'B+AB'；A\oplus A=0；A\oplus 1=A'",
    "d3-f1": r"S=A\oplus B\oplus C_{i}；C_{o}=AB+C_{i}(A\oplus B)",
    "d3-f2": r"74LS138 输出低电平有效，F=\sum m(i) 用与非门对 \overline{Y_{i}} 求反实现",
    "d3-f3": r"Y=A_{1}'A_{0}'D_{0}+A_{1}'A_{0}D_{1}+A_{1}A_{0}'D_{2}+A_{1}A_{0}D_{3}",
    "d4-f1": r"Q^{n+1}=JQ'+K'Q",
    "d4-f2": r"Q^{n+1}=D",
    "d4-f3": r"Q^{n+1}=T\oplus Q",
    "d5-f1": r"n 个触发器最多构成模 2^{n} 计数器",
    "d5-f2": r"所需触发器个数 n\geq\log_{2}N（取整数）",
    "d5-f3": r"清零法：计到 N 时 \overline{CR}=0 异步清零；置数法：计到 N-1 时同步置入 0",
    "d6-f1": r"T\approx 0.7(RA+2RB)C",
    "d6-f2": r"正向阈值 V_{T+}=\dfrac{2}{3}V_{CC}；负向阈值 V_{T-}=\dfrac{1}{3}V_{CC}",
    "d6-f3": r"q=\dfrac{RA+RB}{RA+2RB}",
}


def main():
    with io.open(BANK, encoding="utf-8") as f:
        bank = json.load(f)

    hit = 0
    for q in bank["questions"]:
        patch = Q.get(q["id"])
        if not patch:
            continue
        for k, v in patch.items():
            q[k] = v
        hit += 1

    fhit = 0
    for ch in bank["chapters"]:
        for fm in ch.get("formulas", []):
            body = F.get(fm["id"])
            if body is not None:
                fm["body"] = body
                fhit += 1

    with io.open(BANK, "w", encoding="utf-8", newline="\n") as f:
        json.dump(bank, f, ensure_ascii=False, indent=2)
        f.write("\n")

    print("题目改写 %d 条，公式卡改写 %d 条" % (hit, fhit))


if __name__ == "__main__":
    main()
