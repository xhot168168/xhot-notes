#!/usr/bin/env python3
"""画出图标的几个方案，把选中的那个做成 macOS、Windows 的应用图标和托盘图标。

换方案只改下面的 CHOICE（底板深浅是 PLATE），再运行一次。需要 macOS、Google Chrome 和 ffmpeg：
    python3 tools/build_icons.py
"""

import struct
import subprocess
import tempfile
from pathlib import Path

CHOICE = "A"
PLATE = "dark"

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets" / "brand"
DESIGN = ROOT / "design" / "logo"
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
# 不超过这个尺寸时改用笔画更粗的小尺寸版
SMALL = 32
ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]

# XHot 的火苗轮廓，任何方案都不能改；src/ui/mascot 里有同一份
FLAME = "M512 940C322 940 180 812 180 636 180 500 268 440 262 306 260 272 290 260 314 284 346 318 380 350 410 372 462 322 494 240 480 138 476 98 508 78 538 104 640 200 668 298 732 378 792 452 844 522 844 636 844 812 702 940 512 940Z"


def ring(x, r, width, y=640):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="EYE" stroke-width="{width}"/>'


def line(path, width):
    return (f'<path d="{path}" fill="none" stroke="EYE" stroke-width="{width}"'
            ' stroke-linecap="round" stroke-linejoin="round"/>')


def pencil(size, gap):
    return (f'<g transform="translate(646 640) rotate(40) scale({size})">'
            '<path d="M-40 -122Q-40 -138 -24 -138H24Q40 -138 40 -122V44L0 126 -40 44Z"'
            ' fill="EYE" stroke="EYE" stroke-width="20" stroke-linejoin="round"/>'
            f'<path d="M-60 -76H60" stroke="FLAME" stroke-width="{gap}"/></g>')


# 名字、说明、眼睛、小尺寸的眼睛
DESIGNS = {
    "A": ("字行眼", "O 是列表的圆点，K 变成两行字",
          ring(376, 70, 54) + line("M556 592H716M556 688H656", 60),
          # 高低和粗细对着 Windows 16 px 图标的像素格，两行字才分得开
          ring(366, 74, 64, 612) + line("M556 553H728M556 672H664", 66)),
    "B": ("光标眼", "K 变成正在输入的光标",
          ring(380, 70, 54) + line("M644 548V732M588 536H700M588 744H700", 54),
          ring(370, 74, 66) + line("M650 548V732M586 536H714M586 744H714", 66)),
    "C": ("铅笔眼", "K 变成一支铅笔",
          ring(380, 70, 54) + pencil(1, 22),
          ring(366, 74, 66) + pencil(1.12, 30)),
}
TODO = (ring(386, 70, 54) + line("M556 648 616 716 728 566", 66),
        ring(372, 76, 66) + line("M548 648 616 726 748 556", 84))
# 底板上下两端的颜色、描边、火苗、火苗内缘的灰边、眼睛
PLATES = {
    "dark": ("#2C2C2F", "#0B0B0C", "#fff", "#fff", "#B4B4BA", "#000"),
    "light": ("#fff", "#ECECE9", "#000", "#000", "#A1A1A6", "#fff"),
}


def flame(eyes, body, rim, eye):
    eyes = eyes.replace("EYE", eye).replace("FLAME", body)
    return f"""<defs>
    <path id="body" d="{FLAME}"/>
    <clipPath id="clip"><use href="#body"/></clipPath>
    <filter id="soft" filterUnits="userSpaceOnUse" x="62" y="0" width="900" height="1060" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="20"/></filter>
  </defs>
  <use href="#body" fill="{body}"/>
  <g clip-path="url(#clip)"><use href="#body" fill="none" stroke="{rim}" stroke-width="56" filter="url(#soft)"/></g>
  {eyes}"""


def svg(view, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" role="img" aria-label="XHot Notes">\n'
            f"  {body}\n</svg>\n")


def icon(eyes, plate, small=False, margin=True):
    """带底板的图标。macOS 的规范要在四周留白，Windows 占满。"""
    top, bottom, edge, body, rim, eye = PLATES[plate]
    if small:
        # 只有十几个像素高时，灰边只会让轮廓发虚
        rim = body
    view = "0 0 1024 1024" if margin else "94 94 836 836"
    return svg(view, f"""<defs><linearGradient id="plate" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient></defs>
  <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#plate)"/>
  <rect x="103" y="103" width="818" height="818" rx="182" fill="none" stroke="{edge}" stroke-opacity=".16" stroke-width="6"/>
  <g transform="translate(512 504) scale({0.88 if small else 0.72}) translate(-512 -514)">{flame(eyes, body, rim, eye)}</g>""")


def tray_mac(eyes):
    """模板图：系统只看透明度，所以眼睛是镂空的。"""
    holes = eyes.replace("EYE", "#000").replace("FLAME", "#fff")
    return svg("32 30 960 960", f"""<mask id="eyes" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024"><rect width="1024" height="1024" fill="#fff"/>{holes}</mask>
  <path d="{FLAME}" mask="url(#eyes)"/>""")


def tray_win(eyes):
    """白火苗在深色任务栏上醒目，黑描边让它在浅色任务栏上也看得清。"""
    holes = eyes.replace("EYE", "#000").replace("FLAME", "#fff")
    return svg("12 10 1000 1000", f"""<path d="{FLAME}" fill="#fff" stroke="#000" stroke-width="116" stroke-linejoin="round"/>
  <path d="{FLAME}" fill="#fff"/>{holes}""")


def run(*args):
    return subprocess.run([str(a) for a in args], check=True, capture_output=True).stdout


def shoot(html: str, width: int, height: int, out: Path, tmp: Path):
    """用浏览器渲染成透明底 PNG。"""
    page = tmp / "page.html"
    page.write_text(html)
    subprocess.run(
        [CHROME, "--headless=new", f"--user-data-dir={tmp / 'chrome'}", "--no-first-run",
         "--hide-scrollbars", "--allow-file-access-from-files", f"--window-size={width},{height}",
         "--force-device-scale-factor=1", "--default-background-color=00000000",
         f"--screenshot={out}", page.as_uri()],
        check=True, capture_output=True, timeout=30,
    )


def render(source: Path, tmp: Path) -> Path:
    out = tmp / f"{source.stem}.png"
    shoot(f'<style>*{{margin:0}}img{{display:block}}</style><img src="{source.as_uri()}" width=1024 height=1024>',
          1024, 1024, out, tmp)
    return out


def resize(src: Path, size: int, out: Path):
    run("sips", "-z", size, size, src, "--out", out)


def bmp_entry(png: Path, size: int) -> bytes:
    """ICO 里的 32 位 BMP：像素自下而上，后面跟一张透明掩码。"""
    raw = run("ffmpeg", "-v", "error", "-i", png, "-f", "rawvideo", "-pix_fmt", "bgra", "-")
    stride = size * 4
    rows = [raw[y * stride:(y + 1) * stride] for y in range(size)]
    mask_stride = (size + 31) // 32 * 4
    mask = bytearray()
    for row in reversed(rows):
        line = bytearray(mask_stride)
        for x in range(size):
            if row[x * 4 + 3] == 0:
                line[x // 8] |= 0x80 >> (x % 8)
        mask += line
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    return header + b"".join(reversed(rows)) + bytes(mask)


def write_ico(pngs: dict[int, Path], out: Path):
    images = [
        (size, png.read_bytes() if size == 256 else bmp_entry(png, size))
        for size, png in sorted(pngs.items())
    ]
    offset = 6 + 16 * len(images)
    head, body = struct.pack("<HHH", 0, 1, len(images)), b""
    for size, data in images:
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
        body += data
    out.write_bytes(head + body)


def compare(tmp: Path):
    """对比图：XHot Todo 和几个方案，各种大小，浅色和深色背景，以及换一种底板的样子。"""
    other = "light" if PLATE == "dark" else "dark"
    columns = [("XHot Todo", "现有图标，对照", *TODO, "light", "dark")]
    for key, (name, note, eyes, small) in DESIGNS.items():
        chosen = "（推荐）" if key == CHOICE else ""
        columns.append((f"{key} {name}{chosen}", note, eyes, small, PLATE, other))

    def img(name, art, size):
        path = tmp / f"{name}.svg"
        path.write_text(art)
        return f'<img src="{path.as_uri()}" width={size} height={size}>'

    html = """<style>*{margin:0;box-sizing:border-box}body{background:#fff;font-family:"PingFang SC";display:flex;gap:28px;padding:36px}
.c{width:580px}.p{border-radius:28px;display:flex;align-items:center;justify-content:center;gap:28px;margin-bottom:20px;color:#808086;font-size:18px}
.l{background:#F5F5F3}.d{background:#1C1C1F}h2{text-align:center;font-size:32px;margin:6px 0}p{text-align:center;color:#66666B;font-size:22px;margin-bottom:26px}</style>"""
    for i, (name, note, eyes, small, plate, swapped) in enumerate(columns):
        big = icon(eyes, plate)
        sizes = "".join(img(f"{i}-{size}", icon(small if size <= SMALL else eyes, plate, size <= SMALL), size) for size in (128, 32, 16))
        html += (f'<div class=c><div class="p l">{img(f"{i}-big", big, 512)}</div><h2>{name}</h2><p>{note}</p>'
                 f'<div class="p l" style="height:170px">{sizes}</div><div class="p d" style="height:170px">{sizes}</div>'
                 f'<div class="p d">{img(f"{i}-big", big, 512)}</div>'
                 f'<div class="p l" style="height:170px">换底板{img(f"{i}-other", icon(eyes, swapped), 128)}'
                 f'{img(f"{i}-other-s", icon(small, swapped, True), 32)}</div></div>')
    shoot(html, 2476, 1830, DESIGN / "对比图.png", tmp)


def main():
    for old in DESIGN.glob("*.svg"):
        old.unlink()
    for key, (name, _, eyes, _) in DESIGNS.items():
        (DESIGN / f"{key}-{name}.svg").write_text(icon(eyes, PLATE))

    _, _, eyes, small = DESIGNS[CHOICE]
    sources = {
        "icon-macos": icon(eyes, PLATE),
        "icon-macos-small": icon(small, PLATE, small=True),
        "logo": icon(eyes, PLATE, margin=False),
        "logo-small": icon(small, PLATE, small=True, margin=False),
        "tray-mac": tray_mac(small),
        "tray-win": tray_win(small),
    }
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        png = {}
        for name, art in sources.items():
            source = BRAND / f"{name}.svg"
            source.write_text(art)
            png[name] = render(source, tmp)

        iconset = tmp / "xhot-notes.iconset"
        iconset.mkdir()
        for point in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                size = point * scale
                src = "icon-macos-small" if size <= SMALL else "icon-macos"
                suffix = "@2x" if scale == 2 else ""
                resize(png[src], size, iconset / f"icon_{point}x{point}{suffix}.png")
        run("iconutil", "-c", "icns", iconset, "-o", BRAND / "xhot-notes.icns")

        pngs = {}
        for size in ICO_SIZES:
            pngs[size] = tmp / f"ico_{size}.png"
            resize(png["logo-small" if size <= SMALL else "logo"], size, pngs[size])
        write_ico(pngs, BRAND / "xhot-notes.ico")
        resize(png["logo"], 512, BRAND / "logo.png")
        resize(png["tray-mac"], 36, BRAND / "tray-mac.png")
        resize(png["tray-win"], 32, BRAND / "tray-win.png")
        compare(tmp)


if __name__ == "__main__":
    main()
