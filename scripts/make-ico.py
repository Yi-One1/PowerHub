"""由设计母版生成 `desktop/crates/ph-app/icons/icon.ico`（九档尺寸，全带闪电）。

规则（用户 2026-12-13 明确要求）：**无论图标多大都必须同一枚图标，中间闪电不能少**。
所以九档尺寸全部由 `docs/design/2.3.0-icons/app-icon-1024.png` 面积平均降采样，
不做「小尺寸删闪电」的特化。

为什么不用 `cargo tauri icon`：它同样只吃一张源图，但内部缩放对小尺寸的锐度不可控，
且实测逐尺寸截图时 128px 那档会随机产出空白帧。这里的降采样是确定性的。

用法（仓库根）：`python3 scripts/make-ico.py`
输出：改写 `icon.ico`（PNG 帧，与 2.2.3 及更早版本同一种容器格式）；
      另存 `docs/design/2.3.0-icons/icon-sizes.png` 作为 16 / 24 / 48 / 256 双底复核图。
"""
import os
import struct
import sys
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MASTER = os.path.join(ROOT, "docs", "design", "2.3.0-icons", "app-icon-1024.png")
OUT_ICO = os.path.join(ROOT, "desktop", "crates", "ph-app", "icons", "icon.ico")
OUT_SHEET = os.path.join(ROOT, "docs", "design", "2.3.0-icons", "icon-sizes.png")
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
SHEET_SIZES = [16, 24, 48, 256]
CELL = 128
PAD = 16


def png_dims(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("不是 PNG")
    return struct.unpack(">II", data[16:24])


def decode(png):
    """只解 8bit RGBA 非隔行 PNG（Edge 与本仓库素材都是这一种）。"""
    width, height = png_dims(png)
    bit, color_type, interlace = png[24], png[25], png[28]
    if (bit, color_type, interlace) != (8, 6, 0):
        raise RuntimeError(f"只支持 8bit RGBA 非隔行：{bit}/{color_type}/{interlace}")
    idat = b""
    pos = 8
    while pos < len(png):
        length = struct.unpack(">I", png[pos:pos + 4])[0]
        tag = png[pos + 4:pos + 8]
        if tag == b"IDAT":
            idat += png[pos + 8:pos + 8 + length]
        pos += 12 + length
    raw = zlib.decompress(idat)
    bpp, stride = 4, width * 4
    pixels = bytearray(width * height * bpp)
    prev = bytearray(stride)
    cursor = 0
    for y in range(height):
        filter_type = raw[cursor]
        cursor += 1
        line = bytearray(raw[cursor:cursor + stride])
        cursor += stride
        for x in range(stride):
            left = line[x - bpp] if x >= bpp else 0
            up = prev[x]
            up_left = prev[x - bpp] if x >= bpp else 0
            if filter_type == 1:
                line[x] = (line[x] + left) & 0xFF
            elif filter_type == 2:
                line[x] = (line[x] + up) & 0xFF
            elif filter_type == 3:
                line[x] = (line[x] + (left + up) // 2) & 0xFF
            elif filter_type == 4:
                pa, pb, pc = abs(up - up_left), abs(left - up_left), abs(left + up - 2 * up_left)
                predictor = left if (pa <= pb and pa <= pc) else (up if pb <= pc else up_left)
                line[x] = (line[x] + predictor) & 0xFF
        pixels[y * stride:(y + 1) * stride] = line
        prev = line
    return width, height, pixels


def encode(width, height, rgba):
    rows = [b"\x00" + bytes(rgba[y * width * 4:(y + 1) * width * 4]) for y in range(height)]
    raw = b"".join(rows)

    def chunk(tag, data):
        return (struct.pack(">I", len(data)) + tag + data
                + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF))

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    return png


def resample(src_w, src_h, src, dst_w, dst_h):
    """面积平均重采样；颜色按 alpha 预乘，避免透明边缘发黑。"""
    out = bytearray(dst_w * dst_h * 4)
    scale_x, scale_y = src_w / dst_w, src_h / dst_h
    for dy in range(dst_h):
        y0, y1 = dy * scale_y, (dy + 1) * scale_y
        for dx in range(dst_w):
            x0, x1 = dx * scale_x, (dx + 1) * scale_x
            acc_r = acc_g = acc_b = acc_a = weight_sum = 0.0
            for sy in range(int(y0), min(src_h, int(y1 + 0.999999) + 1)):
                weight_y = min(sy + 1, y1) - max(sy, y0)
                if weight_y <= 0:
                    continue
                for sx in range(int(x0), min(src_w, int(x1 + 0.999999) + 1)):
                    weight_x = min(sx + 1, x1) - max(sx, x0)
                    if weight_x <= 0:
                        continue
                    weight = weight_x * weight_y
                    base = (sy * src_w + sx) * 4
                    alpha = src[base + 3] / 255.0
                    acc_r += src[base] * alpha * weight
                    acc_g += src[base + 1] * alpha * weight
                    acc_b += src[base + 2] * alpha * weight
                    acc_a += src[base + 3] * weight
                    weight_sum += weight
            if weight_sum <= 0:
                continue
            alpha_sum = acc_a / weight_sum
            target = (dy * dst_w + dx) * 4
            if alpha_sum > 0:
                scale = 255.0 / acc_a
                out[target] = min(255, int(round(acc_r * scale)))
                out[target + 1] = min(255, int(round(acc_g * scale)))
                out[target + 2] = min(255, int(round(acc_b * scale)))
            out[target + 3] = min(255, int(round(alpha_sum)))
    return out


def write_ico(frames):
    header = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    entries = b""
    body = b""
    for size, png in frames:
        dim = 0 if size == 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset)
        body += png
        offset += len(png)
    with open(OUT_ICO, "wb") as handle:
        handle.write(header + entries + body)


def write_sheet(master):
    src_w, src_h, src = master
    width = PAD + len(SHEET_SIZES) * (CELL + PAD)
    height = PAD * 3 + CELL * 2
    canvas = bytearray(width * height * 4)
    for row, background in enumerate(((0xF3, 0xF3, 0xF3), (0x20, 0x20, 0x20))):
        top = PAD + row * (CELL + PAD)
        for y in range(top, top + CELL):
            for x in range(PAD, width - PAD):
                base = (y * width + x) * 4
                canvas[base], canvas[base + 1], canvas[base + 2], canvas[base + 3] = (*background, 255)
    for column, size in enumerate(SHEET_SIZES):
        rgba = resample(src_w, src_h, src, size, size)
        big = resample(size, size, rgba, CELL, CELL)
        for row in range(2):
            top = PAD + row * (CELL + PAD)
            left = PAD + column * (CELL + PAD)
            for y in range(CELL):
                for x in range(CELL):
                    source = (y * CELL + x) * 4
                    alpha = big[source + 3] / 255.0
                    if alpha <= 0:
                        continue
                    target = ((top + y) * width + left + x) * 4
                    for channel in range(3):
                        canvas[target + channel] = int(round(
                            big[source + channel] * alpha + canvas[target + channel] * (1 - alpha)))
                    canvas[target + 3] = 255
    with open(OUT_SHEET, "wb") as handle:
        handle.write(encode(width, height, canvas))


def main():
    master = decode(open(MASTER, "rb").read())
    src_w, src_h, src = master
    print(f"母版 {src_w}x{src_h}（带闪电，全尺寸共用）")
    frames = []
    for size in SIZES:
        rgba = resample(src_w, src_h, src, size, size)
        png = encode(size, size, rgba)
        frames.append((size, png))
        opaque = sum(1 for index in range(3, len(rgba), 4) if rgba[index] > 8)
        print(f"  {size:>3}: 不透明 {opaque * 100 // (size * size):>2}%  {len(png)} B")
    write_ico(frames)
    write_sheet(master)
    print(f"写好 {OUT_ICO} {os.path.getsize(OUT_ICO)} B（{len(frames)} 帧）")
    print(f"复核图 {OUT_SHEET} {os.path.getsize(OUT_SHEET)} B")
    return 0


if __name__ == "__main__":
    sys.exit(main())
