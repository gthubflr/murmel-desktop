#!/usr/bin/env python3
"""Kleiner Test-Shelly (Gen2-Schnittstelle) für die Murmel-Tests.

Aufruf: mock_shelly.py PORT LOGDATEI [PASSWORT]
Antwortet auf GET /rpc/Switch.Set?id=0&on=true|false mit 200. Mit PASSWORT verlangt er die
Digest-Anmeldung (Benutzer admin, SHA-256) und antwortet sonst mit 401. Jede Anfrage steht als
Zeile im Log: "<status> <pfad> auth=<ja|nein>".
"""
import hashlib
import re
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

port = int(sys.argv[1])
log_path = sys.argv[2]
password = sys.argv[3] if len(sys.argv) > 3 else ""
REALM = "shellyplus1-aabbccddeeff"
NONCE = "1700000000"


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def log(line):
    with open(log_path, "a", encoding="utf-8") as f:
        f.write(line + "\n")


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):  # keine Ausgabe auf stderr
        pass

    def reply(self, status, headers=None, body=b""):
        self.send_response(status)
        for key, value in (headers or {}).items():
            self.send_header(key, value)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def authorized(self):
        header = self.headers.get("Authorization", "")
        if not header.startswith("Digest "):
            return False
        fields = dict(re.findall(r'(\w+)="?([^",]+)"?', header))
        ha1 = sha(f"admin:{REALM}:{password}")
        ha2 = sha(f"GET:{fields.get('uri', '')}")
        expected = sha(f"{ha1}:{fields.get('nonce')}:{fields.get('nc')}:{fields.get('cnonce')}:auth:{ha2}")
        return fields.get("username") == "admin" and fields.get("response") == expected

    def do_GET(self):
        if not self.path.startswith("/rpc/Switch.Set?id=0&on="):
            log(f"404 {self.path} auth=nein")
            return self.reply(404)
        if password:
            if not self.authorized():
                log(f"401 {self.path} auth=nein")
                challenge = f'Digest qop="auth", realm="{REALM}", nonce="{NONCE}", algorithm=SHA-256'
                return self.reply(401, {"WWW-Authenticate": challenge})
            log(f"200 {self.path} auth=ja")
        else:
            log(f"200 {self.path} auth=nein")
        self.reply(200, {"Content-Type": "application/json"}, b'{"was_on":false}')


HTTPServer(("0.0.0.0", port), Handler).serve_forever()
