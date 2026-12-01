#!/usr/bin/env python3
"""Un finto Ollama per provare l'installazione guidata dell'IA senza internet (ADR 0072).

Risponde come Ollama su OLLAMA_HOST: /api/version, /api/tags, /api/pull (con il progresso, lento),
/api/delete, /api/ps. I modelli «scaricati» sono file vuoti in OLLAMA_MODELS. Solo per le prove.
"""
import json
import os
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MODELS = os.environ.get("OLLAMA_MODELS", ".")
TOTAL = 300_000_000


def installed():
    os.makedirs(MODELS, exist_ok=True)
    return sorted(f[:-6] for f in os.listdir(MODELS) if f.endswith(".finto"))


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def body(self):
        n = int(self.headers.get("Content-Length", 0))
        return json.loads(self.rfile.read(n) or b"{}")

    def send_json(self, obj, code=200):
        data = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/api/version":
            self.send_json({"version": "0.0.0-finto"})
        elif self.path == "/api/tags":
            self.send_json({"models": [{"name": m} for m in installed()]})
        elif self.path == "/api/ps":
            self.send_json({"models": []})
        else:
            self.send_json({"error": "not found"}, 404)

    def do_POST(self):
        if self.path != "/api/pull":
            self.send_json({"error": "not found"}, 404)
            return
        model = self.body().get("model", "")
        if model.startswith("inesistente"):
            self.send_json({"error": "pull model manifest: file does not exist"}, 500)
            return
        self.send_response(200)
        self.send_header("Content-Type", "application/x-ndjson")
        self.end_headers()
        try:
            self.wfile.write(b'{"status":"pulling manifest"}\n')
            for i in range(1, 41):
                line = {"status": "pulling abc", "digest": "sha256:abc", "total": TOTAL,
                        "completed": TOTAL * i // 40}
                self.wfile.write((json.dumps(line) + "\n").encode())
                self.wfile.flush()
                time.sleep(0.15)
            open(os.path.join(MODELS, model + ".finto"), "w").close()
            self.wfile.write(b'{"status":"verifying sha256 digest"}\n{"status":"success"}\n')
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_DELETE(self):
        model = self.body().get("model", "")
        path = os.path.join(MODELS, model + ".finto")
        if os.path.exists(path):
            os.remove(path)
            self.send_json({})
        else:
            self.send_json({"error": "model not found"}, 404)


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] != "serve":
        print("finto ollama: solo «serve»")
        sys.exit(0)
    host, port = os.environ.get("OLLAMA_HOST", "127.0.0.1:11434").rsplit(":", 1)
    ThreadingHTTPServer((host, int(port)), H).serve_forever()
