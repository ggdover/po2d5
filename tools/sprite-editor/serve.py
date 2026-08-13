#!/usr/bin/env python3
"""ASHEN EXILE sprite editor server — zero dependencies, python3 stdlib only.

Serves the pixel-art editor UI and reads/writes sprite PNGs:

  GET    /                    editor UI (index.html)
  GET    /api/manifest        assets/sprites/manifest.json (from --export-sprites)
  GET    /api/overrides       JSON list of sprite names that have an override
  GET    /sprite/<name>.png   override if present, else generated
  GET    /sprite/<name>.png?v=gen   always the generated (pristine) version
  PUT    /sprite/<name>.png   save an override (request body = PNG bytes)
  DELETE /sprite/<name>.png   delete the override (revert to generated)
  POST   /api/export          re-run `cargo run -- --export-sprites`

Run from anywhere:  python3 tools/sprite-editor/serve.py [port]
"""
import json
import os
import re
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

TOOL_DIR = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(TOOL_DIR))
SPRITES = os.path.join(REPO, "assets", "sprites")
GENERATED = os.path.join(SPRITES, "generated")
NAME_RE = re.compile(r"^[a-z0-9_]+$")
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8123


def sprite_name(path):
    m = re.match(r"^/sprite/([a-z0-9_]+)\.png$", path)
    return m.group(1) if m else None


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):  # quieter log
        sys.stderr.write("%s %s\n" % (self.command or "-", self.path))

    def send_bytes(self, code, body, ctype):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def send_json(self, obj, code=200):
        self.send_bytes(code, json.dumps(obj).encode(), "application/json")

    def do_GET(self):
        path = self.path.split("?")[0]
        query = self.path.split("?")[1] if "?" in self.path else ""
        if path == "/" or path == "/index.html":
            with open(os.path.join(TOOL_DIR, "index.html"), "rb") as f:
                return self.send_bytes(200, f.read(), "text/html; charset=utf-8")
        if path == "/api/manifest":
            mf = os.path.join(SPRITES, "manifest.json")
            if not os.path.exists(mf):
                return self.send_json(
                    {"error": "manifest.json not found — run: cargo run -- --export-sprites"}, 404
                )
            with open(mf, "rb") as f:
                return self.send_bytes(200, f.read(), "application/json")
        if path == "/api/overrides":
            names = []
            if os.path.isdir(SPRITES):
                for fn in os.listdir(SPRITES):
                    if fn.endswith(".png"):
                        names.append(fn[:-4])
            return self.send_json(sorted(names))
        name = sprite_name(path)
        if name:
            override = os.path.join(SPRITES, name + ".png")
            gen = os.path.join(GENERATED, name + ".png")
            pick = gen if "v=gen" in query else (override if os.path.exists(override) else gen)
            if not os.path.exists(pick):
                return self.send_json({"error": "not found"}, 404)
            with open(pick, "rb") as f:
                return self.send_bytes(200, f.read(), "image/png")
        self.send_json({"error": "not found"}, 404)

    def do_PUT(self):
        name = sprite_name(self.path.split("?")[0])
        if not name:
            return self.send_json({"error": "bad sprite name"}, 400)
        n = int(self.headers.get("Content-Length", 0))
        body = self.rfile.read(n)
        if body[:8] != b"\x89PNG\r\n\x1a\n":
            return self.send_json({"error": "body is not a PNG"}, 400)
        os.makedirs(SPRITES, exist_ok=True)
        with open(os.path.join(SPRITES, name + ".png"), "wb") as f:
            f.write(body)
        self.send_json({"ok": True})

    def do_DELETE(self):
        name = sprite_name(self.path.split("?")[0])
        if not name:
            return self.send_json({"error": "bad sprite name"}, 400)
        p = os.path.join(SPRITES, name + ".png")
        if os.path.exists(p):
            os.remove(p)
        self.send_json({"ok": True})

    def do_POST(self):
        if self.path.split("?")[0] == "/api/export":
            try:
                r = subprocess.run(
                    ["cargo", "run", "--", "--export-sprites"],
                    cwd=REPO, capture_output=True, text=True, timeout=600,
                )
                out = (r.stdout + r.stderr)[-4000:]
                return self.send_json({"ok": r.returncode == 0, "output": out})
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
    print(f"ASHEN EXILE sprite editor: http://127.0.0.1:{PORT}/")
    print(f"sprites dir: {SPRITES}")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
