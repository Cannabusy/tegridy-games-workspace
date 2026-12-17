#!/usr/bin/env python3
"""Release test gate (BUILD-001): build every test binary once, then run them several at a time.

`cargo test --release` built 87 test binaries with the shipping profile (thin LTO, one codegen
unit) and then ran them one after another: about 24 of a release's 33 minutes. This runs the same
tests from the `ci-test` profile (opt-level 3 like release, no LTO, 16 codegen units) and runs the
binaries in parallel, longest first.

Measurement benches (tables for docs, minutes each, no pass line that gameplay changes can break
without someone rerunning them on purpose) are skipped unless --full is given. The "LotL full
tests" workflow runs --full every night and on demand, so nothing stops being run.

    python3 tools/ci_tests.py            # release gate
    python3 tools/ci_tests.py --full     # everything, benches included
    JOBS=2 python3 tools/ci_tests.py     # fewer binaries at once
"""
import json, os, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

# Pure measurement binaries: the release gate skips them, --full runs them.
BENCHES = {
    "families",             # every weapon family measured, 1 test, ~90 s
    "builds",               # three builds per class table, 1 test, ~60 s
    "dungeon_runs",         # real-damage party runs of every dungeon
    "equipment_measure",    # equipment measurement tables
    "combat_investigation", # DR-12 harness; only built with lw-kernel/investigation (--full)
}
# Binaries with wall-clock tests (real sleeps, tick deadlines: claims.rs handover, the client's
# audio mixer). They run alone after the parallel pool so other binaries can't starve them.
SERIAL = {("bin", "server"), ("bin", "lotl"), ("bin", "worldd")}
# Rough seconds on a GitHub runner (run 50084904719), so the longest start first.
HINT = {"equipment": 113, "kernel": 105, "families": 87, "builds": 61, "stream_b_candidates": 43,
        "encounters": 37, "dungeon_runs": 35, "econ_progression": 24, "unique_utility": 18,
        "equipment_fixes": 18, "class_bench": 18, "workshop": 15, "abilities": 15,
        "enemy_art": 14, "resident_economy": 12, "sprite_budget": 12}


def main():
    full = "--full" in sys.argv
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    profile = os.environ.get("CI_TEST_PROFILE", "ci-test")
    jobs = int(os.environ.get("JOBS", os.cpu_count() or 2))

    t0 = time.time()
    cmd = ["cargo", "test", "--profile", profile, "--no-run", "--message-format=json-render-diagnostics"]
    if full:
        cmd += ["--features", "lw-kernel/investigation"]
    build = subprocess.run(cmd,
                           cwd=root, stdout=subprocess.PIPE, text=True)
    if build.returncode != 0:
        print("::error::test build failed")
        return build.returncode
    bins = []
    for line in build.stdout.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("reason") != "compiler-artifact" or not m.get("executable") or not m.get("profile", {}).get("test"):
            continue
        name, kind = m["target"]["name"], m["target"]["kind"][0]
        bins.append((name, kind, m["executable"], os.path.dirname(m["manifest_path"])))
    print(f"built {len(bins)} test binaries in {time.time() - t0:.0f} s")

    skipped = [b for b in bins if b[1] == "test" and b[0] in BENCHES and not full]
    todo = [b for b in bins if b not in skipped]
    todo.sort(key=lambda b: -HINT.get(b[0], 5))
    if skipped:
        print("benches left to the full run: " + ", ".join(sorted(b[0] for b in skipped)))

    def run(b):
        name, kind, exe, cwd = b
        s = time.time()
        p = subprocess.run([exe], cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        summary = [l for l in p.stdout.splitlines() if l.startswith("test result:")]
        return b, p.returncode, time.time() - s, p.stdout, summary[-1] if summary else "no result line"

    alone = [b for b in todo if (b[1], b[0]) in SERIAL]
    todo = [b for b in todo if b not in alone]

    t1 = time.time()
    failed = []

    def report(results):
        for (name, kind, _, _), rc, secs, out, summary in results:
            label = f"{kind}:{name}"
            print(f"{'ok  ' if rc == 0 else 'FAIL'} {secs:6.1f} s  {label:40} {summary}")
            if rc != 0:
                failed.append(label)
                print(f"::group::{label} output")
                print(out[-20000:])
                print("::endgroup::")

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        report(pool.map(run, todo))
    report(map(run, alone))
    todo += alone
    print(f"ran {len(todo)} binaries in {time.time() - t1:.0f} s with {jobs} at a time")
    doc = subprocess.run(["cargo", "test", "--profile", profile, "--doc", "-q"], cwd=root)
    if doc.returncode != 0:
        failed.append("doc tests")
    if failed:
        print("::error::failed: " + ", ".join(failed))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
