#!/usr/bin/env python3
"""生成 README 的配图，中英文各一份：顶部动画 hero，三个功能 features，三个下载按钮。

    python3 design/readme/build.py [安装包所在目录]

截图来自 `cargo run --release --example demo -- Built`，环境变量 XHOT_NOTES_DEMO 设成 readme 或 readme-en，
XHOT_NOTES_SHOTS 设成存截图的目录。panel、typed、ticked 依次是打字前、打完字、勾选后。
settings 只留上半截，下面有显示器的名字。改了界面就重拍，放回本目录再运行。
给了安装包目录就按实际大小重画下载按钮。
"""

import base64
import io
import math
import re
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
OUT = HERE.parent.parent / "assets/readme"
FONT = "-apple-system,BlinkMacSystemFont,Segoe UI,PingFang SC,Microsoft YaHei,sans-serif"
# 白字、次要的字、深色界面里的主题色。
WHITE, SOFT, TINT = "#FFFFFF", "#A9BDBE", "#62BDB8"
# 截图里面板的底色。
PAPER = "#1D2728"
# 截图里面板两侧留的空，单位是截图像素。
SIDE, PANEL = 72, (960, 816)
# 面板顶部两侧反向圆角的半径，单位也是截图像素。
EAR = 24
# 顶图里面板的宽高、收着的刘海的宽高。截图是两倍屏拍的，程序里的 1 点在顶图里是 GROW。
FULL, REST = (600, 510), (170, 28)
GROW = FULL[0] / PANEL[0] * 2
# 一轮动画几秒，从第几秒开始放；第几秒展开、点进正文、开始打字、勾选、收起；每个字隔几秒。
LOOP, BEGIN = 17, 0.5
OPENS, CLICKS, TYPES, TICKS, CLOSES, KEY = 4.84, 6.3, 6.6, 9.5, 13.2, 0.11
# 第几秒按住标签往外拖、在聊天窗口松手、朋友回复。
DRAGS, DROPS, REPLIES = 10.9, 12.2, 14.4
# 展开之前先跟 AI 助手说话：第几秒开始打字、打完、发出去、收到回复。
ASKS, ASKED, SENDS, SAVED = 0.3, 2.2, 2.5, 3.1
# 漏斗两侧的曲线分几段；面板切成几条。
SEGMENTS, STRIPS = 20, 48
# 截图里打字的那一行、勾选的那一行。
LINE, TASK = (110, 498, 640, 544), (110, 314, 480, 356)
# XHot 的轮廓，和 assets/brand/logo.svg 一样。
FLAME = (
    '<path fill="#fff" d="M512 940C322 940 180 812 180 636 180 500 268 440 262 306 260 272 290 260 314 284 346 318 380 350 '
    '410 372 462 322 494 240 480 138 476 98 508 78 538 104 640 200 668 298 732 378 792 452 844 522 844 636 844 812 702 940 512 940Z"/>'
    '<g fill="none" stroke="#000"><circle cx="376" cy="640" r="70" stroke-width="54"/>'
    '<path d="M556 592H716M556 688H656" stroke-width="60" stroke-linecap="round"/></g>'
)
NOTE = "<!-- 由 design/readme/build.py 生成，请改脚本，不要直接改这里。 -->"
WORDS = {
    "": {
        "tagline": "住在屏幕刘海里的笔记",
        "subtitle": "想到就记，即用即走",
        "title": "XHot Notes：住在屏幕刘海里的笔记",
        "desc": "动画：在电脑上对 AI 助手说「帮我记一下：周五出差」，它回复已记到 XHot Notes。鼠标移到屏幕顶部的刘海上，一块深色的笔记面板从刘海里流出来，刚记的那篇就在第一个标签。在笔记里打一行算式，结果自动出现；再勾掉一条任务。把标签拖到和朋友的聊天窗口，这篇笔记就作为文件发了出去。点一下面板外面，面板又被吸回刘海。",
        "menu": ("文件", "编辑", "窗口"),
        "chat": ("AI 助手", "帮我记一下", "：周五出差，订机票、订酒店、带合同", "已记到 XHot Notes：周五出差"),
        "friend": ("小林", "周五怎么安排？", "周五出差.md", "收到，我来订机票"),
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
        "subtitle": "Jot it down, get back to it",
        "title": "XHot Notes: notes that live in your screen’s notch",
        "desc": "Animation: on a laptop, an AI assistant is told “Note this down: Friday trip” and replies that it is saved to XHot Notes. The pointer moves to the notch at the top of the screen and a dark notes panel pours out, with the new note in the first tab. A sum is typed into the note and its result appears, then a task is ticked off. The tab is dragged into a chat with a friend, which sends the note as a file. A click outside the panel draws it back in.",
        "menu": ("File", "Edit", "Window"),
        "chat": ("AI assistant", "Note this down", ": Friday trip, flight, hotel, contract", "Saved to XHot Notes: Friday trip"),
        "friend": ("Alex", "What’s the plan for Friday?", "Friday trip.md", "Got it, I’ll book the flight"),
        "features": [
            ("File shelf", "Drop files here, drag out later"),
            ("Search", "Look through titles and text"),
            ("Themes", "8 colors, in light and dark"),
        ],
        "chips": ("Apple silicon", "Intel", "64-bit"),
        "download": "Download for {}, {}, {}",
    },
}


def encode(shot: Image.Image) -> str:
    data = io.BytesIO()
    shot.quantize(256, method=Image.Quantize.FASTOCTREE).save(data, "PNG", optimize=True)
    return "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()


def picture(name: str, width: int, box: tuple) -> str:
    """裁出面板里的一块（从面板左上角算起），压成适合网页的大小。"""
    left, top, right, bottom = box
    shot = Image.open(HERE / f"{name}.png").convert("RGBA").crop((SIDE + left, top, SIDE + right, bottom))
    return encode(shot.resize((width, round(width * (bottom - top) / (right - left))), Image.LANCZOS))


def without_caret(name: str) -> tuple:
    """抹掉光标的截图，和光标的左右两边。那一行的最上面只有光标够得着。"""
    shot = Image.open(HERE / f"{name}.png").convert("RGBA")
    paper = shot.getpixel((SIDE + 20, LINE[1]))
    found = [x for x in range(LINE[0], LINE[2]) if shot.getpixel((x, LINE[1] + 6)) != paper]
    assert found and found[-1] - found[0] < 8, f"{name} 里认不出光标"
    shot.paste(paper, (found[0], LINE[1], found[-1] + 1, LINE[3]))
    return shot, found[0], found[-1] + 1


def letters(line: Image.Image, end: int) -> list:
    """打到第几个字时光标在哪。字和字之间有空，窄于半个字的空是偏旁之间的，不算。"""
    paper, stops, blank = line.getpixel((0, 0)), [], False
    for x in range(end):
        empty = all(line.getpixel((x, y)) == paper for y in range(line.height))
        if blank and not empty and x - (stops[-1] if stops else 10) >= 14:
            stops.append(x - 1)
        blank = empty
    return stops + [end]


def mix(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def smooth(t: float) -> float:
    t = min(max(t, 0), 1)
    return t * t * (3 - 2 * t)


def swing(value: float, target: float, response: float, damping: float) -> list:
    """弹簧每 1/30 秒的位置，直到停稳。和 src/notch/motion.rs 一样。"""
    pull, drag = (math.tau / response) ** 2, 2 * damping * math.tau / response
    speed, found = 0, [value]
    while abs(value - target) > 1e-3 or abs(speed) > 0.02:
        for _ in range(16):
            speed += (pull * (target - value) - drag * speed) / 480
            value += speed / 480
        if target == 0 and found[-1] < 0 < value:
            break  # 鼓完缩回原样就停住。
        found.append(value)
    return found[:-1] + [target] if target else found + [target]


class Shape:
    """面板流出来 `flow` 时的样子，和 src/notch/state.rs、shape.rs、src/ui/genie.rs 的算法一样。"""

    def __init__(self, flow: float):
        self.flow = flow
        reveal, over = min(max(flow, 0), 1), max(flow - 1, 0)
        self.ear, self.corner = (6 + 6 * reveal) * GROW, (10 + 14 * reveal) * GROW
        self.mouth, self.pinch = REST[0], 0
        if flow <= 0:
            self.mouth += 220 * -flow * GROW
            self.height = REST[1] + 90 * -flow * GROW
        else:
            risen = 1 - (1 - min(flow / 0.9, 1)) ** 2
            self.height = mix(REST[1], FULL[1], risen) + FULL[1] * 0.6 * over
            self.mouth = FULL[0] * (1 + 0.35 * over)
            self.pinch = smooth((1 - flow) / (1 - 0.45))
        self.tint = smooth(reveal / 0.35)
        shrink = self.height / FULL[1]
        self.squash = max(mix(shrink, 1, 0.5), shrink)
        self.start = self.height - FULL[1] * self.squash

    def width(self, y: float) -> float:
        curved = mix(REST[0], self.mouth, smooth((y - REST[1]) / (FULL[1] - REST[1])))
        return mix(self.mouth, curved, self.pinch)

    def path(self) -> str:
        """以顶边中点为原点。上面多画一截藏在屏幕外。"""
        high = self.height
        ear = min(self.ear, high / 2)
        corner = min(self.corner, high - ear)
        rows = [mix(ear, high - corner, at / SEGMENTS) for at in range(SEGMENTS + 1)]
        side = [(self.width(y) / 2, y) for y in rows]
        foot, top = self.width(high) / 2, side[0][0]
        right = "".join(f"L{x:.1f} {y:.1f}" for x, y in side)
        left = "".join(f"L{-x:.1f} {y:.1f}" for x, y in reversed(side))
        return (
            f"M{-top - ear:.1f} -40H{top + ear:.1f}V0Q{top:.1f} 0 {top:.1f} {ear:.1f}{right}"
            f"Q{foot:.1f} {high:.1f} {foot - corner:.1f} {high:.1f}H{corner - foot:.1f}"
            f"Q{-foot:.1f} {high:.1f} {-side[-1][0]:.1f} {high - corner:.1f}{left}Q{-top:.1f} 0 {-top - ear:.1f} 0Z"
        )


def hero_motion() -> tuple:
    """一轮里的每个关键时刻（0 到 1）和那时的样子。"""
    pour, swallow = swing(0, 1, 0.5, 0.8), swing(1, 0, 0.52, 0.66)
    moments = [(0, 0)]
    for start, flows in ((OPENS, pour), (CLOSES, swallow)):
        moments += [(start + at / 30, flow) for at, flow in enumerate(flows)]
    moments.append((LOOP, 0))
    return [share(at) for at, _ in moments], [Shape(flow) for _, flow in moments]


def share(seconds: float) -> str:
    return f"{seconds / LOOP:.4f}".rstrip("0").rstrip(".") or "0"


def switch(attribute: str, moments: list) -> str:
    """到了那一秒就换成那个值，中间不过渡。"""
    return animate(attribute, [share(at) for at, _ in moments], [value for _, value in moments], more=' calcMode="discrete"')


def animate(attribute: str, times: list, values: list, tag: str = "animate", more: str = "") -> str:
    return (
        f'<{tag} attributeName="{attribute}"{more} dur="{LOOP}s" begin="-{BEGIN}s" repeatCount="indefinite" '
        f'keyTimes="{";".join(times)}" values="{";".join(map(str, values))}"/>'
    )


def wide(text: str, size: int) -> float:
    """大概多宽。各系统的字体不一样，只用来定气泡的大小。"""
    return sum(1 if ord(letter) > 255 else 0.44 for letter in text) * size


def later(moment: float) -> str:
    return switch("opacity", [(0, 0), (moment, 1)])


def window(x: int, y: int, width: int, height: int, name: str, body: str) -> str:
    dots = "".join(f'<circle cx="{x + 22 + at * 18}" cy="{y + 22}" r="5.5"/>' for at in range(3))
    return (
        f'<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="14" fill="#14272D" fill-opacity=".82"/>'
        f'<g fill="#fff" fill-opacity=".3">{dots}</g>'
        f'<text x="{x + width / 2}" y="{y + 28}" font-size="16" text-anchor="middle" fill="{SOFT}">{name}</text>{body}'
    )


def bubble(text: str, size: int, y: int, fill: str, left: int = 0, right: int = 0) -> str:
    """一句话。给了 `right` 就靠右。"""
    long = wide(text.replace("<b>", "").replace("</b>", ""), size) + 36
    x = right - long if right else left
    text = text.replace("<b>", '<tspan font-weight="700">').replace("</b>", "</tspan>")
    return (
        f'<rect x="{x:.0f}" y="{y}" width="{long:.0f}" height="46" rx="16" fill="{fill}"/>'
        f'<text x="{x + long / 2:.0f}" y="{y + 23 + size * 0.35:.1f}" font-size="{size}" text-anchor="middle" fill="{WHITE}">{text}</text>'
    )


def card(name: str, x: float, y: float) -> str:
    """拖出去的笔记，和程序里 src/ui/tabs/card.rs 画的一样。"""
    return (
        f'<rect x="{x}" y="{y}" width="{wide(name, 17) + 76:.0f}" height="50" rx="12" fill="#2A3334" stroke="#fff" stroke-opacity=".16"/>'
        f'<rect x="{x + 14}" y="{y + 14}" width="32" height="22" rx="5" fill="{TINT}"/>'
        f'<text x="{x + 30}" y="{y + 29.5}" font-size="13" font-weight="700" text-anchor="middle" fill="#10191B">MD</text>'
        f'<text x="{x + 57}" y="{y + 31}" font-size="17" font-weight="500" fill="{WHITE}">{name}</text>'
    )


def chat(lang: str) -> str:
    """AI 助手的窗口：打一句话，发出去，收到回复。"""
    name, key, rest, answer = WORDS[lang]["chat"]
    # 英文按词出，中文按字出。
    split = lambda text: re.findall(r"\S+\s*|\s+", text) if lang else list(text)
    parts = [(part, TINT) for part in split(key)] + [(part, WHITE) for part in split(rest)]
    typed = ""
    for at, (part, color) in enumerate(parts):
        shown = ASKS + (ASKED - ASKS) * at / (len(parts) - 1)
        typed += f'<tspan fill="{color}" fill-opacity="0">{part}{switch("fill-opacity", [(0, 0), (shown, 1), (SENDS, 0)])}</tspan>'
    return window(30, 64, 556, 450, name, (
        f'<rect x="50" y="448" width="516" height="48" rx="24" fill="#fff" fill-opacity=".08" stroke="#fff" stroke-opacity=".16"/>'
        f'<circle cx="542" cy="472" r="16" fill="{TINT}"/><path d="M542 480v-15m-6 6 6-6 6 6" fill="none" stroke="#10191B" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>'
        f'<text x="70" y="479" font-size="20" xml:space="preserve">{typed}</text>'
        f'<g>{later(SENDS)}{bubble(f"<b>{key}</b>{rest}", 20, 116, "#2F6E74", right=566)}</g>'
        f'<g>{later(SAVED)}<circle cx="64" cy="206" r="13" fill="{TINT}"/><path d="m58 206 4.4 4.4 7.6-8.4" fill="none" stroke="#10191B" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>'
        f'<text x="88" y="213" font-size="20" fill="{WHITE}">{answer}</text></g>'
    ))


def friend(lang: str) -> str:
    """和朋友的聊天窗口：标签拖进来就作为文件发出去，朋友回一句。"""
    name, asks, file, answer = WORDS[lang]["friend"]
    return window(606, 96, 306, 446, name, (
        bubble(asks, 18, 144, "#33474C", left=620)
        + f'<rect x="620" y="476" width="278" height="48" rx="24" fill="#fff" fill-opacity=".08" stroke="#fff" stroke-opacity=".16"/>'
        + f'<g>{later(DROPS + 0.1)}{card(file, round(898 - wide(file, 17) - 76), 206)}</g>'
        + f'<g>{later(REPLIES)}{bubble(answer, 18, 272, "#33474C", left=620)}</g>'
    ))


def hero(lang: str) -> str:
    """一台电脑：先让 AI 助手记一条；鼠标移上去，面板从刘海里流出来，刚记的就在第一个标签；
    打一行字，勾一条任务，把标签拖给朋友；点外面又被吸回去，和程序里一样。

    不放动画的地方看到的是展开后的样子，所以每个元素写的都是那时的值。
    """
    words = WORDS[lang]
    height, cx = 904, 600
    # 屏幕的左上角和大小，里面的东西都从屏幕左上角算起。
    left, top, sw, sh = 130, 240, 940, 588
    mid = sw / 2
    times, shapes = hero_motion()
    full = Shape(1)
    outline = f'd="{full.path()}"'
    still = [f"{at.start:.1f}" for at in shapes]
    settled = [int(at.flow == 1) for at in shapes]
    # 收回刘海以后，笔记变回打字前的样子，下一轮再来。
    gone = LOOP - 0.5
    scale = FULL[0] / PANEL[0]
    before, start, _ = without_caret("panel" + lang)
    typed, end, _ = without_caret("typed" + lang)
    ticked, _, _ = without_caret("ticked" + lang)

    def patch(name: str, shot: Image.Image, box: tuple) -> str:
        """盖在面板上的一小块，位置按截图算。"""
        x, y, right, low = box
        return (
            f'<image id="{name}" x="{(x - SIDE) * scale - FULL[0] / 2:.2f}" y="{y * scale:.2f}" width="{(right - x) * scale:.2f}" '
            f'height="{(low - y) * scale:.2f}" xlink:href="{encode(shot.crop(box))}"/>'
        )

    line = typed.crop(LINE)
    stops = [start - LINE[0]] + letters(line, end - LINE[0])
    keys = [(TYPES + at * KEY, stop) for at, stop in enumerate(stops)]
    done = keys[-1][0]
    edge = (LINE[0] - SIDE) * scale - FULL[0] / 2
    # 打完等号，结果跟着出来。
    shown = [(0, 0)] + [(at, f"{stop * scale:.1f}") for at, stop in keys[:-1]] + [(done, f"{line.width * scale:.1f}"), (gone, 0)]
    caret = [(0, f"{edge + stops[0] * scale:.1f}")] + [(at, f"{edge + stop * scale:.1f}") for at, stop in keys]
    blinks = [(0, 0), (CLICKS, 1)]
    while (at := done + 0.5 * (len(blinks) - 1)) < CLOSES:
        blinks.append((at, len(blinks) % 2))
    blinks.append((CLOSES, 0))
    writing = (
        f'<clipPath id="written"><rect x="{edge:.2f}" y="{LINE[1] * scale:.2f}" width="0" height="{(LINE[3] - LINE[1]) * scale:.2f}">{switch("width", shown)}</rect></clipPath>'
        f'<g clip-path="url(#written)"><use xlink:href="#line"/></g>'
        f'<g opacity="0">{switch("opacity", [(0, 0), (TICKS, 1), (gone, 0)])}<use xlink:href="#task"/></g>'
        f'<rect x="{edge + stops[0] * scale:.1f}" y="{(LINE[1] + 4) * scale:.1f}" width="2" height="{38 * scale:.1f}" fill="{TINT}" opacity="0">{switch("x", caret)}{switch("opacity", blinks)}</rect>'
    )
    # 面板切成横条，每条缩到漏斗在那一行的宽度。条和条叠一点，免得露缝。
    tall = FULL[1] / STRIPS
    cuts = strips = ""
    for at in range(STRIPS):
        low = (at + 1) * tall
        sizes = [f"{shape.width(shape.start + low * shape.squash) / FULL[0]:.3f} {shape.squash:.3f}" for shape in shapes]
        zoom = animate("transform", times, sizes, "animateTransform", ' type="scale"')
        cuts += f'<clipPath id="s{at}"><rect x="-330" y="{at * tall:.2f}" width="660" height="{tall + 0.8:.2f}"/></clipPath>'
        # 只有碰到那两行的横条，收起时才和展开时不一样。
        rows = [box for box in (LINE, TASK) if box[1] * scale < low + 1 and box[3] * scale > at * tall]
        changed = f'<g opacity="0">{switch("opacity", [(0, 0), (TICKS, 1), (gone, 0)])}<use xlink:href="#changes"/></g>' if rows else ""
        strips += f'<g clip-path="url(#s{at})"><use xlink:href="#panel"/>{changed}{zoom}</g>'
    # 鼠标：移到刘海上，点进正文，去勾任务，把标签拖进聊天窗口，再点一下外面。
    stay = [(0, "500 380"), (OPENS - 0.84, "500 380"), (OPENS - 0.04, "490 12"), (OPENS + 0.76, "490 12"), (CLICKS - 0.1, "560 326")]
    stay += [(TICKS - 0.8, "560 326"), (TICKS - 0.1, "209 208"), (TICKS + 0.5, "209 208"), (DRAGS - 0.1, "237 67"), (DRAGS + 0.1, "237 67")]
    stay += [(DROPS - 0.1, "842 400"), (LOOP - 1, "842 400"), (LOOP, "500 380")]
    presses = [(0, 1)]
    for down, up in ((CLICKS, CLICKS), (TICKS, TICKS), (DRAGS, DROPS), (CLOSES, CLOSES)):
        presses += [(down - 0.1, 1), (down, 0.8), (up + 0.01, 0.8), (up + 0.13, 1)]
    presses.append((LOOP, 1))
    ease = f' calcMode="spline" keySplines="{";".join(["0.4 0 0.2 1"] * (len(stay) - 1))}"'
    mouse = (
        f'<g transform="translate(842 400)"><g opacity="0">{switch("opacity", [(0, 0), (DRAGS + 0.1, 1), (DROPS, 0)])}{card(words["friend"][2], round(-wide(words["friend"][2], 17) / 2) - 38, -30)}</g>'
        '<path d="M0 0v25l6.4-5.6 4.4 10 4.6-2-4.4-9.8 8.6-.8z" fill="#111" stroke="#fff" stroke-width="1.8" stroke-linejoin="round">'
        + animate("transform", [share(at) for at, _ in presses], [size for _, size in presses], "animateTransform", ' type="scale"')
        + "</path>"
        + animate("transform", [share(at) for at, _ in stay], [spot for _, spot in stay], "animateTransform", ' type="translate"' + ease)
        + "</g>"
    )
    menu = "".join(f'<text x="{58 + at * 58}" y="20">{word}</text>' for at, word in enumerate(words["menu"]))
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
<linearGradient id="shade" x1="0" y1="0" x2="0" y2="1"><stop/><stop offset="1" stop-opacity="0"/></linearGradient>
<clipPath id="grown"><path {outline}>{animate("d", times, [at.path() for at in shapes])}</path></clipPath>
<clipPath id="open"><path {outline}/></clipPath>
{cuts}
<image id="panel" x="{-FULL[0] / 2 - full.ear}" y="0" width="{FULL[0] + full.ear * 2}" height="{FULL[1]}" xlink:href="{encode(before.crop((SIDE - EAR, 0, SIDE + PANEL[0] + EAR, PANEL[1])))}"/>
<g id="changes">{patch("line", typed, LINE)}{patch("task", ticked, TASK)}</g>
</defs>
<rect width="1200" height="{height}" rx="26" fill="url(#room)"/>
<g font-family="{FONT}">
<g id="words" text-anchor="middle"><text x="{cx}" y="92" font-size="66" font-weight="700" fill="{WHITE}">XHot Notes</text>
<text x="{cx}" y="146" font-size="32" font-weight="500" fill="{TINT}">{words["tagline"]}</text>
<text x="{cx}" y="192" font-size="25" fill="{SOFT}">{words["subtitle"]}</text></g>
<g id="laptop"><path d="M{left - 14} {top + sh + 8}V{top + 14}a28 28 0 0 1 28-28h{sw - 28}a28 28 0 0 1 28 28v{sh - 6}z" fill="#050708" stroke="#566365" stroke-width="2"/>
<path d="M48 {top + sh + 8}h1104v8a20 20 0 0 1-20 20h-1064a20 20 0 0 1-20-20z" fill="url(#metal)"/>
<path d="M510 {top + sh + 8}h180a10 10 0 0 1-10 9h-160a10 10 0 0 1-10-9z" fill="#4C5759"/></g>
<g transform="translate({left} {top})"><g clip-path="url(#screen)">
<rect width="{sw}" height="{sh}" fill="url(#wall)"/>
<g id="windows">{chat(lang)}{friend(lang)}</g>
<rect width="{sw}" height="28" fill="#0B1A1F" fill-opacity=".4"/>
<g fill="#fff" font-size="13"><circle cx="30" cy="15" r="5"/>{menu}<text x="{sw - 22}" y="20" text-anchor="end">10:24</text></g>
<g transform="translate({sw - 92} 4) scale(0.02)">{FLAME}</g>
<g class="moving"><g transform="translate({mid} 0)"><g clip-path="url(#grown)"><rect x="-400" y="-40" width="800" height="{sh + 40}"/>
<g>{animate("opacity", times, [f"{at.tint:.2f}" for at in shapes])}<rect x="-400" y="-40" width="800" height="{sh + 40}" fill="{PAPER}"/>
<g>{animate("transform", times, [f"0 {at}" for at in still], "animateTransform", ' type="translate"')}{strips}</g></g>
<g>{animate("opacity", times, settled, more=' calcMode="discrete"')}<use xlink:href="#panel"/>{writing}</g>
<rect x="-400" width="800" height="{REST[1] * 2.2:.1f}" fill="url(#shade)" opacity="0">{animate("opacity", times, [f"{at.pinch:.2f}" for at in shapes])}</rect></g></g>{mouse}</g>
<g class="still" transform="translate({mid} 0)"><g clip-path="url(#open)"><use xlink:href="#panel"/><use xlink:href="#changes"/></g></g>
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
