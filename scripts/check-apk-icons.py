#!/usr/bin/env python3
"""APK에 들어간 런처 mipmap이 저장소 아이콘과 같은지 확인한다."""
import io
import os
import re
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

from PIL import Image

root = Path(__file__).resolve().parents[1]
src_root = root / "src-tauri" / "icons" / "android"
apk_path = Path(sys.argv[1])
densities = ("mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi")
required = ("ic_launcher",)
optional = ("ic_launcher_round", "ic_launcher_foreground")


def string_pool(data):
    if struct.unpack_from("<H", data, 0)[0] != 0x0002:
        sys.exit("resources.arsc is not a resource table")
    header_size = struct.unpack_from("<H", data, 2)[0]
    off = header_size
    chunk_type, chunk_header, _chunk_size = struct.unpack_from("<HHI", data, off)
    if chunk_type != 0x0001:
        sys.exit("resources.arsc has no global string pool")
    string_count, _style_count, flags, strings_start, _styles_start = struct.unpack_from(
        "<IIIII", data, off + 8
    )
    utf8 = bool(flags & (1 << 8))
    offsets = struct.unpack_from("<" + "I" * string_count, data, off + chunk_header)

    def decode(index):
        pos = off + strings_start + offsets[index]
        if utf8:
            def take(at):
                first = data[at]
                if first & 0x80:
                    return ((first & 0x7F) << 8) | data[at + 1], at + 2
                return first, at + 1

            _chars, pos = take(pos)
            nbytes, pos = take(pos)
            return data[pos : pos + nbytes].decode("utf-8", "replace")
        count = struct.unpack_from("<H", data, pos)[0]
        pos += 2
        if count & 0x8000:
            count = ((count & 0x7FFF) << 16) | struct.unpack_from("<H", data, pos)[0]
            pos += 2
        return data[pos : pos + count * 2].decode("utf-16le", "replace")

    return decode


def find_aapt():
    home = os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    candidates = []
    if home:
        candidates.extend(Path(home).glob("build-tools/*/aapt"))
    from shutil import which

    found = which("aapt")
    if found:
        candidates.append(Path(found))
    return next((str(path) for path in candidates if path.is_file()), None)


def resource_files(zf):
    named = {}
    for name in zf.namelist():
        filename = Path(name).name
        for density in densities:
            if f"mipmap-{density}" in name and filename in {f"{item}.png" for item in (*required, *optional)}:
                named[(filename[:-4], density)] = name
    if named:
        return named

    aapt = find_aapt()
    if not aapt:
        sys.exit("apk mipmaps are renamed and aapt is not available")
    dump = subprocess.check_output([aapt, "dump", "resources", str(apk_path)], text=True, errors="replace")
    data = zf.read("resources.arsc")
    decode = string_pool(data)
    found = {}
    density = None
    config_re = re.compile(r"config ([A-Za-z0-9_-]+):")
    item_re = re.compile(
        r"mipmap/(ic_launcher(?:_round|_foreground)?): t=0x03 d=0x([0-9a-fA-F]+)"
    )
    for line in dump.splitlines():
        config = config_re.search(line)
        if config:
            density = config.group(1)
            continue
        item = item_re.search(line)
        if item and density in densities:
            path = decode(int(item.group(2), 16))
            found[(item.group(1), density)] = path
    return found


def pixels(image):
    image = image.convert("RGBA")
    return list(image.getdata()), image.size


with zipfile.ZipFile(apk_path) as zf:
    files = resource_files(zf)
    if not files:
        sys.exit("apk has no launcher mipmaps")
    print("apk mipmaps:", len(files))
    for name in (*required, *optional):
        for density in densities:
            key = (name, density)
            if key not in files:
                if name in required:
                    sys.exit(f"apk missing {name} for {density}")
                continue
            entry = files[key]
            src_path = src_root / f"mipmap-{density}" / f"{name}.png"
            if not src_path.is_file():
                sys.exit(f"missing source {src_path}")
            got_px, got_size = pixels(Image.open(io.BytesIO(zf.read(entry))))
            src_image = Image.open(src_path)
            if src_image.size != got_size:
                src_image = src_image.resize(got_size, Image.Resampling.LANCZOS)
            src_px, _size = pixels(src_image)
            mae = sum(abs(a - b) for left, right in zip(got_px, src_px) for a, b in zip(left, right)) / (
                got_size[0] * got_size[1] * 4
            )
            print(f"{entry} {name} {density} mae={mae:.2f} size={got_size}")
            if mae > 12:
                sys.exit(f"mipmap mismatch {name} {density} mae={mae:.2f}")
print("apk icons match")
