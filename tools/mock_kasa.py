#!/usr/bin/env python3
"""Kleine Test-Steckdose (Kasa HS110, älteres Protokoll) für die Murmel-Tests.

Aufruf: mock_kasa.py PORT LOGDATEI MAC ALIAS
Hört auf TCP und UDP auf PORT (nur Loopback, keine Firewall-Frage). Versteht get_sysinfo und set_relay_state. Verschlüsselung: laufender
Schlüssel ab 171, über TCP mit 4 Byte Länge davor, über UDP ohne. Jede Anfrage steht als Zeile im
Log: "udp sysinfo", "tcp sysinfo", "tcp relay <0|1>".
"""
import json
import socket
import struct
import sys
import threading

port = int(sys.argv[1])
log_path = sys.argv[2]
mac = sys.argv[3]
alias = sys.argv[4]
state = {"on": 0}


def log(line):
    with open(log_path, "a", encoding="utf-8") as f:
        f.write(line + "\n")


def encrypt(data):
    key = 171
    out = bytearray()
    for byte in data:
        key = byte ^ key
        out.append(key)
    return bytes(out)


def decrypt(data):
    key = 171
    out = bytearray()
    for byte in data:
        out.append(byte ^ key)
        key = byte
    return bytes(out)


def answer(kind, request):
    system = request.get("system", {})
    if "get_sysinfo" in system:
        log(f"{kind} sysinfo")
        return {"system": {"get_sysinfo": {"alias": alias, "mac": mac, "model": "HS110(EU)",
                                           "relay_state": state["on"], "err_code": 0}}}
    if "set_relay_state" in system:
        state["on"] = int(system["set_relay_state"]["state"])
        log(f"{kind} relay {state['on']}")
        return {"system": {"set_relay_state": {"err_code": 0}}}
    return {"system": {}}


def tcp_server():
    server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind(("127.0.0.1", port))
    server.listen(5)
    while True:
        conn, _ = server.accept()
        with conn:
            header = conn.recv(4)
            if len(header) < 4:
                continue
            length = struct.unpack(">I", header)[0]
            body = b""
            while len(body) < length:
                chunk = conn.recv(length - len(body))
                if not chunk:
                    break
                body += chunk
            reply = json.dumps(answer("tcp", json.loads(decrypt(body)))).encode()
            conn.sendall(struct.pack(">I", len(reply)) + encrypt(reply))


def udp_server():
    server = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    server.bind(("127.0.0.1", port))
    while True:
        data, sender = server.recvfrom(4096)
        reply = json.dumps(answer("udp", json.loads(decrypt(data)))).encode()
        server.sendto(encrypt(reply), sender)


threading.Thread(target=udp_server, daemon=True).start()
tcp_server()
