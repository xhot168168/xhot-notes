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
INK, SOFT, ACCENT, PAPER = "#1C1C1A", "#5F625E", "#0E7A7A", "#F6F6F4"
# 截图里面板两侧留的空，单位是截图像素。
SIDE, PANEL = 72, (960, 816)


def picture(name: str, width: int) -> str:
    """裁掉两侧的空，压成适合网页的大小。"""
    shot = Image.open(HERE / f"{name}.png").convert("RGBA")
    shot = shot.crop((SIDE, 0, SIDE + PANEL[0], PANEL[1]))
    shot = shot.resize((width, round(width * PANEL[1] / PANEL[0])), Image.LANCZOS)
    data = io.BytesIO()
    shot.quantize(256, method=Image.Quantize.FASTOCTREE).save(data, "PNG", optimize=True)
    return "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()


def animate(attribute: str, values: list, times: list, tag: str = "animate") -> str:
    ease = ";".join(["0.3 0 0.1 1"] * (len(times) - 1))
    return (
        f'<{tag} attributeName="{attribute}" dur="7s" repeatCount="indefinite" calcMode="spline" '
        f'keyTimes="{";".join(map(str, times))}" keySplines="{ease}" values="{";".join(map(str, values))}"/>'
    )


def hero() -> str:
    # 面板在图里的位置和大小。
    cx, w, h = 818, 520, 442
    nw, nh = 180, 30
    times = [0, 0.2, 0.26, 0.8, 0.84, 1]

    def grow(attribute, small, large):
        return animate(attribute, [small, small, large, large, small, small], times)

    def shape(moving: bool) -> str:
        # 上面多画一截藏在屏幕外，只露出底部两个圆角。
        if not moving:
            return f'<rect x="{cx - w / 2}" y="-40" width="{w}" height="{h + 40}" rx="26"/>'
        return (
            f'<rect x="{cx - nw / 2}" y="-40" width="{nw}" height="{nh + 40}" rx="12">'
            + grow("x", cx - nw / 2, cx - w / 2) + grow("width", nw, w)
            + grow("height", nh + 40, h + 40) + grow("rx", 12, 26) + "</rect>"
        )

    fade = animate("opacity", [0, 0, 0, 1, 1, 0, 0], [0, 0.22, 0.235, 0.27, 0.79, 0.815, 1])
    path = "938 400;938 400;840 14;840 14;1100 460;1100 460;938 400"
    mouse = (
        '<g><path d="M0 0v25l6.4-5.6 4.4 10 4.6-2-4.4-9.8 8.6-.8z" fill="#fff" stroke="#111" stroke-width="1.8" stroke-linejoin="round"/>'
        '<animateTransform attributeName="transform" type="translate" dur="7s" repeatCount="indefinite" calcMode="spline" '
        f'keyTimes="0;0.06;0.17;0.66;0.78;0.92;1" keySplines="{";".join(["0.4 0 0.2 1"] * 6)}" values="{path}"/></g>'
    )
    top = 60
    return f"""<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="620" viewBox="0 0 1200 620" role="img" aria-labelledby="title desc">
<title id="title">XHot Notes：住在屏幕刘海里的笔记</title>
<desc id="desc">动画：鼠标移到屏幕顶部的刘海上，刘海展开成一块笔记面板；鼠标移开，面板收回刘海。</desc>
<!-- 由 design/readme/build.py 生成，请改脚本，不要直接改这里。 -->
<style>.still{{display:none}}@media (prefers-reduced-motion:reduce){{.moving{{display:none}}.still{{display:inline}}}}</style>
<defs>
<linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#7FB4BC"/><stop offset="1" stop-color="#2F6470"/></linearGradient>
<clipPath id="screen"><path d="M488 {top}h660v500h-660z"/></clipPath>
<clipPath id="grown">{shape(True)}</clipPath>
<clipPath id="open">{shape(False)}</clipPath>
<image id="panel" x="{cx - w / 2}" y="0" width="{w}" height="{h}" xlink:href="{picture("panel", 1040)}"/>
</defs>
<rect width="1200" height="620" rx="24" fill="{PAPER}"/>
<g font-family="{FONT}">
<text x="70" y="250" font-size="60" font-weight="700" fill="{INK}">XHot Notes</text>
<text x="70" y="312" font-size="30" font-weight="600" fill="{ACCENT}">住在屏幕刘海里的笔记</text>
<text x="70" y="368" font-size="22" fill="{SOFT}">鼠标移上去就展开，</text>
<text x="70" y="400" font-size="22" fill="{SOFT}">移开就收起。</text>
</g>
<rect x="476" y="{top - 12}" width="684" height="524" rx="20" fill="#111"/>
<g clip-path="url(#screen)"><rect x="488" y="{top}" width="660" height="500" fill="url(#sky)"/>
<g transform="translate(0 {top})">
<g class="moving"><g fill="#000">{shape(True)}</g><g clip-path="url(#grown)"><g opacity="0">{fade}<use xlink:href="#panel"/></g></g>{mouse}</g>
<g class="still" clip-path="url(#open)"><use xlink:href="#panel"/></g>
</g></g>
</svg>
"""


def features() -> str:
    cards = [
        ("shelf", "文件先放这儿", "拖到刘海上暂存，要用再拖走"),
        ("all-notes", "每一篇都搜得到", "标题和正文一起搜"),
        ("settings", "换成喜欢的样子", "8 种主题色，浅色深色，三档大小"),
    ]
    width, height = 352, 299
    body = ""
    for at, (name, title, more) in enumerate(cards):
        x = 36 + at * 388
        body += (
            f'<g font-family="{FONT}"><text x="{x}" y="66" font-size="28" font-weight="700" fill="{INK}">{title}</text>'
            f'<text x="{x}" y="100" font-size="18" fill="{SOFT}">{more}</text></g>'
            f'<clipPath id="c{at}"><path d="M{x} 130h{width}v{height - 18}a18 18 0 0 1-18 18h{36 - width}a18 18 0 0 1-18-18z"/></clipPath>'
            f'<image clip-path="url(#c{at})" x="{x}" y="130" width="{width}" height="{height}" xlink:href="{picture(name, 880)}"/>'
        )
    names = "；".join(f"{title}，{more}" for _, title, more in cards)
    return f"""<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="466" viewBox="0 0 1200 466" role="img" aria-labelledby="title">
<title id="title">{names}</title>
<!-- 由 design/readme/build.py 生成，请改脚本，不要直接改这里。 -->
<rect width="1200" height="466" rx="24" fill="{PAPER}"/>
{body}
</svg>
"""


def button(label: str, more: str) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="380" height="120" viewBox="0 0 380 120" role="img" aria-labelledby="title">
<title id="title">下载 {label} 版，{more}</title>
<rect width="380" height="120" rx="18" fill="{ACCENT}"/>
<path d="M52 38v32m-14-13 14 14 14-14M36 84h32" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>
<g font-family="{FONT}" fill="#fff"><text x="96" y="57" font-size="26" font-weight="600">{label}</text><text x="96" y="88" font-size="20" fill="#D5EBE9">{more}</text></g>
</svg>
"""


OUT.mkdir(exist_ok=True)
(OUT / "hero.svg").write_text(hero(), "utf-8")
(OUT / "features.svg").write_text(features(), "utf-8")
if len(sys.argv) > 1:
    for name, label, tail in [
        ("macos-apple-silicon", "macOS · Apple 芯片", "macos-apple-silicon.dmg"),
        ("macos-intel", "macOS · Intel", "macos-intel.dmg"),
        ("windows", "Windows · 64 位", "windows-x64-setup.exe"),
    ]:
        # 还没打出来的先不写大小。
        found = list(Path(sys.argv[1]).glob(f"*-{tail}"))
        kind = Path(tail).suffix
        more = f"{kind} · {found[0].stat().st_size / 1e6:.1f} MB" if found else kind
        (OUT / f"download-{name}.svg").write_text(button(label, more), "utf-8")
