# worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
"""Build vehicle-thumbs.pack: the per-vehicle thumbnails the spawner draws.

The pictures are not in this repository. Give a folder that holds catalogo.json (spawn code -> file) and
the images it names (WebP or PNG), plus the vehicles list the trainer reads (vehicles.txt), to check
that every listed vehicle is matched. Each thumbnail is scaled to fit 192x96, keeps its proportions and
transparency, and is stored as a PNG. A code without a picture is left out (the menu shows a neutral
"no image" mark for it, never another vehicle's picture).

usage: python tools/vehicle-thumbs.py <thumbs folder> <vehicles.txt> [out file]
       (out: default vehicle-thumbs.pack next to vehicles.txt; put it in the WORLDSMITH_DATA folder to
        build it into the DLL, or beside the DLL to load it from disk)

Pack: b"TKV1", u32 count, then per entry u8 name length, name (lower-case spawn code), u32 offset,
u32 length (offsets count from the start of the file); the PNG bytes follow the index.
"""
import io, json, pathlib, struct, sys

from PIL import Image

BOX = (192, 96)

if len(sys.argv) < 3:
    sys.exit(__doc__)
src = pathlib.Path(sys.argv[1])
vehicles = pathlib.Path(sys.argv[2])
out = pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 else vehicles.with_name('vehicle-thumbs.pack')

catalog = json.loads((src / 'catalogo.json').read_text(encoding='utf-8'))
codes = [l.split()[1].strip().lower() for l in vehicles.read_text(encoding='utf-8').splitlines() if len(l.split()) >= 2]
listed = set(codes)

blobs, no_file, bad = {}, [], []
for code in sorted(listed):
    entry = catalog.get(code)
    if not entry or not entry.get('file'):
        no_file.append(code)
        continue
    path = src / entry['file']
    try:
        im = Image.open(path).convert('RGBA')
    except Exception as e:  # unreadable picture: report, never substitute another
        bad.append((code, str(e)))
        continue
    im.thumbnail(BOX, Image.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, 'PNG', optimize=True)
    blobs[code] = buf.getvalue()

index_len = sum(1 + len(c.encode()) + 8 for c in blobs)
off = 8 + index_len
index, data = bytearray(), bytearray()
for code, png in blobs.items():
    name = code.encode()
    index += struct.pack('<B', len(name)) + name + struct.pack('<II', off + len(data), len(png))
    data += png
out.write_bytes(b'TKV1' + struct.pack('<I', len(blobs)) + bytes(index) + bytes(data))

extra_trainer = sorted(c for c, v in catalog.items() if v.get('trainer') and c not in listed)
print(f'vehicles listed: {len(listed)}  thumbnails: {len(blobs)}  without picture: {len(no_file)}  unreadable: {len(bad)}')
print(f'catalog marks as in the trainer but not in {vehicles.name}: {extra_trainer or "none"}')
if no_file:
    print('without picture:', ', '.join(no_file))
for code, why in bad:
    print('unreadable:', code, why)
print(f'wrote {out} ({out.stat().st_size / 1e6:.2f} MB)')
