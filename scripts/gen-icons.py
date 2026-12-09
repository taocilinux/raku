#!/usr/bin/env python3
"""Generate the first-party Raku app icon templates (design §1.6) into assets/icons/mobile/.

Flat shapes, no tile, no gradient, no gloss. Colours are role tokens that
raku-core::icons fills from the wallpaper (matugen style): @primary@ main shape,
@secondary@ quieter second shape, @tertiary@ small accent, @on@ details on a
filled shape. 48-unit grid, live area 4..44, small radii and square caps.

Run from the repo root: python3 scripts/gen-icons.py [--preview out_dir]
The preview flag also writes copies filled with the fallback scheme.
"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from taoci_mark import BRUSH, INK  # noqa: E402

P, S, T, O = "@primary@", "@secondary@", "@tertiary@", "@on@"
SQ = 'fill="none" stroke-linecap="square" stroke-linejoin="miter"'

ICONS = {
    "files": f'<path fill="{S}" d="M4 10a2 2 0 0 1 2-2h12l4 4h20a2 2 0 0 1 2 2v4H4z"/>'
             f'<path fill="{P}" d="M4 16h40v22a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/>',
    "settings": f'<path fill="{P}" fill-rule="evenodd" d="M20.5 4h7l1.2 5.1 3.6 2.1 5-1.6 3.5 6-3.9 3.6v4.2l3.9 3.6-3.5 6-5-1.6-3.6 2.1L27.5 44h-7l-1.2-5.1-3.6-2.1-5 1.6-3.5-6 3.9-3.6v-4.2L7.2 16.8l3.5-6 5 1.6 3.6-2.1zM24 16a8 8 0 1 0 0 16 8 8 0 0 0 0-16z"/>'
                f'<circle fill="{T}" cx="24" cy="24" r="4"/>',
    "terminal": f'<path {SQ} stroke="{P}" stroke-width="6" d="M9 12l12 12-12 12"/>'
                f'<path {SQ} stroke="{T}" stroke-width="6" d="M27 37h12"/>',
    "camera": f'<path fill="{P}" fill-rule="evenodd" d="M4 14a2 2 0 0 1 2-2h9l3-5h12l3 5h9a2 2 0 0 1 2 2v24a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM24 16a10 10 0 1 0 0 20 10 10 0 0 0 0-20z"/>'
              f'<circle fill="{S}" cx="24" cy="26" r="6"/><rect fill="{T}" x="36" y="16" width="4" height="4"/>',
    "photos": f'<circle fill="{T}" cx="34" cy="13" r="6"/>'
              f'<path fill="{P}" d="M4 40l13-20 9 13 5-7 13 14z"/>',
    "clock": f'<circle fill="{P}" cx="24" cy="24" r="20"/>'
             f'<path {SQ} stroke="{O}" stroke-width="4" d="M24 13v11l8 5"/>',
    "calendar": f'<path fill="{S}" d="M6 18h36v24a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2z"/>'
                f'<path fill="{P}" d="M8 6h32a2 2 0 0 1 2 2v10H6V8a2 2 0 0 1 2-2z"/>'
                + "".join(f'<rect fill="{P}" x="{x}" y="{y}" width="6" height="6"/>' for y in (23, 33) for x in (12, 21, 30)),
    "notes": f'<path fill="{P}" d="M8 4h32a2 2 0 0 1 2 2v26L30 44H8a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"/>'
             f'<path {SQ} stroke="{O}" stroke-width="3.5" d="M14 15h20M14 23h20M14 31h10"/>',
    "music": f'<path fill="{P}" d="M18 10l22-5v26.5a6.5 6.5 0 1 1-4-6V13.5l-14 3.2V36.5a6.5 6.5 0 1 1-4-6z"/>',
    "calculator": f'<path {SQ} stroke-width="5" stroke="{P}" d="M14 8v12M8 14h12"/>'
                  f'<path {SQ} stroke-width="5" stroke="{S}" d="M29 14h11"/>'
                  f'<path {SQ} stroke-width="5" stroke="{S}" d="M10 30l8 8M18 30l-8 8"/>'
                  f'<path {SQ} stroke-width="5" stroke="{T}" d="M29 30h11M29 38h11"/>',
    "weather": f'<circle fill="{T}" cx="17" cy="17" r="11"/>'
               f'<path fill="{S}" d="M15 42a9 9 0 0 1-.6-18A12 12 0 0 1 37 27a7.5 7.5 0 0 1 1 15z"/>',
    "messages": f'<path fill="{P}" d="M6 6h36a2 2 0 0 1 2 2v26a2 2 0 0 1-2 2H18l-10 8v-8H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z"/>'
                + "".join(f'<rect fill="{O}" x="{x}" y="19" width="5" height="5"/>' for x in (13, 21.5, 30)),
    "contacts": f'<circle fill="{T}" cx="24" cy="15" r="9"/>'
                f'<path fill="{P}" d="M6 42c0-9 8-15 18-15s18 6 18 15z"/>',
    "software": f'<path fill="{P}" fill-rule="evenodd" d="M7 14h34l-2.5 28a2 2 0 0 1-2 2h-25a2 2 0 0 1-2-2zM22 20v10h-5l7 8 7-8h-5V20z"/>'
                f'<path {SQ} stroke="{S}" stroke-width="4" d="M17 12v-1a7 7 0 0 1 14 0v1"/>',
    "text-editor": f'<path fill="{P}" d="M31 7l10 10-21 21-10-10z"/>'
                   f'<path fill="{T}" d="M34 4l10 10-3 3-10-10z"/>'
                   f'<path fill="{S}" d="M9 30l9 9-13 4z"/>',
    "documents": f'<path fill="{P}" fill-rule="evenodd" d="M10 4h18l12 12v26a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM28 4v12h12z"/>'
                 f'<path {SQ} stroke="{O}" stroke-width="3.5" d="M15 25h18M15 32h18M15 39h10"/>',
    "system-monitor": f'<rect fill="{S}" x="6" y="22" width="9" height="20"/>'
                      f'<rect fill="{P}" x="19.5" y="8" width="9" height="34"/>'
                      f'<rect fill="{T}" x="33" y="16" width="9" height="26"/>',
    "recorder": f'<rect fill="{P}" x="16" y="4" width="16" height="26" rx="8"/>'
                f'<path {SQ} stroke="{S}" stroke-width="4" d="M10 22a14 14 0 0 0 28 0M24 38v5M18 43h12"/>',
    "maps": f'<rect fill="{S}" x="10" y="40" width="28" height="4"/>'
            f'<path fill="{P}" fill-rule="evenodd" d="M24 4a14 14 0 0 1 14 14c0 10-14 22-14 22S10 28 10 18A14 14 0 0 1 24 4zm0 8.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z"/>',
    "mail": f'<path fill="{P}" d="M4 12a2 2 0 0 1 2-2h36a2 2 0 0 1 2 2v24a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/>'
            f'<path fill="{S}" d="M4.6 10.6A2 2 0 0 1 6 10h36a2 2 0 0 1 1.4.6L24 27z"/>',
    "browser": f'<circle fill="{P}" cx="24" cy="24" r="20"/>'
               f'<path fill="none" stroke="{O}" stroke-width="3" d="M4 24h40M24 4c-7 6-7 34 0 40M24 4c7 6 7 34 0 40"/>',
    "phone": f'<path fill="{P}" d="M8 5h9l4 10-5 4a24 24 0 0 0 13 13l4-5 10 4v9a3 3 0 0 1-3 3C19 43 5 29 5 8a3 3 0 0 1 3-3z"/>',
    "video": f'<path fill="{P}" d="M12 6l28 18-28 18z"/>',
    # The real Taoci brush mark (taoci-site favicon), in scheme colours.
    "taoci": f'<g transform="scale(.096) translate(60 54) scale(1.48438)">'
             f'<path fill="{P}" d="{BRUSH}"/><path fill="{S}" d="{INK}"/></g>',
}

# Fallback scheme (raku-core::icons::IconScheme::fallback()); preview only.
FALLBACK = {P: "#5C9EFF", S: "#AACDFF", T: "#E79BFF", O: "#F5F9FF"}


def write(out, fill=None):
    out.mkdir(parents=True, exist_ok=True)
    for name, body in ICONS.items():
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48">{body}</svg>\n'
        for k, v in (fill or {}).items():
            svg = svg.replace(k, v)
        (out / f"raku-{name}.svg").write_text(svg)


def main():
    write(pathlib.Path("assets/icons/mobile"))
    if len(sys.argv) == 3 and sys.argv[1] == "--preview":
        write(pathlib.Path(sys.argv[2]), FALLBACK)
    print(f"{len(ICONS)} icon templates in assets/icons/mobile")


if __name__ == "__main__":
    main()
