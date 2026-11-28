#!/usr/bin/env python3
"""Import the design system from ~/projects/munsifim-design into this repo.

Copies the stylesheets verbatim (class names unchanged):
  tokens.css      -> style/tokens.css
  components.css  -> style/components.css
  css/app.css     -> style/app.css      (screen layouts)
  css/landing.css -> style/landing.css
fonts to style/fonts/, site.js (theme toggle, tabs) to public/design/ and the
brand files to public/brand/. App-only additions live in style/munsif.css,
which this script never touches. Landing copy lives in crates/app/src/i18n.rs.

Usage: python3 tools/import-design.py [DESIGN_DIR]
"""
import os
import shutil
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/projects/munsifim-design")

FILES = [
    ("tokens.css", "style/tokens.css"),
    ("components.css", "style/components.css"),
    ("css/app.css", "style/app.css"),
    ("css/landing.css", "style/landing.css"),
    ("assets/site.js", "public/design/site.js"),
    ("fonts/onest-az.woff2", "style/fonts/onest-az.woff2"),
    ("fonts/jetbrains-mono-az.woff2", "style/fonts/jetbrains-mono-az.woff2"),
    ("fonts/OFL-Onest.txt", "style/fonts/OFL-Onest.txt"),
    ("fonts/OFL-JetBrainsMono.txt", "style/fonts/OFL-JetBrainsMono.txt"),
]


def copy(rel_src, rel_dst):
    dst = os.path.join(REPO, rel_dst)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(os.path.join(SRC, rel_src), dst)
    print("copied", rel_src, "->", rel_dst)


for s, d in FILES:
    copy(s, d)
brand = os.path.join(SRC, "assets", "brand")
for f in sorted(os.listdir(brand)):
    copy(os.path.join("assets", "brand", f), os.path.join("public", "brand", f))
