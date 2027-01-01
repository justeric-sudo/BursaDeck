"""Give Actions and Releases the same four root files, without nesting ZIPs."""
import hashlib
import os
from pathlib import Path
import sys
import zipfile

FILES = ("BursaDeck.exe", "LICENSE", "NOTICES.txt", "README.md")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_archive(path):
    with zipfile.ZipFile(path) as z:
        if sorted(z.namelist()) != sorted(FILES) or any(i.file_size == 0 for i in z.infolist()):
            raise ValueError("Expected four nonempty files at the ZIP root")
        if z.testzip() is not None:
            raise ValueError("Corrupt portable ZIP")


def pack(folder, path):
    if sorted(p.name for p in folder.iterdir()) != sorted(FILES):
        raise ValueError("Unexpected portable files")
    # Use fixed metadata so the two Windows jobs can compare identical ZIP bytes.
    with zipfile.ZipFile(path, "w") as z:
        for name in FILES:
            z.writestr(zipfile.ZipInfo(name), (folder / name).read_bytes(),
                       compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    check_archive(path)
    return digest(path)


def main():
    folder = Path("target/portable")
    dist = Path("target/dist")
    dist.mkdir(parents=True, exist_ok=True)
    sums = dist / "SHA256SUMS.txt"
    if sys.argv[1] == "stage":
        archive, = dist.glob("BursaDeck-*-Windows-x64-Portable.zip")
        if sums.read_text(encoding="ascii").strip() != f"{digest(archive)}  {archive.name}":
            raise ValueError("Build checksum mismatch")
        check_archive(archive)
        folder.mkdir()
        with zipfile.ZipFile(archive) as z:
            z.extractall(folder)
        expected = pack(folder, Path("target/verified.zip"))
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            print(f"package_hash={expected}", file=output)
            print(f"package_name={archive.name}", file=output)
    elif sys.argv[1] == "publish":
        name = os.environ["PACKAGE_NAME"]
        if Path(name).name != name or not name.endswith("-Windows-x64-Portable.zip"):
            raise ValueError("Invalid archive name")
        actual = pack(folder, dist / name)
        if actual != os.environ["PACKAGE_HASH"]:
            raise ValueError("Portable package differs from verified build")
        sums.write_text(f"{actual}  {name}\n", encoding="ascii")
    else:
        raise ValueError("Expected stage or publish")
    print("Verified ZIP root:", ", ".join(FILES))


if __name__ == "__main__":
    main()
