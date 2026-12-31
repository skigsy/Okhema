# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
"""Check the visible Memory labels, including lettering converted to paths."""
from base64 import b64decode, b64encode
from hashlib import sha256
from pathlib import Path

from playwright.sync_api import sync_playwright

MEDIA = Path(__file__).resolve().parents[1] / "docs/media"
# Approved PNG labels at native size. Hash decoded pixels so recompression is harmless.
CHARTS = {
    "capabilities.png": ([384, 3132, 600, 156], "e8b6fe70e7bf358ca65234514fc5b25138e7257eb80d16cb1608c5b15f2c3d78"),
    "capabilities-wide.png": ([705, 2370, 660, 180], "df5ec8d5eed5b5943d323d6f70d4d7e55454a6ce1ed5999b81924296d694768d"),
}


def pixels(page, data, kind, box):
    url = f"data:image/{kind};base64," + b64encode(data).decode()
    encoded = page.evaluate("""async ([url, [x, y, w, h]]) => {
        const image = new Image();
        image.src = url;
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext("2d");
        ctx.drawImage(image, -x, -y);
        const rgba = ctx.getImageData(0, 0, w, h).data;
        return btoa(Array.from(rgba, c => String.fromCharCode(c)).join(""));
    }""", [url, box])
    return b64decode(encoded)


def check(page, media):
    failures = []
    for name, (box, expected) in CHARTS.items():
        digest = sha256(pixels(page, (media / name).read_bytes(), "png", box)).hexdigest()
        if digest != expected:
            failures.append(f"{name} label changed ({digest})")

    # Render the expected lettering in the same browser so font fallback is identical.
    reference = b'''<svg xmlns="http://www.w3.org/2000/svg" width="936" height="336">
        <text x="468" y="178" text-anchor="middle" font-family="Georgia,serif"
              font-size="30" fill="#ffdf9f">Memory</text></svg>'''
    box = [402, 143, 132, 50]
    expected = pixels(page, reference, "svg+xml", box)
    actual = pixels(page, (media / "knowledge-map.svg").read_bytes(), "svg+xml", box)
    # Compare the light lettering against the dark tile, allowing edge antialiasing.
    ink = {i for i in range(0, len(expected), 4) if expected[i + 3] >= 128}
    visible = {i for i in range(0, len(actual), 4) if actual[i] >= 140}
    if not ink or len(visible ^ ink) > 0.08 * len(ink):
        failures.append("knowledge-map.svg center must read Memory")
    if failures:
        raise AssertionError("\n".join(failures))


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser.new_page(), MEDIA)
        browser.close()
