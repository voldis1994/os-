#!/usr/bin/env python3
"""Local HTTP search mock for NEURO-X auto-research tests (guest sees 10.0.2.2)."""
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs, urlparse

PORT = int(__import__("os").environ.get("NX_MOCK_PORT", "8080"))

HOME = b"""<!doctype html><html><body>
<h1>NX mock search</h1>
<form method="get" action="/find">
<input type="text" name="q" />
<input type="submit" value="go" />
</form>
</body></html>"""


class H(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def do_GET(self):
        u = urlparse(self.path)
        if u.path in ("/", "/index.html"):
            body = HOME
        elif u.path == "/find":
            q = (parse_qs(u.query).get("q") or [""])[0].lower()
            links = []
            facts = []
            if "pine" in q or "tree" in q:
                links.append(b'<a href="/pine">Pine article</a>')
                facts.append(b"Pine is a type of tree.")
            if "robin" in q or "bird" in q:
                links.append(b'<a href="/robin">Robin article</a>')
                facts.append(b"Robin is a type of bird.")
            if "france" in q or "capital" in q:
                facts.append(b"Paris is a type of capital.")
            body = (
                b"<html><body><h1>Results</h1><p>"
                + b" ".join(links)
                + b"</p><p>"
                + b" ".join(facts)
                + b"</p></body></html>"
            )
        elif u.path == "/pine":
            body = b"<html><body>Pine is a type of tree. Conifers grow tall.</body></html>"
        elif u.path == "/robin":
            body = b"<html><body>Robin is a type of bird.</body></html>"
        else:
            self.send_response(404)
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    HTTPServer(("0.0.0.0", PORT), H).serve_forever()
