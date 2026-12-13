#!/usr/bin/env python3
"""Trägt die Murmel-Texte (scripts/murmel-locale-keys.json) in alle Sprachdateien ein.

Deutsch und Englisch bekommen ihre eigenen Texte, alle anderen Sprachen den englischen Text
(damit `bun run check:translations` grün bleibt). Vorhandene Schlüssel werden nicht überschrieben.
"""
import json
import os
import sys
from collections import OrderedDict

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
locales = os.path.join(root, "src", "i18n", "locales")
keys = json.load(open(os.path.join(root, "scripts", "murmel-locale-keys.json"), encoding="utf-8"),
                 object_pairs_hook=OrderedDict)


def merge(target, source):
    for name, value in source.items():
        if isinstance(value, dict):
            node = target.setdefault(name, OrderedDict())
            merge(node, value)
        elif name not in target:
            target[name] = value


changed = 0
for code in sorted(os.listdir(locales)):
    path = os.path.join(locales, code, "translation.json")
    if not os.path.isfile(path):
        continue
    raw = open(path, encoding="utf-8").read()
    data = json.loads(raw, object_pairs_hook=OrderedDict)
    # Sicherstellen, dass das Schreibformat dem Original entspricht.
    original = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    if original != raw and code == "en":
        print("WARNUNG: Format von en weicht ab", file=sys.stderr)
    merge(data, keys["de"] if code == "de" else keys["en"])
    out = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    if out != raw:
        open(path, "w", encoding="utf-8").write(out)
        changed += 1
print(f"{changed} Sprachdateien aktualisiert")
