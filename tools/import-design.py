#!/usr/bin/env python3
"""Import the design system from ~/projects/munsifim-design into this repo.

Copies tokens.css verbatim to style/tokens.css, components/landing CSS to
style/design/, fonts to style/fonts/, site.js and brand files to public/, and
extracts the <body> of landing.html / landing-en.html into Leptos-included
HTML fragments (markup, classes and copy unchanged; only links are rewired to
app routes and marked rel="external" so they load with full page navigation).

Usage: python3 tools/import-design.py [DESIGN_DIR]
"""
import os
import re
import shutil
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/projects/munsifim-design")


def copy(rel_src, rel_dst):
    dst = os.path.join(REPO, rel_dst)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(os.path.join(SRC, rel_src), dst)
    print("copied", rel_src, "->", rel_dst)


LINKS = {
    "landing.html": "/",
    "landing-en.html": "/en",
    "app-home.html": "/login",
    "dashboard.html": "/login",
    "index.html": "/",
}


def body_fragment(name):
    html = open(os.path.join(SRC, name), encoding="utf-8").read()
    m = re.search(r"<body[^>]*>(.*)</body>", html, re.S)
    if not m:
        raise SystemExit(f"no <body> in {name}")
    body = m.group(1).strip()
    body = body.replace('src="assets/brand/', 'src="/brand/').replace('href="assets/brand/', 'href="/brand/')

    def fix(mm):
        target = LINKS.get(mm.group(1))
        if target is None:
            raise SystemExit(f"unknown link {mm.group(1)} in {name}")
        return f'href="{target}" rel="external"'

    body = re.sub(r'href="([a-z0-9-]+\.html)"', fix, body)
    # the invite-code form posts the code to /join?code=..., the server redirects to /join/<CODE>
    body = body.replace('<form class="card" action="app-home.html">', '<form class="card" action="/join" method="get">')
    if '.html"' in body:
        raise SystemExit(f"unrewritten .html reference in {name}")
    left = re.findall(r'(?:href|src)="(?!https?:|mailto:|#|/)([^"]+)"', body)
    if left:
        raise SystemExit(f"unrewritten relative links in {name}: {left}")
    for bad in ["\u2014", "\u2013", "\u201c", "\u201d"]:
        if bad in body:
            raise SystemExit(f"forbidden character {bad!r} in {name}")
    return body + "\n"


def main():
    copy("tokens.css", "style/tokens.css")
    copy("components.css", "style/design/components.css")
    copy("css/landing.css", "style/design/landing.css")
    for f in os.listdir(os.path.join(SRC, "fonts")):
        copy(os.path.join("fonts", f), os.path.join("style/fonts", f))
    copy("assets/site.js", "public/design/site.js")
    for f in os.listdir(os.path.join(SRC, "assets/brand")):
        copy(os.path.join("assets/brand", f), os.path.join("public/brand", f))
    for src, dst in [("landing.html", "landing_az.html"), ("landing-en.html", "landing_en.html")]:
        out = os.path.join(REPO, "crates/app/src/ui", dst)
        open(out, "w", encoding="utf-8").write(body_fragment(src))
        print("extracted", src, "->", os.path.relpath(out, REPO))


if __name__ == "__main__":
    main()
