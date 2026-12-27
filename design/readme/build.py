#!/usr/bin/env python3
"""生成 README 的配图，中英文各一份：顶部动画 hero，三个功能 features，三个下载按钮。

    python3 design/readme/build.py [安装包所在目录]

截图来自 `cargo run --release --example demo -- Built`，环境变量 XHOT_NOTES_DEMO 设成 readme 或 readme-en。
settings 只留上半截，下面有显示器的名字。改了界面就重拍，放回本目录再运行。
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
# 白字、次要的字、深色界面里的主题色。
WHITE, SOFT, TINT = "#FFFFFF", "#A9BDBE", "#62BDB8"
# 截图里面板两侧留的空，单位是截图像素。
SIDE, PANEL = 72, (960, 816)
# 面板顶部两侧反向圆角和底部圆角，单位也是截图像素。收着时按 src/notch/state.rs 换算。
EAR, CORNER = 24, 48
# XHot 的轮廓，和 assets/brand/logo.svg 一样。
FLAME = (
    '<path fill="#fff" d="M512 940C322 940 180 812 180 636 180 500 268 440 262 306 260 272 290 260 314 284 346 318 380 350 '
    '410 372 462 322 494 240 480 138 476 98 508 78 538 104 640 200 668 298 732 378 792 452 844 522 844 636 844 812 702 940 512 940Z"/>'
    '<g fill="none" stroke="#000"><circle cx="376" cy="640" r="70" stroke-width="54"/>'
    '<path d="M556 592H716M556 688H656" stroke-width="60" stroke-linecap="round"/></g>'
)
NOTE = "<!-- 由 design/readme/build.py 生成，请改脚本，不要直接改这里。 -->"
# tab 是打开的标签上标题的左边，从截图里量的，单位是截图像素。
WORDS = {
    "": {
        "tagline": "住在屏幕刘海里的笔记",
        "title": "XHot Notes：住在屏幕刘海里的笔记",
        "desc": "动画：一台笔记本电脑，鼠标移到屏幕顶部的刘海上，刘海先露出 XHot 和笔记标题，再展开成一块深色的笔记面板；鼠标移开，面板收回刘海。",
        "menu": ("文件", "编辑", "窗口"),
        "note": "今日计划",
        "tab": 188,
        "features": [
            ("暂存文件", "先放在刘海里，要用再拖走"),
            ("搜索笔记", "标题和正文一起搜"),
            ("主题颜色", "8 种颜色，支持浅色和深色"),
        ],
        "chips": ("Apple 芯片", "Intel", "64 位"),
        "download": "下载 {} 版，{}，{}",
    },
    "-en": {
        "tagline": "Notes that live in your screen’s notch",
        "title": "XHot Notes: notes that live in your screen’s notch",
        "desc": "Animation: on a laptop, the pointer moves to the notch at the top of the screen. The notch shows XHot and the note’s title, then opens into a dark notes panel. When the pointer leaves, the panel folds back into the notch.",
        "menu": ("File", "Edit", "Window"),
        "note": "Today",
        "tab": 202,
        "features": [
            ("File shelf", "Drop files here, drag out later"),
            ("Search", "Look through titles and text"),
            ("Themes", "8 colors, in light and dark"),
        ],
        "chips": ("Apple silicon", "Intel", "64-bit"),
        "download": "Download for {}, {}, {}",
    },
}


def picture(name: str, width: int, box: tuple = (0, 0, *PANEL)) -> str:
    """裁出面板里的一块（从面板左上角算起），压成适合网页的大小。"""
    shot = Image.open(HERE / f"{name}.png").convert("RGBA")
    left, top, right, bottom = box
    shot = shot.crop((SIDE + left, top, SIDE + right, bottom))
    shot = shot.resize((width, round(width * (bottom - top) / (right - left))), Image.LANCZOS)
    data = io.BytesIO()
    shot.quantize(256, method=Image.Quantize.FASTOCTREE).save(data, "PNG", optimize=True)
    return "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()


def animate(attribute: str, values: list, times: list, tag: str = "animate") -> str:
    ease = ";".join(["0.3 0 0.1 1"] * (len(times) - 1))
    return (
        f'<{tag} attributeName="{attribute}" dur="8s" begin="-3s" repeatCount="indefinite" calcMode="spline" '
        f'keyTimes="{";".join(map(str, times))}" keySplines="{ease}" values="{";".join(map(str, values))}"/>'
    )


def hero(lang: str) -> str:
    """一台电脑：刘海先探头，再展开成面板，标题从刘海落到标签上，和程序里一样。

    从展开着的时候开始放，第一眼就看得到面板。不放动画的地方看到的也是展开后的样子，
    所以每个元素写的都是那时的值。
    """
    words = WORDS[lang]
    height, cx = 860, 600
    # 屏幕的左上角和大小，里面的东西都从屏幕左上角算起。
    left, top, sw, sh = 130, 196, 940, 588
    mid = sw / 2
    # 收着、探头、展开时的宽、高、底部圆角、顶部两侧反向圆角。
    scale = 600 / PANEL[0]
    small = (CORNER * scale * 10 / 24, EAR * scale * 6 / 12)
    rest, peek, full = (170, 28, *small), (290, 32, *small), (600, 510, CORNER * scale, EAR * scale)
    times = [0, 0.13, 0.17, 0.27, 0.32, 0.84, 0.88, 1]

    def outline(width, high, corner, ear):
        """和 src/notch/shape.rs 画的一样：两侧用反向圆角接到屏幕顶边，底部两个圆角。上面多画一截藏在屏幕外。"""
        x, y = mid - width / 2, mid + width / 2
        return (
            f"M{x - ear:.2f} -40H{y + ear:.2f}V0Q{y:.2f} 0 {y:.2f} {ear:.2f}V{high - corner:.2f}Q{y:.2f} {high} {y - corner:.2f} {high}"
            f"H{x + corner:.2f}Q{x:.2f} {high} {x:.2f} {high - corner:.2f}V{ear:.2f}Q{x:.2f} 0 {x - ear:.2f} 0Z"
        )

    xs = [mid - each[0] / 2 for each in (rest, peek, full)]
    shapes = [outline(*each) for each in (rest, rest, peek, peek, full, full, rest, rest)]
    size = f'd="{outline(*full)}"'
    moving = f"<path {size}>" + animate("d", shapes, times) + "</path>"
    show = animate("opacity", [0, 0, 1, 1, 0, 0], [0, 0.302, 0.335, 0.83, 0.85, 1])
    peeking = animate("opacity", [0, 0, 1, 1, 0, 0], [0, 0.14, 0.17, 0.27, 0.285, 1])
    # 标题先贴着刘海右边，再落到标签上。
    start = (mid + peek[0] / 2 - 14 - 13 * (4 if lang == "" else 2.6), 21, 13)
    end = (xs[2] + words["tab"] * scale, 117 * scale, 28 * scale)
    fly = [0, 0.27, 0.3, 1]
    title = (
        f'<text x="{end[0]:.1f}" y="{end[1]:.1f}" font-size="{end[2]:.1f}" font-weight="500" fill="{TINT}" opacity="0">{words["note"]}'
        + "".join(animate(n, [f"{a:.1f}", f"{a:.1f}", f"{b:.1f}", f"{b:.1f}"], fly) for n, a, b in zip(("x", "y", "font-size"), start, end))
        + animate("fill", [WHITE, WHITE, TINT, TINT], fly)
        + animate("opacity", [0, 0, 1, 1, 0, 0], [0, 0.14, 0.17, 0.33, 0.345, 1]) + "</text>"
    )
    path = "640 430;640 430;490 12;490 12;850 520;850 520;640 430"
    mouse = (
        '<g transform="translate(850 520)"><path d="M0 0v25l6.4-5.6 4.4 10 4.6-2-4.4-9.8 8.6-.8z" fill="#111" stroke="#fff" stroke-width="1.8" stroke-linejoin="round"/>'
        '<animateTransform attributeName="transform" type="translate" dur="8s" begin="-3s" repeatCount="indefinite" calcMode="spline" '
        f'keyTimes="0;0.04;0.14;0.7;0.82;0.94;1" keySplines="{";".join(["0.4 0 0.2 1"] * 6)}" values="{path}"/></g>'
    )
    menu = "".join(f'<text x="{58 + at * 58}" y="20">{word}</text>' for at, word in enumerate(words["menu"]))
    # 正在用的另一个窗口，只画个大概：左边一列目录，右边几段字。
    lines = "".join(
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{h / 2}"/>'
        for x, y, w, h in [
            (96, 134, 74, 10), (96, 166, 96, 10), (96, 198, 62, 10), (96, 230, 84, 10),
            (268, 134, 250, 16), (268, 178, 520, 10), (268, 206, 548, 10), (268, 234, 470, 10), (268, 262, 505, 10),
            (268, 316, 190, 16), (268, 360, 540, 10), (268, 388, 498, 10), (268, 416, 552, 10), (268, 444, 420, 10),
        ]
    )
    return f"""<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="{height}" viewBox="0 0 1200 {height}" role="img" aria-labelledby="title desc">
<title id="title">{words["title"]}</title>
<desc id="desc">{words["desc"]}</desc>
{NOTE}
<style>.still{{display:none}}@media (prefers-reduced-motion:reduce){{.moving{{display:none}}.still{{display:inline}}}}</style>
<defs>
<linearGradient id="room" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#10191B"/><stop offset="1" stop-color="#0A0F10"/></linearGradient>
<linearGradient id="wall" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#5E9AA2"/><stop offset="0.55" stop-color="#2B5F6B"/><stop offset="1" stop-color="#173A45"/></linearGradient>
<linearGradient id="metal" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#A9B3B4"/><stop offset="1" stop-color="#596466"/></linearGradient>
<clipPath id="screen"><path d="M0 {sh}V16a16 16 0 0 1 16-16h{sw - 32}a16 16 0 0 1 16 16v{sh - 16}z"/></clipPath>
<clipPath id="grown">{moving}</clipPath>
<clipPath id="open"><path {size}/></clipPath>
<image id="panel" x="{xs[2] - full[3]}" y="0" width="{full[0] + full[3] * 2}" height="{full[1]}" xlink:href="{picture("panel" + lang, PANEL[0] + EAR * 2, (-EAR, 0, PANEL[0] + EAR, PANEL[1]))}"/>
</defs>
<rect width="1200" height="{height}" rx="26" fill="url(#room)"/>
<g font-family="{FONT}">
<g id="words" text-anchor="middle"><text x="{cx}" y="92" font-size="66" font-weight="700" fill="{WHITE}">XHot Notes</text>
<text x="{cx}" y="146" font-size="32" font-weight="500" fill="{TINT}">{words["tagline"]}</text></g>
<g id="laptop"><path d="M{left - 14} {top + sh + 8}V{top + 14}a28 28 0 0 1 28-28h{sw - 28}a28 28 0 0 1 28 28v{sh - 6}z" fill="#050708" stroke="#566365" stroke-width="2"/>
<path d="M48 {top + sh + 8}h1104v8a20 20 0 0 1-20 20h-1064a20 20 0 0 1-20-20z" fill="url(#metal)"/>
<path d="M510 {top + sh + 8}h180a10 10 0 0 1-10 9h-160a10 10 0 0 1-10-9z" fill="#4C5759"/></g>
<g transform="translate({left} {top})"><g clip-path="url(#screen)">
<rect width="{sw}" height="{sh}" fill="url(#wall)"/>
<g id="window"><rect x="72" y="76" width="796" height="430" rx="14" fill="#14272D" fill-opacity=".78"/>
<path d="M232 76v430" stroke="#fff" stroke-opacity=".1"/>
<g fill="#fff" fill-opacity=".3"><circle cx="98" cy="100" r="6"/><circle cx="118" cy="100" r="6"/><circle cx="138" cy="100" r="6"/></g>
<g fill="#fff" fill-opacity=".17">{lines}</g></g>
<rect width="{sw}" height="28" fill="#0B1A1F" fill-opacity=".4"/>
<g fill="#fff" font-size="13"><circle cx="30" cy="15" r="5"/>{menu}<text x="{sw - 22}" y="20" text-anchor="end">10:24</text></g>
<g transform="translate({sw - 92} 4) scale(0.02)">{FLAME}</g>
<g class="moving"><g fill="#000">{moving}</g>
<g clip-path="url(#grown)"><g>{show}<use xlink:href="#panel"/></g>
<g opacity="0">{peeking}<g transform="translate({xs[1] + 12} 6) scale(0.0205)">{FLAME}</g></g>{title}</g>{mouse}</g>
<g class="still" clip-path="url(#open)"><use xlink:href="#panel"/></g>
</g></g></g>
</svg>
"""


def features(lang: str) -> str:
    # 每张只放大和这个功能有关的一块，缩到网页里也看得清。
    boxes = [("shelf", (0, 416, 560, 816)), ("all-notes", (0, 60, 560, 460)), ("settings", (460, 80, 960, 437))]
    cards = [(name, box, *text) for (name, box), text in zip(boxes, WORDS[lang]["features"])]
    width, height, total = 346, 247, 420
    body = ""
    for at, (name, box, title, more) in enumerate(cards):
        x = 48 + at * 379
        body += (
            f'<clipPath id="c{at}"><rect x="{x}" y="48" width="{width}" height="{height}" rx="18"/></clipPath>'
            f'<image clip-path="url(#c{at})" x="{x}" y="48" width="{width}" height="{height}" xlink:href="{picture(name + lang, 880, box)}"/>'
            f'<rect x="{x}" y="48" width="{width}" height="{height}" rx="18" fill="none" stroke="#fff" stroke-opacity=".14" stroke-width="1.5"/>'
            f'<text x="{x + 2}" y="342" font-size="28" font-weight="700" fill="{WHITE}">{title}</text>'
            f'<text x="{x + 2}" y="376" font-size="21" fill="{SOFT}">{more}</text>'
        )
    names = "; ".join(f"{title}: {more}" for _, _, title, more in cards) if lang else "；".join(f"{title}：{more}" for _, _, title, more in cards)
    return f"""<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="{total}" viewBox="0 0 1200 {total}" role="img" aria-labelledby="title">
<title id="title">{names}</title>
{NOTE}
<defs><linearGradient id="room" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#10191B"/><stop offset="1" stop-color="#0A0F10"/></linearGradient></defs>
<rect width="1200" height="{total}" rx="26" fill="url(#room)"/>
<g font-family="{FONT}">
{body}
</g>
</svg>
"""


def button(lang: str, label: str, chip: str, more: str) -> str:
    """下载按钮是一块刘海：顶边平直，底部两个圆角。"""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="380" height="120" viewBox="0 0 380 120" role="img" aria-labelledby="title">
<title id="title">{WORDS[lang]["download"].format(label, chip, more)}</title>
<path d="M1 1h378v83a35 35 0 0 1-35 35h-308a35 35 0 0 1-35-35z" fill="#0B0B0C" stroke="#8A9A9C" stroke-opacity=".45" stroke-width="1.5"/>
<path d="M54 36v32m-14-13 14 14 14-14M38 84h32" fill="none" stroke="{TINT}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>
<g font-family="{FONT}"><text x="98" y="56" font-size="28" font-weight="700" fill="{WHITE}">{label}</text><text x="98" y="88" font-size="21" fill="{SOFT}">{chip} · {more}</text></g>
</svg>
"""


OUT.mkdir(parents=True, exist_ok=True)
for lang in WORDS:
    (OUT / f"hero{lang}.svg").write_text(hero(lang))
    (OUT / f"features{lang}.svg").write_text(features(lang))
if len(sys.argv) > 1:
    installers = [
        ("macos-apple-silicon", "macOS", "macos-apple-silicon.dmg"),
        ("macos-intel", "macOS", "macos-intel.dmg"),
        ("windows", "Windows", "windows-x64-setup.exe"),
    ]
    for at, (name, label, tail) in enumerate(installers):
        (found,) = Path(sys.argv[1]).glob(f"xhot-notes-*-{tail}")
        more = f"{found.stat().st_size / 1e6:.1f} MB"
        for lang, words in WORDS.items():
            (OUT / f"download-{name}{lang}.svg").write_text(button(lang, label, words["chips"][at], more))
