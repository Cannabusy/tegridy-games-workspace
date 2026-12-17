#!/usr/bin/env python3
"""Stream B candidates (Austin's decisions 2026-12-16 22:19 UTC, register SB-01..08) as the
analysis tools see them. Every number is read from crates/shared/src/progression.rs, so the
tools follow the code:

- B+C boss loot (`--boss-redistribution`, SB-02): from danger 10, an ordinary dungeon boss's
  Legendary and Divine shares are multiplied by BC_BOSS_PCT[danger-10] / 100 and the open
  world's by BC_OPEN_PCT / 100 (`progression::redistributed`). Event bosses, the Abyss and the
  dungeon tables are untouched.
- F1 forge (`--forge-f1`, SB-03): the Legendary step takes 1 Divine Catalyst and the Divine step
  3 (`catalysts_for_f1`), always succeeding; catalysts drop at CATALYST_X_F1 times their own
  table (`CATALYST_PPM`) instead of CATALYST_X.

The waits: a drop is exponential; a forge route is fixed input hours plus k catalyst waits
(Erlang k). `route_quantiles` gives mean, median, p90 and p99 of the first of the two.
"""
import math
import re

import valuation as V

SRC = (V.LOTL / "crates/shared/src/progression.rs").read_text()


def _const(name):
    return int(re.search(r"pub const " + name + r": u32 = ([\d_]+);", SRC).group(1).replace("_", ""))


BC_BOSS_PCT = [tuple(V.nums(p)) for p in re.findall(r"\(([\d_]+,\s*[\d_]+)\)", re.search(r"pub const BC_BOSS_PCT[^=]*=\s*\[(.*?)\];", SRC, re.S).group(1))]
assert len(BC_BOSS_PCT) == 11, BC_BOSS_PCT
BC_OPEN_PCT = _const("BC_OPEN_PCT")
CATALYST_X = _const("CATALYST_X")
CATALYST_X_F1 = _const("CATALYST_X_F1")
# progression::F1_CATALYSTS: (Legendary, Divine) by item tier 0-10 and Untiered (11).
F1_CATALYSTS = [tuple(V.nums(p)) for p in re.findall(r"\(([\d_]+,\s*[\d_]+)\)", re.search(r"pub const F1_CATALYSTS[^=]*=\s*\[(.*?)\];", SRC, re.S).group(1))]
assert len(F1_CATALYSTS) == 12, F1_CATALYSTS
UT_TIER = 11
# progression::F1_CATALYST_DANGER_PCT: the F1 catalyst chance by danger (x2 at 10-15).
F1_DANGER_PCT = V.nums(re.search(r"pub const F1_CATALYST_DANGER_PCT[^=]*=\s*\[([^\]]+)\]", SRC).group(1))
assert len(F1_DANGER_PCT) == 20
LIVE_CATALYSTS = {4: 1}  # progression::catalysts_for


def table(name):
    body = re.search(r"pub const " + name + r": RarityTable = RarityTable \{(.*?)\n\};", SRC, re.S).group(1)
    rows = [V.nums(r) for r in re.findall(r"\[([\d_,\s]+)\]", body)]
    assert len(rows) == 20, name
    return rows


RB, RBB = table("RARITY_B"), table("RARITY_B_BOSS")
# progression::CATALYST_PPM: today a copy of rarity B's Divine columns, kept as its own table.
CAT_PPM = [[RB[d][4], RBB[d][4]] for d in range(20)]


def scale_top(row, l, d):
    nl, nd = row[3] * l // 100, row[4] * d // 100
    return [row[0] + row[3] + row[4] - nl - nd, row[1], row[2], nl, nd]


def redistributed(row, danger, boss):
    if danger < 10:
        return list(row)
    i = min(danger, 20) - 10
    return scale_top(row, *BC_BOSS_PCT[i]) if boss else scale_top(row, BC_OPEN_PCT, BC_OPEN_PCT)


def rows(bc):
    """(open, boss) rarity rows by danger 1-20 (index d-1), live or under B+C."""
    if not bc:
        return [list(r) for r in RB], [list(r) for r in RBB]
    return [redistributed(RB[d], d + 1, False) for d in range(20)], [redistributed(RBB[d], d + 1, True) for d in range(20)]


def catalyst_x(f1, danger=20):
    """`EconConfig::catalyst_x_at`."""
    return CATALYST_X_F1 * F1_DANGER_PCT[danger - 1] / 100 if f1 else CATALYST_X


def catalysts(to, f1, tier=10):
    """Catalysts the forge takes to raise a piece of `tier` (11 = Untiered) to rarity `to`."""
    if not f1:
        return LIVE_CATALYSTS.get(to, 0)
    l, d = F1_CATALYSTS[min(tier, UT_TIER)]
    return {3: l, 4: d}.get(to, 0)


def open_catalysts_per_kill(danger, gear, f1):
    """`catalyst_chance` for an ordinary kill: gear chance x CATALYST_PPM x X."""
    return gear * CAT_PPM[danger - 1][0] * catalyst_x(f1, danger) / 1e6


def boss_catalysts_per_kill(danger, f1):
    return CAT_PPM[danger - 1][1] * 1.5 * catalyst_x(f1, danger) / 1e6


def _erlang_surv(k, mu, x):
    if x <= 0:
        return 1.0
    if k == 0:
        return 0.0
    m = mu * x
    term, acc = 1.0, 1.0
    for i in range(1, k):
        term *= m / i
        acc += term
    return math.exp(-m) * acc


def route_quantiles(lam, fixed=None, k=0, mu=None):
    """mean, median, p90, p99 of min(Exp(lam), fixed + Erlang(k, mu)); fixed None = no forge."""
    if lam <= 0 and fixed is None:
        return None

    def surv(t):
        s = math.exp(-lam * t) if lam > 0 else 1.0
        if fixed is not None and t >= fixed:
            s *= _erlang_surv(k, mu, t - fixed) if k else 0.0
        return s

    def quant(q):
        lo, hi = 0.0, 1.0
        while surv(hi) > 1 - q and hi < 1e12:
            hi *= 2
        for _ in range(80):
            m = (lo + hi) / 2
            lo, hi = (m, hi) if surv(m) > 1 - q else (lo, m)
        return hi

    # mean = integral of S, by Simpson's rule up to the p99.99 point.
    top = quant(0.9999)
    n = 2000
    h = top / n
    mean = sum((1 if i in (0, n) else 4 if i % 2 else 2) * surv(i * h) for i in range(n + 1)) * h / 3
    return [mean, quant(0.5), quant(0.9), quant(0.99)]


def test():
    # The B+C multipliers reproduce the code's rows.
    o, b = rows(True)
    assert sum(o[9]) == 1_000_000 and o[9][3] == RB[9][3] * BC_OPEN_PCT // 100
    assert b[19][4] == RBB[19][4] * BC_BOSS_PCT[10][1] // 100
    assert rows(True)[0][:9] == rows(False)[0][:9]
    assert catalysts(3, True, 6) == 1 and catalysts(4, True, 6) == 2 and catalysts(4, True, 8) == 3
    assert catalysts(3, True, 10) == 2 and catalysts(4, True, 10) == 4 and catalysts(4, True, UT_TIER) == 10
    assert catalysts(3, False) == 0 and catalysts(4, False, UT_TIER) == 1
    assert catalyst_x(True, 12) == 2 * catalyst_x(True, 20) and catalyst_x(False, 12) == CATALYST_X
    # Erlang route: no drop, 2 catalysts at rate 1: mean fixed + 2.
    q = route_quantiles(0.0, 5.0, 2, 1.0)
    assert abs(q[0] - 7.0) < 0.01, q
    # Drop only: the exponential.
    q = route_quantiles(0.01)
    assert abs(q[0] - 100) < 0.5 and abs(q[1] - 100 * math.log(2)) < 0.01
    print("candidate: self-test passed")


if __name__ == "__main__":
    test()
