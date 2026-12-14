"""Build the drop rate calculator: LotL/tools/drop-calc/drop-calc.html.

Compiles the game's own loot code and the content pack (sim/, Rust) to WebAssembly and
embeds it in template.html, so the page opens straight from disk with no server.

    python tools/drop-calc/build.py          (from LotL/; or build.bat in this folder)
    python tools/drop-calc/build.py --test   (also runs the checks against the real World)

Needs the WebAssembly target once:  rustup target add wasm32-unknown-unknown
Run it again after any change to content/*.json or to the loot code.
"""

import base64
import datetime
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
SIM = HERE / "sim"
LOTL = HERE.parent.parent
TARGET = "wasm32-unknown-unknown"


def run(cmd, **kw):
    print(">", " ".join(cmd), flush=True)
    return subprocess.run(cmd, cwd=SIM, **kw)


def main():
    try:
        installed = subprocess.run(["rustup", "target", "list", "--installed"], capture_output=True, text=True).stdout
        if TARGET not in installed:
            sys.exit(f"The WebAssembly target is missing. Run once:\n    rustup target add {TARGET}\nthen this again.")
    except FileNotFoundError:
        pass  # No rustup: let cargo say what is missing.
    if "--test" in sys.argv:
        if run(["cargo", "test", "--release"]).returncode != 0:
            sys.exit("The calculator's checks failed: it no longer matches the game. See sim/src/lib.rs.")
    if run(["cargo", "build", "--release", "--target", TARGET]).returncode != 0:
        sys.exit("cargo build failed")
    wasm = SIM / "target" / TARGET / "release" / "drop_calc.wasm"
    b64 = base64.b64encode(wasm.read_bytes()).decode("ascii")
    try:
        commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=LOTL, capture_output=True, text=True).stdout.strip()
    except FileNotFoundError:
        commit = ""
    stamp = "built " + datetime.datetime.now().strftime("%Y-%m-%d %H:%M") + (f" from {commit}" if commit else "")
    page = (HERE / "template.html").read_text(encoding="utf-8")
    page = page.replace("/*WASM_BASE64*/", b64).replace("/*STAMP*/", stamp)
    out = HERE / "drop-calc.html"
    out.write_text(page, encoding="utf-8")
    print(f"Wrote {out} ({out.stat().st_size // 1024} KB, {stamp})")


if __name__ == "__main__":
    main()
