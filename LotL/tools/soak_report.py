#!/usr/bin/env python3
"""Verdict for a tools/soak.sh run (PRR-004): memory slope, fds, threads, ticks, scans, panics.

    python3 tools/soak_report.py OUT_DIR

Budgets come from docs/readiness/audit-server-security-2026-12-19.md section 5. Prints Markdown.
"""
import json, os, re, sys


def rows(path):
    if not os.path.exists(path):
        return []
    with open(path) as f:
        return [l.rstrip("\n").split("\t") for l in f if l.strip()]


def slope(points):
    """Least-squares MB per hour of (unix, kB) points."""
    if len(points) < 3:
        return 0.0
    n = len(points); mx = sum(p[0] for p in points) / n; my = sum(p[1] for p in points) / n
    den = sum((p[0] - mx) ** 2 for p in points)
    return 0.0 if den == 0 else sum((p[0] - mx) * (p[1] - my) for p in points) / den * 3600 / 1024


def main(out):
    proc = rows(os.path.join(out, "samples/proc.tsv"))
    status = rows(os.path.join(out, "samples/status.tsv"))
    scans = rows(os.path.join(out, "samples/scans.tsv"))
    if not proc:
        print("no samples"); return 1
    t0, t1 = int(proc[0][0]), int(proc[-1][0])
    hours = (t1 - t0) / 3600
    events = open(os.path.join(out, "events.log")).read() if os.path.exists(os.path.join(out, "events.log")) else ""
    crash_at = None
    for line in events.splitlines():
        if "crash drill" in line:
            m = re.match(r"(\S+)", line)
            crash_at = m.group(1)
    # Per process (pid), keyed by its port or child tag.
    by = {}
    for t, pid, tag, rss, fds, thr in (r + [""] * (6 - len(r)) for r in proc):
        if not rss:
            continue
        by.setdefault((pid, tag), []).append((int(t), int(rss), int(fds or 0), int(thr or 0)))
    lines = [f"# Soak report: {os.path.abspath(out)}", "",
             f"Sampled {hours:.2f} h ({len(proc)} process samples). Crash drill: {crash_at or 'not reached'}.", "",
             "| Process | Samples | RSS first / max / last MB | RSS slope after 25% (MB/h) | fds min/max | threads min/max |",
             "|---|---:|---|---:|---|---|"]
    worst_slope = 0.0
    for (pid, tag), pts in sorted(by.items(), key=lambda kv: kv[1][0][0]):
        cut = t0 + (t1 - t0) // 4
        late = [(t, r) for t, r, _, _ in pts if t >= cut]
        s = slope(late)
        if (pts[-1][0] - pts[0][0]) > 3 * 3600:
            worst_slope = max(worst_slope, s)
        rss = [r for _, r, _, _ in pts]; fds = [f for *_, f, _ in pts]; thr = [x for *_, x in pts]
        lines.append(f"| {pid} {tag or 'main'} | {len(pts)} | {rss[0]/1024:.0f} / {max(rss)/1024:.0f} / {rss[-1]/1024:.0f} | {s:.2f} | {min(fds)}/{max(fds)} | {min(thr)}/{max(thr)} |")
    # Ticks from /status
    p99s, maxes, players, refused, kicked = [], [], [], 0, 0
    for t, port, js in (r + [""] * (3 - len(r)) for r in status):
        try:
            j = json.loads(js)
        except ValueError:
            continue
        tm = j.get("tickMs", {})
        p99s.append(tm.get("p99", 0)); maxes.append(tm.get("max", 0))
        net = j.get("net", {})
        refused = max(refused, net.get("refused", 0)); kicked = max(kicked, net.get("kicked", 0))
    p99s.sort()
    lines += ["", "| Measure | Value | Budget | Pass |", "|---|---|---|---|"]
    def row(name, val, budget, ok):
        lines.append(f"| {name} | {val} | {budget} | {'yes' if ok else '**NO**'} |")
    row("Worst RSS slope after 25% (runs over 3 h)", f"{worst_slope:.2f} MB/h", "< 1 MB/h", worst_slope < 1.0)
    # Whether growth is flattening: slope over the last third of each process's life (informational).
    tail = 0.0
    for pts in by.values():
        if (pts[-1][0] - pts[0][0]) > 3 * 3600:
            cut3 = pts[-1][0] - (pts[-1][0] - pts[0][0]) // 3
            tail = max(tail, slope([(t, r) for t, r, _, _ in pts if t >= cut3]))
    row("Worst RSS slope over the last third (flattening check)", f"{tail:.2f} MB/h", "informational", True)
    if p99s:
        med = p99s[len(p99s) // 2]
        row("Tick p99 (median of 1-min samples)", f"{med:.2f} ms", "< 12 ms on a 4-core box shared with the bots", med < 12)
        row("Tick max seen", f"{max(maxes):.1f} ms", "< 250 ms outside the crash drill", max(maxes) < 250)
    bad = [s for s in scans if len(s) > 2 and s[2] != "0"]
    row("Item scans (duplicates, ledger)", f"{len(scans)} run, {len(bad)} failed", "0 failed", not bad)
    panics = 0
    so = os.path.join(out, "server.out")
    if os.path.exists(so):
        panics = sum(1 for l in open(so, errors="replace") if "panic" in l.lower())
    row("Panics in server.out", panics, "0", panics == 0)
    row("Sockets refused / kicked (max seen)", f"{refused} / {kicked}", "informational", True)
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
