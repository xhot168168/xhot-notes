#!/usr/bin/env python3
"""生成 README 的配图：顶部动画 hero.svg，三个功能 features.svg，三个下载按钮。

    python3 design/readme/build.py [安装包所在目录]

截图来自 `cargo run --release --example demo`，settings.png 底下露出的半行「显示器」抹掉了，免得带上设备名。
改了界面就重拍，放回本目录再运行。
给了安装包目录就按实际大小重画下载按钮。
"""

import base64
import io
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
OUT = HERE.parent.parent / "assets/readme"
FONT = "-apple-system,BlinkMacSystemFont,Segoe UI,PingFang SC,Microsoft YaHei,sans-serif"
# 桌面壁纸的两端、白字、次要的字、标签上的主题色、下载箭头。
SKY, WHITE, SOFT, ACCENT, TINT = ("#2B6470", "#12313A"), "#FFFFFF", "#C4DADB", "#2F8080", "#8FD0CC"
# 截图里面板两侧留的空，单位是截图像素。
SIDE, PANEL = 72, (960, 816)
# XHot 的轮廓，和 assets/brand/logo.svg 一样。
FLAME = (
    '<path fill="#fff" d="M512 940C322 940 180 812 180 636 180 500 268 440 262 306 260 272 290 260 314 284 346 318 380 350 '
    '410 372 462 322 494 240 480 138 476 98 508 78 538 104 640 200 668 298 732 378 792 452 844 522 844 636 844 812 702 940 512 940Z"/>'
    '<g fill="none" stroke="#000"><circle cx="376" cy="640" r="70" stroke-width="54"/>'
    '<path d="M556 592H716M556 688H656" stroke-width="60" stroke-linecap="round"/></g>'
)
NOTE = "<!-- 由 design/readme/build.py 生成，请改脚本，不要直接改这里。 -->"


def picture(name: str, width: int, box: tuple = (0, 0, *PANEL)) -> str:
    """裁出面板里的一块（从面板左上角算起），压成适合网页的大小。"""
    shot = Image.open(HERE / f"{name}.png").convert("RGBA")
    left, top, right, bottom = box
    shot = shot.crop((SIDE + left, top, SIDE + right, bottom))
    shot = shot.resize((width, round(width * (bottom - top) / (right - left))), Image.LANCZOS)
    data = io.BytesIO()
    shot.quantize(256, method=Image.Quantize.FASTOCTREE).save(data, "PNG", optimize=True)
    return "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()


def sky(height: int) -> str:
    """整张图就是一块桌面。自带底色，GitHub 的浅色深色页面上都看得清。"""
    return (
        f'<linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop stop-color="{SKY[0]}"/>'
        f'<stop offset="1" stop-color="{SKY[1]}"/></linearGradient>'
        f'<clipPath id="desk"><rect width="1200" height="{height}" rx="26"/></clipPath>'
    )


def animate(attribute: str, values: list, times: list, tag: str = "animate") -> str:
    ease = ";".join(["0.3 0 0.1 1"] * (len(times) - 1))
    return (
        f'<{tag} attributeName="{attribute}" dur="8s" begin="-3s" repeatCount="indefinite" calcMode="spline" '
        f'keyTimes="{";".join(map(str, times))}" keySplines="{ease}" values="{";".join(map(str, values))}"/>'
    )


def hero() -> str:
    """整张图是屏幕顶部：刘海先探头，再展开成面板，标题从刘海落到标签上，和程序里一样。

    从展开着的时候开始放，第一眼就看得到面板。不放动画的地方看到的是展开后的样子，所以每个元素写的都是那时的值。
    """
    height, cx = 560, 836
    # 收着、探头、展开时的宽、高、圆角。
    rest, peek, full = (190, 30, 11), (300, 34, 12), (520, 442, 26)
    times = [0, 0.13, 0.17, 0.27, 0.32, 0.84, 0.88, 1]

    def through(attribute, a, b, c):
        return animate(attribute, [a, a, b, b, c, c, a, a], times)

    left = [cx - w / 2 for w, _, _ in (rest, peek, full)]
    # 上面多画一截藏在屏幕外，只露出底部两个圆角。
    size = f'x="{left[2]}" y="-40" width="{full[0]}" height="{full[1] + 40}" rx="{full[2]}"'
    moving = (
        f"<rect {size}>" + through("x", *left) + through("width", rest[0], peek[0], full[0])
        + through("height", rest[1] + 40, peek[1] + 40, full[1] + 40)
        + through("rx", rest[2], peek[2], full[2]) + "</rect>"
    )
    show = animate("opacity", [0, 0, 1, 1, 0, 0], [0, 0.302, 0.335, 0.83, 0.85, 1])
    peeking = animate("opacity", [0, 0, 1, 1, 0, 0], [0, 0.14, 0.17, 0.27, 0.285, 1])
    # 标签上「今日计划」的位置，从截图里量的。
    start, end = (cx + peek[0] / 2 - 66, 22, 13), (left[2] + 102, 65, 15.2)
    fly = [0, 0.27, 0.3, 1]
    title = (
        f'<text x="{end[0]}" y="{end[1]}" font-size="{end[2]}" font-weight="500" fill="{ACCENT}" opacity="0">今日计划'
        + "".join(animate(name, [a, a, b, b], fly) for name, a, b in zip(("x", "y", "font-size"), start, end))
        + animate("fill", [WHITE, WHITE, ACCENT, ACCENT], fly)
        + animate("opacity", [0, 0, 1, 1, 0, 0], [0, 0.14, 0.17, 0.33, 0.345, 1]) + "</text>"
    )
    path = "980 440;980 440;856 14;856 14;1130 500;1130 500;980 440"
    mouse = (
        '<g transform="translate(1130 500)"><path d="M0 0v25l6.4-5.6 4.4 10 4.6-2-4.4-9.8 8.6-.8z" fill="#fff" stroke="#111" stroke-width="1.8" stroke-linejoin="round"/>'
        '<animateTransform attributeName="transform" type="translate" dur="8s" begin="-3s" repeatCount="indefinite" calcMode="spline" '
        f'keyTimes="0;0.04;0.14;0.7;0.82;0.94;1" keySplines="{";".join(["0.4 0 0.2 1"] * 6)}" values="{path}"/></g>'
    )
    return f"""<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="{height}" viewBox="0 0 1200 {height}" role="img" aria-labelledby="title desc">
<title id="title">XHot Notes：住在屏幕刘海里的笔记</title>
<desc id="desc">动画：鼠标移到屏幕顶部的刘海上，刘海先露出 XHot 和笔记标题，再展开成一块笔记面板；鼠标移开，面板收回刘海。</desc>
{NOTE}
<style>.still{{display:none}}@media (prefers-reduced-motion:reduce){{.moving{{display:none}}.still{{display:inline}}}}</style>
<defs>
{sky(height)}
<clipPath id="grown">{moving}</clipPath>
<clipPath id="open"><rect {size}/></clipPath>
<image id="panel" x="{left[2]}" y="0" width="{full[0]}" height="{full[1]}" xlink:href="{picture("panel", 1040)}"/>
</defs>
<g clip-path="url(#desk)" font-family="{FONT}">
<rect width="1200" height="{height}" fill="url(#sky)"/>
<g id="words">
<text x="64" y="232" font-size="68" font-weight="700" fill="{WHITE}">XHot Notes</text>
<text x="66" y="296" font-size="32" font-weight="600" fill="{TINT}">住在屏幕刘海里的笔记</text>
<text x="66" y="360" font-size="24" fill="{SOFT}">鼠标移上去就展开，</text>
<text x="66" y="396" font-size="24" fill="{SOFT}">记完再收回去。</text>
<text x="66" y="500" font-size="20" fill="{SOFT}">macOS · Windows</text>
</g>
<g class="moving"><g fill="#000">{moving}</g>
<g clip-path="url(#grown)"><g>{show}<use xlink:href="#panel"/></g>
<g opacity="0">{peeking}<g transform="translate({left[1] + 13} 7) scale(0.0205)">{FLAME}</g></g>{title}</g>{mouse}</g>
<g class="still" clip-path="url(#open)"><use xlink:href="#panel"/></g>
</g>
</svg>
"""


def features() -> str:
    # 每张只放大和这个功能有关的一块，缩到网页里也看得清。
    cards = [
        ("shelf", (0, 416, 560, 816), "暂存文件", "先放在刘海里，要用再拖走"),
        ("all-notes", (0, 60, 560, 460), "搜索笔记", "标题和正文一起搜"),
        ("settings", (460, 72, 960, 429), "主题颜色", "8 种颜色，支持浅色和深色"),
    ]
    width, height, total = 346, 247, 420
    body = ""
    for at, (name, box, title, more) in enumerate(cards):
        x = 48 + at * 379
        body += (
            f'<clipPath id="c{at}"><rect x="{x}" y="48" width="{width}" height="{height}" rx="18"/></clipPath>'
            f'<image clip-path="url(#c{at})" x="{x}" y="48" width="{width}" height="{height}" xlink:href="{picture(name, 880, box)}"/>'
            f'<text x="{x + 2}" y="342" font-size="28" font-weight="700" fill="{WHITE}">{title}</text>'
            f'<text x="{x + 2}" y="376" font-size="21" fill="{SOFT}">{more}</text>'
        )
    names = "；".join(f"{title}：{more}" for _, _, title, more in cards)
    return f"""<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="{total}" viewBox="0 0 1200 {total}" role="img" aria-labelledby="title">
<title id="title">{names}</title>
{NOTE}
<defs>{sky(total)}</defs>
<g clip-path="url(#desk)" font-family="{FONT}">
<rect width="1200" height="{total}" fill="url(#sky)"/>
{body}
</g>
</svg>
"""


def button(label: str, chip: str, more: str) -> str:
    """下载按钮是一块刘海：顶边平直，底部两个圆角。"""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="380" height="120" viewBox="0 0 380 120" role="img" aria-labelledby="title">
<title id="title">下载 {label} 版，{chip}，{more}</title>
<path d="M1 1h378v83a35 35 0 0 1-35 35h-308a35 35 0 0 1-35-35z" fill="#0B0B0C" stroke="#8A9A9C" stroke-opacity=".45" stroke-width="1.5"/>
<path d="M54 36v32m-14-13 14 14 14-14M38 84h32" fill="none" stroke="{TINT}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>
<g font-family="{FONT}"><text x="98" y="56" font-size="28" font-weight="700" fill="{WHITE}">{label}</text><text x="98" y="88" font-size="21" fill="{SOFT}">{chip} · {more}</text></g>
</svg>
"""


OUT.mkdir(exist_ok=True)
(OUT / "hero.svg").write_text(hero(), "utf-8")
(OUT / "features.svg").write_text(features(), "utf-8")
if len(sys.argv) > 1:
    for name, label, chip, tail in [
        ("macos-apple-silicon", "macOS", "Apple 芯片", "macos-apple-silicon.dmg"),
        ("macos-intel", "macOS", "Intel", "macos-intel.dmg"),
        ("windows", "Windows", "64 位", "windows-x64-setup.exe"),
    ]:
        # 还没打出来的先不写大小。
        found = list(Path(sys.argv[1]).glob(f"*-{tail}"))
        kind = Path(tail).suffix
        more = f"{found[0].stat().st_size / 1e6:.1f} MB" if found else kind
        (OUT / f"download-{name}.svg").write_text(button(label, chip, more), "utf-8")
