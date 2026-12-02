"""生成应用图标源图（1024×1024 PNG，纯标准库实现）。

设计：深色圆角底 + 一红一绿两根 K 线（A 股「红涨绿跌」惯例）。
输出：build/icon-src.png，随后交给 `npx tauri icon` 生成全套尺寸。

用法：python scripts/make_icon.py
"""

import os
import struct
import zlib

S = 1024
BG = (18, 22, 31, 255)
RED = (222, 58, 58, 255)
GREEN = (32, 168, 102, 255)
GRID = (255, 255, 255, 36)

px = bytearray(S * S * 4)


def put(x: int, y: int, c):
    if 0 <= x < S and 0 <= y < S:
        i = (y * S + x) * 4
        sr, sg, sb, sa = c
        if sa == 255:
            px[i:i + 4] = bytes((sr, sg, sb, 255))
        else:
            a = sa / 255.0
            px[i] = int(sr * a + px[i] * (1 - a))
            px[i + 1] = int(sg * a + px[i + 1] * (1 - a))
            px[i + 2] = int(sb * a + px[i + 2] * (1 - a))
            px[i + 3] = max(px[i + 3], sa)


def rounded_rect(x0, y0, x1, y1, r, c):
    for y in range(max(0, y0), min(S, y1)):
        for x in range(max(0, x0), min(S, x1)):
            # 四角圆角判定
            cx = min(max(x, x0 + r), x1 - r)
            cy = min(max(y, y0 + r), y1 - r)
            dx, dy = x - cx, y - cy
            if dx * dx + dy * dy <= r * r:
                put(x, y, c)


def rect(x0, y0, x1, y1, c):
    rounded_rect(x0, y0, x1, y1, 0, c)


# 底：深色圆角方块
rounded_rect(0, 0, S, S, 220, BG)

# 基准线
rect(200, 762, 824, 774, GRID)

# 红色阳线（涨）
rect(340, 300, 368, 742, RED)      # 上影 + 下影
rect(292, 384, 416, 660, RED)      # 实体

# 绿色阴线（跌）
rect(660, 372, 688, 790, GREEN)
rect(612, 466, 736, 706, GREEN)

# 写出 PNG
raw = b"".join(b"\x00" + bytes(px[y * S * 4:(y + 1) * S * 4]) for y in range(S))


def chunk(tag: bytes, data: bytes) -> bytes:
    return (
        struct.pack(">I", len(data))
        + tag
        + data
        + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    )


png = (
    b"\x89PNG\r\n\x1a\n"
    + chunk(b"IHDR", struct.pack(">IIBBBBB", S, S, 8, 6, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(raw, 9))
    + chunk(b"IEND", b"")
)

out_dir = os.path.join("build")
os.makedirs(out_dir, exist_ok=True)
out = os.path.join(out_dir, "icon-src.png")
with open(out, "wb") as f:
    f.write(png)
print(f"已生成 {out}（{S}×{S}，{len(png)} 字节）")
