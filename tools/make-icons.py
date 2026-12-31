#!/usr/bin/env python3
"""Makes the icons of macOS and Windows from ui/icon.svg. Needs the Python of Ubuntu (python3-gi) and Pillow.
The icon was drawn for Jimaku: a voice that becomes text. Do not trace or copy pictures of others."""
import pathlib

import gi
from PIL import Image

gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf  # noqa: E402

root = pathlib.Path(__file__).resolve().parent.parent


def picture(size):
    p = GdkPixbuf.Pixbuf.new_from_file_at_size(str(root / "ui/icon.svg"), size, size)
    return Image.frombuffer("RGBA", (size, size), p.get_pixels(), "raw", "RGBA", p.get_rowstride(), 1)


sizes = [16, 24, 32, 48, 64, 128, 256]
picture(256).save(root / "packaging/windows/jimaku.ico", sizes=[(s, s) for s in sizes], append_images=[picture(s) for s in sizes[:-1]])
picture(1024).save(root / "packaging/macos/jimaku.icns", append_images=[picture(s) for s in (32, 64, 128, 256, 512)])
