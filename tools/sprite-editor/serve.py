#!/usr/bin/env python3
"""ASHEN EXILE sprite editor server — python3 stdlib only, no dependencies.

Serves the pixel-art editor and the art packs it edits. A pack is a folder of
PNGs under assets/sprites/<pack>/ plus the manifest.json the game wrote there;
`base` is the pristine procedurally baked art, and every other pack is a copy
you can paint over. The game boots whichever pack is named in
assets/sprites/active (or the one passed to --pack).

  GET    /                          the editor
  GET    /api/state                 packs, sprite counts, which one is active
  GET    /api/manifest?pack=P       that pack's manifest.json
  GET    /api/diff?a=P1&b=P2        names of sprites that differ between packs
  GET    /sprite/<name>.png?pack=P  a sprite's pixels
  PUT    /sprite/<name>.png?pack=P  save a sprite (body = PNG bytes)
  DELETE /sprite/<name>.png?pack=P  restore that one sprite from `base`
  POST   /api/pack/new              {"name":"v2","from":"base"} duplicate a pack
  POST   /api/pack/delete           {"name":"v2"}
  POST   /api/active                {"name":"v2"} pick the pack the game boots
  POST   /api/export                {"pack":"base","loadout":"helm_iron,..."}
  GET    /api/icon-status?pack=P    where each weapon icon comes from
  POST   /api/icon-mode             {"pack":"base","item":"axe_carnage",
                                     "mode":"hand"|"weapon"} choose which icon
                                    the game uses; the drawing is kept either way
  POST   /api/sync-icons            {"pack":"base"} point weapon icons at the
                                    weapon sprites they were painted from
  POST   /api/loadout               {"pack":"base","loadout":"axe_carnage"}
                                    adds a player sheet for that gear, and
                                    touches nothing else in the pack
  POST   /api/play                  {"pack":"v2"} launch the game on a pack

Run from anywhere:  python3 tools/sprite-editor/serve.py [port]
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

TOOL_DIR = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(TOOL_DIR))
SPRITES = os.path.join(REPO, "assets", "sprites")
BASE = "base"
ACTIVE_FILE = os.path.join(SPRITES, "active")
NAME_RE = re.compile(r"^[A-Za-z0-9_.-]+$")
SPRITE_RE = re.compile(r"^/sprite/([A-Za-z0-9_]+)\.png$")
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8123


def safe(name):
    return bool(name) and bool(NAME_RE.match(name)) and ".." not in name


def pack_dir(pack):
    return os.path.join(SPRITES, pack)


def list_packs():
    if not os.path.isdir(SPRITES):
        return []
    out = []
    for n in sorted(os.listdir(SPRITES)):
        d = pack_dir(n)
        if not os.path.isdir(d):
            continue
        pngs = [f for f in os.listdir(d) if f.endswith(".png")]
        out.append(
            {
                "name": n,
                "sprites": len(pngs),
                "manifest": os.path.exists(os.path.join(d, "manifest.json")),
                "mtime": int(max([os.path.getmtime(d)] + [os.path.getmtime(os.path.join(d, f)) for f in pngs] or [0])),
            }
        )
    return out


def active_pack():
    """The pack the game will boot: the marker if it names a real pack, else
    `base` when it exists — the same fallback sprite_assets.rs applies."""
    try:
        with open(ACTIVE_FILE) as f:
            name = f.read().strip()
        if name and os.path.isdir(pack_dir(name)):
            return name
    except OSError:
        pass
    return BASE if os.path.isdir(pack_dir(BASE)) else None


def weapon_ids(pack):
    """Weapon ids in a pack, from the manifest the game wrote."""
    try:
        with open(os.path.join(pack_dir(pack), "manifest.json")) as f:
            m = json.load(f)
    except (OSError, ValueError):
        return set()
    return {e["name"][len("weapon_"):] for e in m.get("entries", [])
            if e.get("category") == "weapons" and e["name"].startswith("weapon_")}


MODES_HEADER = (
    "# Where each weapon's inventory icon comes from.\n"
    "#   hand   = the icon in this pack is a drawing, used as it is\n"
    "#   weapon = the icon is redrawn from that weapon's painted sprite\n"
    "# A drawing is kept in hand/ either way, so switching back is free.\n"
)


def read_modes(pack):
    out = {}
    try:
        with open(os.path.join(pack_dir(pack), "icon-modes.txt")) as f:
            for line in f:
                line = line.split("#")[0].strip()
                if "=" in line:
                    k, v = line.split("=", 1)
                    if v.strip() in ("hand", "weapon"):
                        out[k.strip()] = v.strip()
    except OSError:
        pass
    return out


def write_modes(pack, modes):
    body = MODES_HEADER + "".join(f"{k} = {v}\n" for k, v in sorted(modes.items()))
    with open(os.path.join(pack_dir(pack), "icon-modes.txt"), "w") as f:
        f.write(body)


def keep_hand_icon(pack, name, body):
    """A saved weapon icon is a drawing: stash it so it can be switched back to."""
    if not name.startswith("item_"):
        return
    wid = name[len("item_"):]
    if wid not in weapon_ids(pack):
        return
    d = os.path.join(pack_dir(pack), "hand")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, name + ".png"), "wb") as f:
        f.write(body)
    modes = read_modes(pack)
    modes[wid] = "hand"
    write_modes(pack, modes)


def digest(path):
    try:
        with open(path, "rb") as f:
            return hashlib.sha1(f.read()).hexdigest()
    except OSError:
        return None


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):  # one quiet line per request
        sys.stderr.write("%s %s\n" % (self.command or "-", self.path))

    # --- plumbing ---------------------------------------------------------
    def send_bytes(self, code, body, ctype):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def send_json(self, obj, code=200):
        self.send_bytes(code, json.dumps(obj).encode(), "application/json")

    def body_json(self):
        n = int(self.headers.get("Content-Length", 0))
        if not n:
            return {}
        try:
            return json.loads(self.rfile.read(n))
        except ValueError:
            return {}

    def query(self):
        return parse_qs(urlparse(self.path).query)

    def pack_arg(self, default=BASE):
        p = self.query().get("pack", [default])[0]
        return p if safe(p) else default

    # --- GET --------------------------------------------------------------
    def do_GET(self):
        path = urlparse(self.path).path
        if path in ("/", "/index.html"):
            with open(os.path.join(TOOL_DIR, "index.html"), "rb") as f:
                return self.send_bytes(200, f.read(), "text/html; charset=utf-8")

        if path == "/api/state":
            return self.send_json(
                {"packs": list_packs(), "active": active_pack(), "base": BASE}
            )

        if path == "/api/manifest":
            mf = os.path.join(pack_dir(self.pack_arg()), "manifest.json")
            if not os.path.exists(mf):
                return self.send_json(
                    {
                        "error": "no manifest for this pack — run: "
                        "cargo run --release -- --export-sprites"
                    },
                    404,
                )
            with open(mf, "rb") as f:
                return self.send_bytes(200, f.read(), "application/json")

        if path == "/api/diff":
            q = self.query()
            a = q.get("a", [BASE])[0]
            b = q.get("b", [BASE])[0]
            if not (safe(a) and safe(b)):
                return self.send_json({"error": "bad pack name"}, 400)
            da, db = pack_dir(a), pack_dir(b)
            names = set()
            for d in (da, db):
                if os.path.isdir(d):
                    names |= {f[:-4] for f in os.listdir(d) if f.endswith(".png")}
            changed = [
                n
                for n in sorted(names)
                if digest(os.path.join(da, n + ".png")) != digest(os.path.join(db, n + ".png"))
            ]
            return self.send_json({"a": a, "b": b, "changed": changed})

        if path == "/api/icon-status":
            pack = self.pack_arg()
            cmd = ["cargo", "run", "--release", "-q", "--", "--icon-status", "--pack", pack]
            try:
                r = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, timeout=1800)
                line = next((l for l in r.stdout.splitlines() if l.startswith("{")), "")
                if not line:
                    return self.send_json({"error": (r.stdout + r.stderr)[-300:]}, 500)
                return self.send_bytes(200, line.encode(), "application/json")
            except Exception as e:  # noqa: BLE001
                return self.send_json({"error": str(e)}, 500)

        m = SPRITE_RE.match(path)
        if m:
            pack = self.pack_arg()
            p = os.path.join(pack_dir(pack), m.group(1) + ".png")
            if not os.path.exists(p):
                return self.send_json({"error": "not found"}, 404)
            with open(p, "rb") as f:
                return self.send_bytes(200, f.read(), "image/png")

        self.send_json({"error": "not found"}, 404)

    # --- PUT / DELETE -----------------------------------------------------
    def do_PUT(self):
        m = SPRITE_RE.match(urlparse(self.path).path)
        if not m:
            return self.send_json({"error": "bad sprite name"}, 400)
        pack = self.pack_arg()
        n = int(self.headers.get("Content-Length", 0))
        body = self.rfile.read(n)
        if body[:8] != b"\x89PNG\r\n\x1a\n":
            return self.send_json({"error": "body is not a PNG"}, 400)
        d = pack_dir(pack)
        if not os.path.isdir(d):
            return self.send_json({"error": f"no such pack: {pack}"}, 404)
        with open(os.path.join(d, m.group(1) + ".png"), "wb") as f:
            f.write(body)
        keep_hand_icon(pack, m.group(1), body)
        self.send_json({"ok": True})

    def do_DELETE(self):
        m = SPRITE_RE.match(urlparse(self.path).path)
        if not m:
            return self.send_json({"error": "bad sprite name"}, 400)
        pack = self.pack_arg()
        name = m.group(1) + ".png"
        src = os.path.join(pack_dir(BASE), name)
        dst = os.path.join(pack_dir(pack), name)
        if not os.path.exists(src):
            return self.send_json({"error": "no baked sprite to restore from"}, 404)
        shutil.copyfile(src, dst)
        self.send_json({"ok": True})

    # --- POST -------------------------------------------------------------
    def do_POST(self):
        path = urlparse(self.path).path
        body = self.body_json()

        if path == "/api/pack/new":
            name = body.get("name", "").strip()
            src = body.get("from", BASE)
            if not safe(name) or not safe(src):
                return self.send_json({"error": "bad pack name"}, 400)
            if os.path.isdir(pack_dir(name)):
                return self.send_json({"error": f"pack '{name}' already exists"}, 409)
            if not os.path.isdir(pack_dir(src)):
                return self.send_json({"error": f"no such pack: {src}"}, 404)
            shutil.copytree(pack_dir(src), pack_dir(name))
            return self.send_json({"ok": True, "name": name})

        if path == "/api/pack/delete":
            name = body.get("name", "")
            if not safe(name):
                return self.send_json({"error": "bad pack name"}, 400)
            if name == BASE:
                return self.send_json(
                    {"error": "the base pack is the baked art — re-export instead"}, 400
                )
            if os.path.isdir(pack_dir(name)):
                shutil.rmtree(pack_dir(name))
            if active_pack() == name:
                os.remove(ACTIVE_FILE)
            return self.send_json({"ok": True})

        if path == "/api/active":
            name = body.get("name") or ""
            if name and not safe(name):
                return self.send_json({"error": "bad pack name"}, 400)
            os.makedirs(SPRITES, exist_ok=True)
            if not name:
                if os.path.exists(ACTIVE_FILE):
                    os.remove(ACTIVE_FILE)
            else:
                if not os.path.isdir(pack_dir(name)):
                    return self.send_json({"error": f"no such pack: {name}"}, 404)
                with open(ACTIVE_FILE, "w") as f:
                    f.write(name + "\n")
            return self.send_json({"ok": True, "active": active_pack()})

        if path == "/api/export":
            pack = body.get("pack") or BASE
            loadout = (body.get("loadout") or "").strip()
            if not safe(pack):
                return self.send_json({"error": "bad pack name"}, 400)
            cmd = ["cargo", "run", "--release", "--", "--export-sprites", "--pack", pack]
            if loadout:
                cmd += ["--loadout", loadout]
            try:
                r = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, timeout=1800)
                return self.send_json(
                    {"ok": r.returncode == 0, "output": (r.stdout + r.stderr)[-4000:]}
                )
            except Exception as e:  # noqa: BLE001
                return self.send_json({"ok": False, "output": str(e)}, 500)

        if path == "/api/icon-mode":
            pack = body.get("pack") or BASE
            it = (body.get("item") or "").strip()
            mode = (body.get("mode") or "").strip()
            if not safe(pack) or not safe(it) or mode not in ("hand", "weapon"):
                return self.send_json({"error": "bad pack, item or mode"}, 400)
            cmd = ["cargo", "run", "--release", "-q", "--",
                   "--icon-mode", f"{it}={mode}", "--pack", pack]
            try:
                r = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, timeout=1800)
                return self.send_json(
                    {"ok": r.returncode == 0, "output": (r.stdout + r.stderr)[-4000:]}
                )
            except Exception as e:  # noqa: BLE001
                return self.send_json({"ok": False, "output": str(e)}, 500)

        if path == "/api/sync-icons":
            pack = body.get("pack") or BASE
            if not safe(pack):
                return self.send_json({"error": "bad pack name"}, 400)
            cmd = ["cargo", "run", "--release", "--", "--sync-icons", "--pack", pack]
            try:
                r = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, timeout=1800)
                return self.send_json(
                    {"ok": r.returncode == 0, "output": (r.stdout + r.stderr)[-4000:]}
                )
            except Exception as e:  # noqa: BLE001
                return self.send_json({"ok": False, "output": str(e)}, 500)

        if path == "/api/loadout":
            pack = body.get("pack") or BASE
            loadout = (body.get("loadout") or "").strip()
            if not safe(pack) or not loadout:
                return self.send_json({"error": "bad pack or loadout"}, 400)
            cmd = ["cargo", "run", "--release", "--", "--add-loadout", loadout, "--pack", pack]
            if body.get("force"):
                cmd.append("--force")
            try:
                r = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, timeout=1800)
                return self.send_json(
                    {"ok": r.returncode == 0, "output": (r.stdout + r.stderr)[-4000:]}
                )
            except Exception as e:  # noqa: BLE001
                return self.send_json({"ok": False, "output": str(e)}, 500)

        if path == "/api/play":
            pack = body.get("pack") or active_pack() or BASE
            loadout = (body.get("loadout") or "").strip()
            if not safe(pack):
                return self.send_json({"error": "bad pack name"}, 400)
            cmd = ["cargo", "run", "--release", "--", "--auto", "--pack", pack]
            if loadout:
                cmd += ["--loadout", loadout]
            try:
                subprocess.Popen(cmd, cwd=REPO, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                return self.send_json({"ok": True, "cmd": " ".join(cmd)})
            except Exception as e:  # noqa: BLE001
                return self.send_json({"ok": False, "output": str(e)}, 500)

        self.send_json({"error": "not found"}, 404)


if __name__ == "__main__":
    try:
        srv = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    except OSError as e:
        if e.errno == 98:
            sys.exit(
                f"port {PORT} is already in use (another serve.py?).\n"
                f"Stop it with:  pkill -f sprite-editor/serve.py\n"
                f"or pick another port:  python3 {sys.argv[0]} {PORT + 1}"
            )
        raise
    if not os.path.isdir(pack_dir(BASE)):
        print("no base pack yet — run: cargo run --release -- --export-sprites")
    print(f"ASHEN EXILE sprite editor: http://127.0.0.1:{PORT}/")
    print(f"packs: {SPRITES}   active: {active_pack() or '(baked art)'}")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
