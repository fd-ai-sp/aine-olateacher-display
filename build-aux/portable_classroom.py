"""Assemble the Windows x64 classroom build using its Meson and UCRT64 build products."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import re
import shutil
import subprocess
import zipfile


def webview_loader(profile_dir: Path) -> Path:
    """Resolve the GNU WebView2 SDK loader belonging to this Cargo profile."""
    loaders = (profile_dir / "build").glob("webview2-com-sys*/**/out/x64/WebView2Loader.dll")
    loader = max(loaders, key=lambda path: path.stat().st_mtime, default=None)
    if loader is None:
        raise FileNotFoundError(f"WebView2Loader.dll was not found in {profile_dir}")
    return loader


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--meson-build", type=Path, required=True)
    parser.add_argument("--ucrt-prefix", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    prefix = args.ucrt_prefix.resolve()
    tools = prefix / "bin"
    binary = args.binary.resolve(strict=True)
    project = Path(__file__).resolve().parents[1]
    out = args.output.resolve()
    # Build only in a new directory to avoid mixing libraries from two releases.
    out.mkdir(parents=True, exist_ok=False)
    bin_dir = out / "bin"
    bin_dir.mkdir()
    share = out / "share"
    env = {**os.environ, "PATH": str(tools) + os.pathsep + os.environ["PATH"]}

    def run(name, *argv, **kwargs):
        return subprocess.run([tools / (name + ".exe"), *argv], env=env, check=True, **kwargs)

    exe = bin_dir / "OlaWhiteboard.exe"
    run("objcopy", "--strip-all", binary, exe)
    shutil.copy2(webview_loader(binary.parent), bin_dir)
    pixbuf = prefix / "lib/gdk-pixbuf-2.0"
    shutil.copytree(pixbuf, out / "lib/gdk-pixbuf-2.0")
    seeds = [exe, tools / "gdbus.exe", *pixbuf.rglob("*.dll"),
             *tools.glob("libEGL*.dll"), *tools.glob("libGLES*.dll"), *tools.glob("libvulkan*.dll")]
    library = {p.name.lower(): p for p in tools.glob("*.dll")}

    def imports(file):
        result = run("objdump", "-p", file, stdout=subprocess.PIPE).stdout.decode(errors="replace")
        names = re.findall(r"DLL Name: ([^\r\n]+)", result)
        return {library[n.lower()] for n in names if n.lower() in library}

    visited = set()
    with ThreadPoolExecutor(max_workers=8) as pool:
        while seeds:
            batch = set(seeds) - visited
            if not batch:
                break
            visited.update(batch)
            seeds = set().union(*pool.map(imports, batch))
    for file in visited:
        if file.parent == tools:
            shutil.copy2(file, bin_dir)
    schemas = share / "glib-2.0/schemas"
    shutil.copytree(prefix / "share/glib-2.0/schemas", schemas)
    generated = list((args.meson_build / "crates/rnote-ui/data").glob("*.gschema.xml"))
    if not generated:
        raise FileNotFoundError("Configure Meson before assembling the classroom build")
    for file in generated:
        shutil.copy2(file, schemas)
    run("glib-compile-schemas", schemas)
    for rel in ["etc/fonts", "share/fontconfig", "share/icons/Adwaita", "share/icons/hicolor", "share/mime", "share/licenses"]:
        shutil.copytree(prefix / rel, out / rel, dirs_exist_ok=True)
    shutil.copytree(project / "crates/rnote-engine/data/sounds", share / "rnote/sounds")
    for lang, source in [("zh_CN", "zh_Hans"), ("zh_Hans", "zh_Hans"), ("zh_TW", "zh_Hant")]:
        target = share / "locale" / lang / "LC_MESSAGES"
        target.mkdir(parents=True)
        run("msgfmt", project / f"crates/rnote-ui/po/{source}.po", "-o", target / "rnote.mo")
        for name in ["gtk40.mo", "libadwaita.mo"]:
            file = prefix / "share/locale" / lang / "LC_MESSAGES" / name
            if file.exists():
                shutil.copy2(file, target)
    for name in ["AUTHORS", "LICENSE"]:
        shutil.copy2(project / name, out)
    for notice in ("LUCIDE-LICENSE", "QRCODEGEN-LICENSE"):
        shutil.copy2(project / "crates/rnote-ui/data/classroom" / notice, share / "licenses")
    archive = out.with_name(out.name + ".zip")
    with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=5) as zipped:
        for file in sorted(out.rglob("*")):
            if file.is_file():
                zipped.write(file, file.relative_to(out.parent))
    print(archive)


if __name__ == "__main__":
    main()
