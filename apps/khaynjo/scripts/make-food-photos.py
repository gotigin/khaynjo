#!/usr/bin/env python3
"""Make the food photos the app carries (Menu -> Photo -> Food photos).

Reads the old photo shelf (1,459 dishes, up to 1024 px, removed from the
repo in a9fcbab) and writes each photo at most EDGE px on its longest side
as lossy WebP at QUALITY, to apps/khaynjo/assets/food-photos/<category>/.
Owner budget (2026-12-22): about 20 MB for the whole set.

    git archive a9fcbab^ apps/khaynjo/assets/items | tar -x -C /tmp/shelf
    python3 apps/khaynjo/scripts/make-food-photos.py /tmp/shelf/apps/khaynjo/assets/items

Needs Pillow with WebP. SOURCES.md (credits, licences) is copied as it is.
"""
import io
import shutil
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image

EDGE = 400
QUALITY = 70
OUT = Path(__file__).resolve().parent.parent / "assets" / "food-photos"


def convert(job):
    src, dest = job
    im = Image.open(src)
    im.load()
    im = im.convert("RGB")
    im.thumbnail((EDGE, EDGE), Image.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, "WEBP", quality=QUALITY, method=6)
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(buf.getvalue())
    return len(buf.getvalue())


def main():
    src_root = Path(sys.argv[1])
    jobs = [(p, OUT / p.parent.name / p.name) for p in sorted(src_root.glob("*/*.webp"))]
    if not jobs:
        sys.exit(f"no photos under {src_root}")
    if OUT.exists():
        shutil.rmtree(OUT)
    with ProcessPoolExecutor() as pool:
        total = sum(pool.map(convert, jobs, chunksize=16))
    shutil.copy(src_root / "SOURCES.md", OUT / "SOURCES.md")
    print(f"{len(jobs)} photos, {total / 1e6:.2f} MB in {OUT}")


if __name__ == "__main__":
    main()
