import base64
import io
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse

try:
    from PIL import ImageGrab

    HAS_PIL = True
except ImportError:
    HAS_PIL = False

LOCK = threading.Lock()

STATE = {
    "url": "https://example.com",
    "title": "Start Page",
    "history": ["https://example.com"],
    "idx": 0,
    "note": "Ready",
    "imageBase64": "",
}


def capture_screen_base64() -> str:
    if not HAS_PIL:
        return ""
    try:
        img = ImageGrab.grab()
        img.thumbnail((1280, 720))
        buf = io.BytesIO()
        img.save(buf, format="JPEG", quality=70)
        return base64.b64encode(buf.getvalue()).decode("ascii")
    except Exception as e:
        STATE["note"] = f"Capture error: {e}"
        return ""


def update_state(action: str, payload: dict) -> dict:
    with LOCK:
        if action == "navigate":
            url = (payload.get("url") or "").strip()
            if url:
                STATE["history"] = STATE["history"][: STATE["idx"] + 1] + [url]
                STATE["idx"] = len(STATE["history"]) - 1
                STATE["url"] = url
                STATE["title"] = url
                STATE["note"] = f"Navigated to {url}"
        elif action == "back":
            if STATE["idx"] > 0:
                STATE["idx"] -= 1
                STATE["url"] = STATE["history"][STATE["idx"]]
                STATE["title"] = STATE["url"]
                STATE["note"] = "Moved back"
            else:
                STATE["note"] = "At oldest history entry"
        elif action == "forward":
            if STATE["idx"] < len(STATE["history"]) - 1:
                STATE["idx"] += 1
                STATE["url"] = STATE["history"][STATE["idx"]]
                STATE["title"] = STATE["url"]
                STATE["note"] = "Moved forward"
            else:
                STATE["note"] = "At latest history entry"
        elif action == "reload":
            STATE["note"] = f"Reloaded {STATE['url']}"
        elif action == "capture":
            STATE["note"] = "Captured screen"
        else:
            STATE["note"] = f"Unknown action: {action}"

        STATE["imageBase64"] = capture_screen_base64()
        return dict(STATE)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, format: str, *args):
        print("[HTTP]", format % args)

    def _send_json(self, code: int, payload: dict):
        body = json.dumps(payload, ensure_ascii=False).encode("utf8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = urlparse(self.path).path
        if path == "/api/state":
            with LOCK:
                # 画面が未取得なら初回だけキャプチャを試みる
                if not STATE["imageBase64"] and HAS_PIL:
                    STATE["imageBase64"] = capture_screen_base64()
                snapshot = dict(STATE)
            self._send_json(200, snapshot)
        elif path == "/health":
            self._send_json(200, {"ok": True, "pil": HAS_PIL})
        else:
            self._send_json(404, {"error": "not found"})

    def do_POST(self):
        path = urlparse(self.path).path
        if path != "/api/action":
            self._send_json(404, {"error": "not found"})
            return

        length = int(self.headers.get("Content-Length", "0"))
        raw = self.rfile.read(length).decode("utf8") if length > 0 else "{}"
        try:
            data = json.loads(raw or "{}")
        except json.JSONDecodeError:
            self._send_json(400, {"error": "invalid json"})
            return

        action = data.get("type", "")
        updated = update_state(action, data)
        self._send_json(200, updated)


if __name__ == "__main__":
    host = "127.0.0.1"
    port = 8080
    server = ThreadingHTTPServer((host, port), Handler)
    print(f"Listening on http://{host}:{port} (PIL={HAS_PIL})")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nStopping server...")
    finally:
        server.server_close()
