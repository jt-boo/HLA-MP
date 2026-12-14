"""Builds the HLA-MP player bundle: one folder ready to zip, and the zip.

    python tools/make_bundle.py [--out DIR] [--no-build] [--no-zip]

It builds the release program with Steam (`cargo build --release -p hlamp
--features steam` at the top of the repo), then puts together:

    HLA-MP/
      hlamp.exe          the launcher (Host or Join)
      steam_api64.dll    Valve's Steamworks redistributable, which hlamp needs
      addon/hlamp/       the in-game half, installed into the game by hlamp
      README.txt         the player guide (docs/guide.md)
      LICENSE.txt        HLA-MP's MIT license with KCOM's credit and license

and zips it as HLA-MP-<version>-<commit>.zip next to the folder. The default
--out is target/bundle (ignored by git).

Never any game files: everything comes from this repo, the build, or the
steamworks crate's copy of the Steamworks SDK redistributable. The script
checks the finished folder against that list, and checks that hlamp.exe only
needs Windows' own DLLs and steam_api64.dll.
"""

import argparse
import glob
import os
import shutil
import struct
import subprocess
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ADDON = os.path.join(ROOT, "addon", "hlamp")
GUIDE = os.path.join(ROOT, "docs", "guide.md")
NAME = "HLA-MP"

# DLLs every Windows PC has. Anything else hlamp.exe imports (other than
# steam_api64.dll, which the bundle carries) would make it fail on a player's
# PC, for example a MinGW runtime DLL.
SYSTEM_DLLS = {
    "kernel32.dll", "user32.dll", "gdi32.dll", "advapi32.dll", "ws2_32.dll",
    "ntdll.dll", "bcrypt.dll", "bcryptprimitives.dll", "userenv.dll",
    "shell32.dll", "ole32.dll", "oleaut32.dll", "comctl32.dll", "comdlg32.dll",
    "msvcrt.dll", "ucrtbase.dll", "secur32.dll", "crypt32.dll", "iphlpapi.dll",
    "psapi.dll", "dbghelp.dll", "synchronization.dll", "shlwapi.dll",
    "version.dll", "winmm.dll", "imm32.dll", "uxtheme.dll", "dwmapi.dll",
    "kernelbase.dll", "rpcrt4.dll", "netapi32.dll", "mswsock.dll",
}


def run(cmd, cwd):
    print("> " + " ".join(cmd), flush=True)
    subprocess.run(cmd, cwd=cwd, check=True)


def version():
    for line in open(os.path.join(ROOT, "Cargo.toml"), encoding="utf-8"):
        if line.strip().startswith("version"):
            return line.split("=", 1)[1].strip().strip('"')
    return "0.0.0"


def commit():
    try:
        out = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT,
                             capture_output=True, text=True, check=True)
        return out.stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return "nogit"


def target_dir():
    """Cargo's target folder (CARGO_TARGET_DIR if set)."""
    t = os.environ.get("CARGO_TARGET_DIR")
    if t:
        return t if os.path.isabs(t) else os.path.join(ROOT, t)
    return os.path.join(ROOT, "target")


def find_steam_dll(release):
    """steam_api64.dll as the steamworks crate's build put it next to the build."""
    # build/steamworks-sys-<hash>/out (older cargo) or build/steamworks-sys/<hash>/out
    found = []
    for pattern in (("steamworks-sys-*", "out"), ("steamworks-sys", "*", "out")):
        found += glob.glob(os.path.join(release, "build", *pattern, "steam_api64.dll"))
    if not found:
        sys.exit("steam_api64.dll was not found under " + release +
                 " (the build with --features steam puts it there)")
    return max(found, key=os.path.getmtime)


def pe_imports(path):
    """The DLL names a PE file imports (plain and delay-loaded), lowercase."""
    data = open(path, "rb").read()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        raise ValueError(path + " is not a PE file")
    nsect = struct.unpack_from("<H", data, pe + 6)[0]
    optsize = struct.unpack_from("<H", data, pe + 20)[0]
    opt = pe + 24
    magic = struct.unpack_from("<H", data, opt)[0]
    dirs = opt + (112 if magic == 0x20B else 96)
    sections = []
    for i in range(nsect):
        s = opt + optsize + 40 * i
        vsize, va, rawsize, rawptr = struct.unpack_from("<IIII", data, s + 8)
        sections.append((va, max(vsize, rawsize), rawptr))

    def off(rva):
        for va, size, raw in sections:
            if va <= rva < va + size:
                return raw + rva - va
        raise ValueError("RVA outside sections")

    def cstr(rva):
        o = off(rva)
        return data[o:data.index(b"\0", o)].decode("ascii").lower()

    names = []
    imp_rva = struct.unpack_from("<I", data, dirs + 8 * 1)[0]
    if imp_rva:
        o = off(imp_rva)
        while True:
            name_rva = struct.unpack_from("<I", data, o + 12)[0]
            if name_rva == 0:
                break
            names.append(cstr(name_rva))
            o += 20
    delay_rva = struct.unpack_from("<I", data, dirs + 8 * 13)[0]
    if delay_rva:
        o = off(delay_rva)
        while True:
            name_rva = struct.unpack_from("<I", data, o + 4)[0]
            if name_rva == 0:
                break
            names.append(cstr(name_rva))
            o += 32
    return names


def check_imports(exe):
    bad = [n for n in pe_imports(exe)
           if n not in SYSTEM_DLLS and n != "steam_api64.dll"
           and not n.startswith("api-ms-win-")]
    if bad:
        sys.exit("hlamp.exe needs DLLs a player's PC may not have: " + ", ".join(bad))


def license_text():
    ours = open(os.path.join(ROOT, "LICENSE"), encoding="utf-8").read().strip()
    kcom = open(os.path.join(ROOT, "reference", "kcom", "LICENSE.md"), encoding="utf-8").read().strip()
    return (
        ours + "\n\n"
        + "=" * 78 + "\n"
        + "Kiwi's Co-Op Mod (KCOM), which HLA-MP is a rewrite of: its license\n"
        + "(reference/kcom/LICENSE.md in the HLA-MP repository)\n"
        + "=" * 78 + "\n\n"
        + kcom + "\n\n"
        + "=" * 78 + "\n"
        + "steam_api64.dll\n"
        + "=" * 78 + "\n\n"
        + "steam_api64.dll is Valve's Steamworks API, redistributed unchanged as\n"
        + "the Steamworks SDK allows. It belongs to Valve Corporation and is not\n"
        + "covered by the MIT license above.\n"
    )


def readme_text():
    # Players get the guide without the docs' bookkeeping: the covers:
    # header and the History heading are for the repo's living docs.
    guide = open(GUIDE, encoding="utf-8").read()
    guide = guide.split("\n## History", 1)[0]
    lines = [l for l in guide.splitlines() if not l.startswith("covers:")]
    text = "\n".join(lines)
    while "\n\n\n" in text:
        text = text.replace("\n\n\n", "\n\n")
    return text.strip() + "\n"


def expected_files():
    """Every path (relative, with /) the bundle may hold."""
    files = {"hlamp.exe", "steam_api64.dll", "README.txt", "LICENSE.txt"}
    for d, _, fs in os.walk(ADDON):
        for f in fs:
            rel = os.path.relpath(os.path.join(d, f), ADDON).replace(os.sep, "/")
            files.add("addon/hlamp/" + rel)
    return files


def bundle_files(folder):
    out = set()
    for d, _, fs in os.walk(folder):
        for f in fs:
            out.add(os.path.relpath(os.path.join(d, f), folder).replace(os.sep, "/"))
    return out


# What may sit at the top of a bundle folder the script made. An existing
# HLA-MP folder under --out is only removed when it holds nothing else.
BUNDLE_TOP = {"hlamp.exe", "steam_api64.dll", "addon", "README.txt", "LICENSE.txt"}


def _real(path):
    return os.path.normcase(os.path.realpath(path))


def folder_problem(folder, root=ROOT):
    """Why the bundle folder must not be replaced, or None when it's safe.

    The folder is always called HLA-MP, like a default clone of this repo, so
    --out set to the folder holding the clone would name the repo itself.
    Refuse the repo or anything holding it, and only replace an existing
    folder that looks like a bundle this script made (or an empty one)."""
    f, r = _real(folder), _real(root)
    try:
        holds_repo = os.path.commonpath([f, r]) == f
    except ValueError:  # different drives
        holds_repo = False
    if holds_repo:
        return ("the bundle folder %s is the repo or holds it; pick another --out"
                % folder)
    if not os.path.lexists(folder):
        return None
    if not os.path.isdir(folder) or os.path.islink(folder):
        return "%s exists and is not a bundle folder; move it or pick another --out" % folder
    names = set(os.listdir(folder))
    if not names:
        return None
    looks_made = (names <= BUNDLE_TOP
                  and os.path.isfile(os.path.join(folder, "hlamp.exe"))
                  and os.path.isdir(os.path.join(folder, "addon", "hlamp")))
    if not looks_made:
        return ("%s already exists and does not look like a bundle (only %s are "
                "expected, with hlamp.exe and addon/hlamp); not deleting it. Move "
                "it or pick another --out" % (folder, ", ".join(sorted(BUNDLE_TOP))))
    return None


def write_text(path, text):
    # CRLF, so Notepad on any Windows shows the lines.
    with open(path, "w", encoding="utf-8", newline="\r\n") as f:
        f.write(text)


def main():
    ap = argparse.ArgumentParser(description="Build the HLA-MP player bundle.")
    ap.add_argument("--out", default=os.path.join(target_dir(), "bundle"),
                    help="where the folder and zip go (default target/bundle)")
    ap.add_argument("--no-build", action="store_true",
                    help="use the release build that is already there")
    ap.add_argument("--no-zip", action="store_true", help="only make the folder")
    args = ap.parse_args()

    # Checked before the build, so a bad --out stops at once.
    out = os.path.abspath(args.out)
    folder = os.path.join(out, NAME)
    problem = folder_problem(folder)
    if problem:
        sys.exit(problem)

    if not args.no_build:
        run(["cargo", "build", "--release", "-p", "hlamp", "--features", "steam"], ROOT)
    release = os.path.join(target_dir(), "release")
    exe = os.path.join(release, "hlamp.exe")
    if not os.path.isfile(exe):
        sys.exit("hlamp.exe was not built: " + exe)
    if not os.path.isfile(os.path.join(ADDON, "addoninfo.txt")):
        sys.exit("the addon is missing: " + ADDON)
    dll = find_steam_dll(release)
    check_imports(exe)

    problem = folder_problem(folder)  # again: the build took a while
    if problem:
        sys.exit(problem)
    if os.path.exists(folder):
        shutil.rmtree(folder)
    os.makedirs(folder)
    shutil.copy2(exe, os.path.join(folder, "hlamp.exe"))
    shutil.copy2(dll, os.path.join(folder, "steam_api64.dll"))
    shutil.copytree(ADDON, os.path.join(folder, "addon", "hlamp"))
    write_text(os.path.join(folder, "README.txt"), readme_text())
    write_text(os.path.join(folder, "LICENSE.txt"), license_text())

    have, want = bundle_files(folder), expected_files()
    if have != want:
        sys.exit("the bundle holds unexpected files: " + ", ".join(sorted(have ^ want)))
    print("bundle folder: " + folder)

    if not args.no_zip:
        zpath = os.path.join(out, "%s-%s-%s.zip" % (NAME, version(), commit()))
        if os.path.exists(zpath):
            os.remove(zpath)
        with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED) as z:
            for rel in sorted(have):
                z.write(os.path.join(folder, rel), NAME + "/" + rel)
        print("bundle zip: " + zpath)
    print("DONE")


if __name__ == "__main__":
    main()
