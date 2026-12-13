#!/usr/bin/env python3
"""Zeichnet das Murmel-Logo: violetter Kreis, weißes Mikrofon mit Schallwellen.

Geometrie wie der schwebende Knopf der Android-App (OverlayService.kt), dazu Schallwellen.
Aufruf: make_logo.py AUSGABEORDNER   (legt logo.png (1024 px) und die Tray-Symbole an)
"""
import math
import sys
from PIL import Image, ImageDraw

PURPLE = (124, 58, 237)
RED = (229, 72, 77)
AMBER = (217, 154, 43)
WHITE = (255, 255, 255)
SCALE = 4  # Zeichnen in vierfacher Größe, dann verkleinern (glatte Kanten)


def draw_logo(size, color=PURPLE, waves=True, badge=None, circle=True):
    s = size * SCALE
    image = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)
    cx = cy = s / 2
    r = s / 2 - s * 0.01
    if circle:
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color + (255,))

    w = h = s
    # Kapsel
    mw = w * 0.17
    d.rounded_rectangle(
        [cx - mw, cy - h * 0.27, cx + mw, cy + h * 0.03], radius=mw, fill=WHITE + (255,)
    )
    stroke = max(2, int(w * 0.045))
    # Halter: Halbkreis unter der Kapsel
    box = [cx - w * 0.25, cy - h * 0.23, cx + w * 0.25, cy + h * 0.17]
    d.arc(box, 0, 180, fill=WHITE + (255,), width=stroke)
    # Stiel und Fuß
    d.line([cx, cy + h * 0.17, cx, cy + h * 0.27], fill=WHITE + (255,), width=stroke)
    d.line(
        [cx - w * 0.1, cy + h * 0.27, cx + w * 0.1, cy + h * 0.27],
        fill=WHITE + (255,),
        width=stroke,
    )
    if waves:
        # Eigene Ebene und Alpha-Mischung, sonst werden halbtransparente Pixel grau.
        layer = Image.new("RGBA", (s, s), (0, 0, 0, 0))
        ld = ImageDraw.Draw(layer)
        wave = max(2, int(w * 0.032))
        mid = cy - h * 0.12
        for radius, alpha in ((w * 0.34, 255), (w * 0.43, 150)):
            box = [cx - radius, mid - radius, cx + radius, mid + radius]
            ld.arc(box, -38, 38, fill=WHITE + (alpha,), width=wave)
            ld.arc(box, 142, 218, fill=WHITE + (alpha,), width=wave)
        image = Image.alpha_composite(image, layer)
        d = ImageDraw.Draw(image)
    if badge:
        br = s * 0.14
        bx, by = s * 0.80, s * 0.80
        d.ellipse([bx - br, by - br, bx + br, by + br], fill=badge + (255,), outline=WHITE + (255,), width=int(s * 0.018))
    return image.resize((size, size), Image.LANCZOS)


def main(out):
    import os

    os.makedirs(out, exist_ok=True)
    draw_logo(1024).save(os.path.join(out, "logo.png"))
    tray = {
        "tray_idle": dict(color=PURPLE),
        "tray_recording": dict(color=RED),
        "tray_transcribing": dict(color=AMBER),
        "tray_idle_warning": dict(color=PURPLE, badge=AMBER),
    }
    for name, kw in tray.items():
        # kleine Größen: ohne zarte Außenwelle lesbarer
        icon = draw_logo(64, waves=True, **kw)
        icon.save(os.path.join(out, f"{name}.png"))
        icon.save(os.path.join(out, f"{name}_dark.png"))
    draw_logo(64).save(os.path.join(out, "handy.png"))
    draw_logo(64, badge=AMBER).save(os.path.join(out, "handy_warning.png"))
    draw_logo(64, color=RED).save(os.path.join(out, "recording.png"))
    draw_logo(64, color=AMBER).save(os.path.join(out, "transcribing.png"))


if __name__ == "__main__":
    main(sys.argv[1])
