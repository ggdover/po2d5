"""Turn the rendered frames into ASHEN EXILE's player spritesheet.

For each frame: box-downsample the 4x render, read the material-ID pass to learn
which palette group every pixel belongs to, pick the shade from the lit pass's
luminance, harden the alpha, and draw the outline the game's own baker would
have drawn. Then lay every frame out in the (frames x anims*8dirs) grid the
game's Sheet expects.
"""
import os, sys, json, zlib, struct
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from anims import ANIMS, DIRS
from palette import GROUPS, ORDER, OUTLINE, hex_to_rgb, flat_table

TMP = "/tmp/claude-1000/spriterender"
OUTDIR = sys.argv[-1]
SS = 4
FW = int(os.environ.get("FW", "72"))
FH = int(os.environ.get("FH", "66"))
AX, AY = FW // 2, int(os.environ.get("AY", "54"))
ALPHA_CUT = 0.42


try:
    import bpy

    def read_png(path):
        """Blender's own loader: the pure-Python decoder below would take an
        hour over fifteen hundred frames."""
        img = bpy.data.images.load(path)
        a = np.array(img.pixels[:], dtype=np.float32).reshape(img.size[1], img.size[0], 4)
        bpy.data.images.remove(img)
        return (a[::-1] * 255.0).astype(np.uint8)
except ImportError:
    bpy = None


def read_png_slow(path):
    d = open(path, "rb").read()
    i, idat, w, h, ct = 8, b"", 0, 0, 6
    while i < len(d):
        ln = struct.unpack(">I", d[i:i + 4])[0]
        typ = d[i + 4:i + 8]
        if typ == b"IHDR":
            w, h, _, ct = struct.unpack(">IIBB", d[i + 8:i + 18])
        elif typ == b"IDAT":
            idat += d[i + 8:i + 8 + ln]
        i += 12 + ln
    raw = zlib.decompress(idat)
    bpp = 4 if ct == 6 else 3
    stride = w * bpp
    out = np.zeros((h, w, 4), dtype=np.uint8)
    prev = np.zeros(stride, dtype=np.int32)
    p = 0
    for y in range(h):
        f = raw[p]; p += 1
        line = np.frombuffer(raw[p:p + stride], dtype=np.uint8).astype(np.int32).copy()
        p += stride
        if f == 1:
            for x in range(bpp, stride):
                line[x] = (line[x] + line[x - bpp]) & 255
        elif f == 2:
            line = (line + prev) & 255
        elif f == 3:
            for x in range(stride):
                a = line[x - bpp] if x >= bpp else 0
                line[x] = (line[x] + ((a + prev[x]) >> 1)) & 255
        elif f == 4:
            for x in range(stride):
                a = line[x - bpp] if x >= bpp else 0
                c = prev[x - bpp] if x >= bpp else 0
                b = prev[x]
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[x] = (line[x] + pr) & 255
        prev = line
        px = line.reshape(w, bpp)
        out[y, :, :bpp] = px
        if bpp == 3:
            out[y, :, 3] = 255
    return out


def write_png(path, arr):
    h, w, _ = arr.shape
    raw = b"".join(b"\x00" + arr[y].tobytes() for y in range(h))

    def ck(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    open(path, "wb").write(
        b"\x89PNG\r\n\x1a\n"
        + ck(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
        + ck(b"IDAT", zlib.compress(raw, 9))
        + ck(b"IEND", b""))


def box_down(a, n):
    h, w, c = a.shape
    return a.reshape(h // n, n, w // n, n, c).mean(axis=(1, 3))


PAL, SPANS = flat_table()
PAL_A = np.array(PAL, dtype=np.float32)
ID_COLS = {name: np.array(GROUPS[name][0], dtype=np.float32) * 255.0 for name in ORDER}
OUT_RGB = np.array(hex_to_rgb(OUTLINE), dtype=np.uint8)


def group_of(idp):
    """Which palette group each pixel belongs to, straight off the flat ID
    pass — no guessing from hue, so a dark fold of cloth cannot fall into the
    leather ramp."""
    ida = np.maximum(idp[:, :, 3:4], 1.0)
    idrgb = idp[:, :, :3] / ida * 255.0
    bestd = np.full(idrgb.shape[:2], 1e18, dtype=np.float32)
    gidx = np.zeros(idrgb.shape[:2], dtype=np.int32)
    for gi, name in enumerate(ORDER):
        d = ((idrgb - ID_COLS[name]) ** 2).sum(axis=2)
        m = d < bestd
        bestd = np.where(m, d, bestd)
        gidx = np.where(m, gi, gidx)
    return gidx


def luminance(lit):
    rgb = lit[:, :, :3] / np.maximum(lit[:, :, 3:4], 1.0) * 255.0
    return (0.2126 * rgb[:, :, 0] + 0.7152 * rgb[:, :, 1] + 0.0722 * rgb[:, :, 2]) / 255.0


def load_pair(lit_path, id_path):
    lit = box_down(read_png(lit_path).astype(np.float32), SS)
    idp = box_down(read_png(id_path).astype(np.float32), SS)
    return lit, idp


def convert(lit, idp, bands):
    """One frame: shade by the group's global luminance bands, harden the alpha
    and draw the outline the game's own baker would have drawn."""
    alpha = lit[:, :, 3] / 255.0
    solid = alpha >= ALPHA_CUT
    out = np.zeros((FH, FW, 4), dtype=np.uint8)
    if not solid.any():
        return out
    gidx = group_of(idp)
    lum = luminance(lit)
    for gi, name in enumerate(ORDER):
        start, count = SPANS[name]
        m = solid & (gidx == gi)
        if not m.any():
            continue
        idx = np.digitize(lum[m], bands[name])
        idx = np.clip(idx, 0, count - 1)
        out[m, :3] = PAL_A[start + idx].astype(np.uint8)
        out[m, 3] = 255

    s = out[:, :, 3] > 40
    nb = np.zeros_like(s)
    nb[1:, :] |= s[:-1, :]
    nb[:-1, :] |= s[1:, :]
    nb[:, 1:] |= s[:, :-1]
    nb[:, :-1] |= s[:, 1:]
    edge = nb & ~s
    out[edge, :3] = OUT_RGB
    out[edge, 3] = 255
    return out


def main():
    max_frames = max(a[4] for a in ANIMS)
    rows = len(ANIMS) * DIRS
    manifest = {"fw": FW, "fh": FH, "ax": AX, "ay": AY, "dirs": DIRS, "anims": []}

    # --- pass one: read everything, and learn how each group is lit ---------
    cache = {}
    samples = {name: [] for name in ORDER}
    for name, clip, f0f, f1f, n, fps, loop in ANIMS:
        for d in range(DIRS):
            for fi in range(n):
                lp = f"{TMP}/lit/{name}_{d}_{fi}.png"
                ip = f"{TMP}/id/{name}_{d}_{fi}.png"
                if not os.path.exists(lp) or not os.path.exists(ip):
                    continue
                lit, idp = load_pair(lp, ip)
                cache[(name, d, fi)] = (lit, idp)
                solid = lit[:, :, 3] / 255.0 >= ALPHA_CUT
                if not solid.any():
                    continue
                g = group_of(idp)
                lum = luminance(lit)
                for gi, gname in enumerate(ORDER):
                    m = solid & (g == gi)
                    if m.any():
                        samples[gname].append(lum[m][::3])
        print(f"  read {name}", flush=True)

    # Bands are computed once over every frame rather than per frame: a surface
    # that keeps the same shade from frame to frame is what stops the sprite
    # boiling as it animates.
    bands = {}
    for gname in ORDER:
        _, count = SPANS[gname]
        if samples[gname]:
            v = np.concatenate(samples[gname])
            qs = [np.percentile(v, 100.0 * (i + 1) / count) for i in range(count - 1)]
        else:
            qs = [i / count for i in range(1, count)]
        bands[gname] = np.array(qs, dtype=np.float32)
        print(f"  {gname:8s} bands {[round(float(x), 3) for x in bands[gname]]}")

    # --- pass two: write the sheet -----------------------------------------
    sheet = np.zeros((rows * FH, max_frames * FW, 4), dtype=np.uint8)
    row = 0
    clipped = 0
    for name, clip, f0f, f1f, n, fps, loop in ANIMS:
        manifest["anims"].append(
            {"id": name, "row": row, "frames": n, "fps": fps, "looping": loop})
        for d in range(DIRS):
            for fi in range(n):
                pair = cache.get((name, d, fi))
                if pair is None:
                    continue
                cell = convert(pair[0], pair[1], bands)
                a = cell[:, :, 3] > 0
                if a.any():
                    ys, xs = np.nonzero(a)
                    if xs.min() == 0 or xs.max() == FW - 1 or ys.min() == 0 or ys.max() == FH - 1:
                        clipped += 1
                sheet[(row + d) * FH:(row + d + 1) * FH, fi * FW:(fi + 1) * FW] = cell
        row += DIRS
    os.makedirs(OUTDIR, exist_ok=True)
    write_png(os.path.join(OUTDIR, "player.png"), sheet)
    json.dump(manifest, open(os.path.join(OUTDIR, "player.json"), "w"), indent=1)
    print(f"sheet {sheet.shape[1]}x{sheet.shape[0]}  clipped frames: {clipped}")


if __name__ == "__main__":
    main()
