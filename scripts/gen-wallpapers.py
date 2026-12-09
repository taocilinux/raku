#!/usr/bin/env python3
"""Generate the shipped Raku wallpapers into assets/wallpapers/ (1080x2340, flat SVG).

Flat layered shapes in solid colours, no gradients: the look that suits the flat
icons and lets raku-core::icons pick a clear seed colour. Run from the repo root.
"""
import pathlib
import random

W, H = 1080, 2340


def svg(body, bg):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">'
            f'<rect width="{W}" height="{H}" fill="{bg}"/>{body}</svg>\n')


def aurora():
    rnd = random.Random(7)
    stars = "".join(f'<circle cx="{rnd.randint(0, W)}" cy="{rnd.randint(0, H)}" r="{rnd.choice((2, 2, 3))}" fill="#E8F1F2" opacity=".7"/>' for _ in range(70))
    band = ('<path fill="#33465F" d="M700 0h380v2340H760c-60-300 40-640-20-980-50-280 60-520 10-820C720 330 650 160 700 0z"/>'
            '<path fill="#9CC5B6" d="M0 0h520c-40 120 30 220-30 330-70 130-200 170-170 330 30 150 170 200 160 380-10 210-190 330-210 560-20 240 90 380 40 560-40 140-150 170-170 300H0z"/>'
            '<path fill="#7FAF9F" d="M0 0h250c30 130-60 200-30 330 40 170 190 240 160 420-30 180-210 260-200 470 10 200 150 300 100 480-40 150-170 200-280 260z"/>')
    return svg(band + stars, "#232D44")


def stripes():
    cols = ["#0B3C5D", "#0F5C7A", "#3A8A99", "#5AB8B4", "#F6C994", "#F4991A", "#C1170E", "#930A16"]
    w, body = 130, ""
    for i, c in enumerate(cols):
        x = -260 + i * w
        body += f'<path fill="{c}" d="M{x + 520} 0h{w}L{x + w + 220} 1900 {x + w - 40} {H}h-{w}L{x + 220} 1900z"/>'
    return svg(body, "#F8E4BA")


def waves():
    layers = [("#E8382F", 0), ("#F39220", 230), ("#BFDCDD", 430), ("#86CBE0", 640), ("#2FA2D6", 850)]
    body = ""
    for c, x in layers:
        d = f"M{x} 0"
        amp = 150 + x // 8
        for k in range(3):
            y0 = k * 780
            d += f"C{x + amp} {y0 + 260} {x - amp} {y0 + 520} {x + (40 if k % 2 else -30)} {y0 + 780}"
        d += f"L{W} {H}V0z"
        # flat shadow: the same edge, 22 px left, one step darker
        body += f'<path fill="#000" opacity=".16" transform="translate(-22 0)" d="{d}"/><path fill="{c}" d="{d}"/>'
    return svg(body, "#E8382F")


def slate():
    body = ('<path fill="#9E2A3B" d="M300 0h780v1140c-90 30-170-30-250 10-90 45-120 160-230 150-110-10-120-140-90-260 30-110-90-190-60-300 30-120 150-160 120-290-15-70-60-120-140-150-60-25-100-60-130-110z"/>'
            '<path fill="#4A535D" d="M0 820c140-40 220 60 330 30 120-35 140-170 260-190 130-20 200 90 320 70 70-12 120-50 170-90V2340H0z"/>'
            '<path fill="#2B3240" d="M0 1020c120-30 210 40 320 10 140-40 170-200 310-210 150-10 210 130 350 120 40-3 70-15 100-30V2340H0z"/>'
            '<path fill="#565E69" d="M330 2340c40-150 150-210 290-250 150-45 200-170 330-210 50-15 90-15 130-5v465z"/>'
            '<path fill="#C3C6CC" d="M560 2340c50-110 140-150 250-170 110-20 170-110 270-130v300z"/>')
    return svg(body, "#2F3742")


def main():
    out = pathlib.Path("assets/wallpapers")
    out.mkdir(parents=True, exist_ok=True)
    for name, fn in [("aurora", aurora), ("stripes", stripes), ("waves", waves), ("slate", slate)]:
        (out / f"{name}.svg").write_text(fn())
    print("4 wallpapers in", out)


if __name__ == "__main__":
    main()
