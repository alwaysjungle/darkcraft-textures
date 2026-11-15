"""I3: data-only unzip of a GPT texture batch. Extracts ONLY .png .jpg .jpeg .json .txt members; never scripts, .blend
or anything else. Rejects absolute paths, drive letters, '..', reserved device names, symlinks, encrypted members,
members over the size caps or with a suspicious compression ratio, and members whose real size exceeds the header.
CRCs are checked while streaming. The destination must be new or empty (a re-run of the same zip reuses it).
usage: python -E -P safe_unzip.py <zip> <dest dir>   ->  'UNZIP ok <n> files ...' (exit 0) or 'UNZIP FAIL ...' (exit 1)"""
import json
import os
import stat
import sys
import zipfile

ALLOW = {".png", ".jpg", ".jpeg", ".json", ".txt"}
MAX_FILE = 1 << 30  # 1 GiB per member
MAX_TOTAL = 40 << 30  # 40 GiB per batch
MAX_RATIO = 200  # uncompressed / compressed, checked for members over 16 MB
RESERVED = {"CON", "PRN", "AUX", "NUL"} | {f"COM{i}" for i in range(10)} | {f"LPT{i}" for i in range(10)}


def main():
    zp, dest = sys.argv[1], sys.argv[2]
    st = os.stat(zp)
    sig = {"zip": os.path.abspath(zp), "size": st.st_size, "mtime": int(st.st_mtime)}
    marker = os.path.join(dest, ".unzip_ok.json")
    if os.path.exists(marker) and json.load(open(marker)).get("sig") == sig:
        print(f"UNZIP reuse {dest} ({json.load(open(marker))['files']} files)")
        return 0
    os.makedirs(dest, exist_ok=True)
    if os.listdir(dest):
        print(f"UNZIP FAIL destination not empty: {dest}")
        return 1
    root = os.path.realpath(dest)
    skipped, rejected, n, tot = {}, [], 0, 0
    with zipfile.ZipFile(zp) as z:
        for zi in z.infolist():
            name = zi.filename.replace("\\", "/")
            if name.endswith("/"):
                continue
            parts = [p for p in name.split("/") if p not in ("", ".")]
            mode = zi.external_attr >> 16
            if (name.startswith("/") or ":" in name or ".." in parts or not parts or stat.S_ISLNK(mode)
                    or zi.flag_bits & 0x1 or any(p.split(".")[0].upper() in RESERVED for p in parts)):
                rejected.append(name)
                continue
            ext = os.path.splitext(parts[-1])[1].lower()
            if ext not in ALLOW:
                skipped[ext or "(none)"] = skipped.get(ext or "(none)", 0) + 1
                continue
            if (zi.file_size > MAX_FILE or tot + zi.file_size > MAX_TOTAL
                    or (zi.file_size > 16 << 20 and zi.file_size > MAX_RATIO * max(zi.compress_size, 1))):
                rejected.append(f"{name} (size {zi.file_size})")
                continue
            out = os.path.realpath(os.path.join(root, *parts))
            if not out.startswith(root + os.sep):
                rejected.append(name)
                continue
            os.makedirs(os.path.dirname(out), exist_ok=True)
            got = 0
            with z.open(zi) as src, open(out, "wb") as dst:
                while True:
                    b = src.read(1 << 20)
                    if not b:
                        break
                    got += len(b)
                    if got > zi.file_size:
                        break
                    dst.write(b)
            if got != zi.file_size:
                os.remove(out)
                rejected.append(f"{name} (real size differs from the header)")
                continue
            n += 1
            tot += got
    json.dump({"sig": sig, "files": n, "bytes": tot, "skipped": skipped, "rejected": rejected}, open(marker, "w"), indent=1)
    print(f"UNZIP ok {n} files {tot / 2 ** 20:.0f} MB into {dest}; skipped (not data) {skipped or 'none'}; "
          f"rejected {rejected or 'none'}")
    return 0 if n else 1


if __name__ == "__main__":
    sys.exit(main())
