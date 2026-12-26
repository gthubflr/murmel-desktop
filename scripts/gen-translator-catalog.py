#!/usr/bin/env python3
"""Erzeugt src-tauri/src/translator/catalog.json: Textübersetzer (Opus-MT je Paar, NLLB als ein Modell).

Quelle: fertig umgewandelte CTranslate2-Modelle bei Hugging Face. Pro Datei werden Größe und (bei großen
Dateien) SHA-256 festgehalten, dazu die Revision, damit ein Download immer dasselbe liefert.
Aufruf: python3 -I scripts/gen-translator-catalog.py
"""
import concurrent.futures as cf
import json
import os
import time
import urllib.error
import urllib.request

LANGS = "bg cs da de el en es et fi fr ga hr hu it lt lv mt nl pl pt ro sk sl sv ru uk".split()
OPUS_FILES = ["model.bin", "config.json", "shared_vocabulary.json", "source.spm", "target.spm"]
NLLB_REPO = "JustFrederik/nllb-200-distilled-600M-ct2-int8"
NLLB_FILES = ["model.bin", "config.json", "shared_vocabulary.txt", "sentencepiece.bpe.model"]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src-tauri", "src", "translator", "catalog.json")


def info(repo):
    u = f"https://huggingface.co/api/models/{repo}?blobs=true"
    for _ in range(6):
        try:
            with urllib.request.urlopen(u, timeout=30) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            if e.code == 429:  # gedrosselt: warten und noch einmal
                time.sleep(int(e.headers.get("Retry-After", "200")) + 5)
                continue
            return None
        except Exception:
            return None
    return None


def files_of(d, names):
    by = {s["rfilename"]: s for s in d["siblings"]}
    out = []
    for n in names:
        s = by.get(n)
        if not s:
            return None
        e = {"name": n, "size": s["size"]}
        sha = (s.get("lfs") or {}).get("sha256")
        if sha:
            e["sha256"] = sha
        out.append(e)
    return out


def pick_files(d):
    """Welche Dateien ein CTranslate2-Modell zum Laden braucht (Namen unterscheiden sich je Repo)."""
    names = [x["rfilename"] for x in d["siblings"]]
    need = ["model.bin", "config.json", "source.spm", "target.spm"]
    vocab = [n for n in names if n.startswith(("shared_vocabulary.", "source_vocabulary.", "target_vocabulary."))]
    if not all(n in names for n in need) or not vocab:
        return None
    return files_of(d, need + sorted(vocab))


def opus(pair):
    a, b = pair
    # Quellen in dieser Reihenfolge: das erste Repo mit allen nötigen Dateien gewinnt.
    for repo in (
        f"gaudi/opus-mt-{a}-{b}-ctranslate2",
        f"michaelfeil/ct2fast-opus-mt-{a}-{b}",
        f"ooeoeo/opus-mt-{a}-{b}-ct2-float16",
    ):
        d = info(repo)
        if not d:
            continue
        f = pick_files(d)
        if f:
            return {
                "id": f"opus-{a}-{b}", "kind": "opus", "name": f"Opus-MT {a}→{b}", "repository": repo,
                "revision": d["sha"], "license": "CC-BY-4.0", "source": a, "target": b, "files": f,
            }
    return None


def main():
    # Schon vorhandene Einträge bleiben (bei gedrosseltem Zugriff lässt sich der Lauf wiederholen).
    have = {}
    if os.path.exists(OUT):
        with open(OUT, encoding="utf-8") as fh:
            have = {m["id"]: m for m in json.load(fh)["models"] if m["kind"] == "opus"}
    pairs = [(a, b) for a in LANGS for b in LANGS if a != b and f"opus-{a}-{b}" not in have]
    with cf.ThreadPoolExecutor(2) as ex:
        models = list(have.values()) + [m for m in ex.map(opus, pairs) if m]
    d = info(NLLB_REPO)
    nllb = {
        "id": "nllb-200-600m", "kind": "nllb", "name": "NLLB-200 (600M, ein Modell für alle Sprachen)",
        "repository": NLLB_REPO, "revision": d["sha"], "license": "CC-BY-NC-4.0",
        "languages": LANGS, "files": files_of(d, NLLB_FILES),
    }
    models.append(nllb)
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump({"version": 1, "models": models}, fh, ensure_ascii=False, indent=1)
    print(len(models), "Modelle ->", os.path.normpath(OUT))


main()
