#!/usr/bin/env python3
"""Day-zero economy baseline (ECON-BASE, Austin 2026-12-18): one price for every item and rarity,
set so an ordinary hour of play is worth what Austin's per-hour targets say, from what the game
really drops.

Inputs (all regenerated from the game's own code at any commit):
  --units      kernel test day_zero_loot::day_zero_units: every kill/clear's loot under the live
               server flags (deploy/server.args), one looter.
  --catalogue  kernel test day_zero_loot::day_zero_catalogue: every Market thing at each rarity
               with its live guide.
  --chains     kernel test day_zero_chains: every conversion (smelt, brew, cook, tools,
               blueprints...), for cost-based prices of processed goods.
  --sb05       the SB-05 candidate registry (decision-package/.../sb05_valuation_registry.csv):
               the time-based values of Legendary/Divine/Untiered/set gear, catalysts and eggs,
               which this baseline keeps (Austin: preserve the reviewed jackpots).

Method (docs/economy-baseline-2026-12-18.md):
  1. Danger-independent things get a value from their own route: ore by a mining hour at the
     danger its metal is mined (a gathering hour worth MINING_SHARE of a fighting hour there),
     bars and processed goods at input cost plus a margin, potions under the shop's price,
     kill-dropped eggs/elixirs/materials at fixed abundance values (CONFIG).
  2. Ordinary tiered gear (Common, Uncommon, Rare) = base(tier) x rarity(tier, r) x liquidity.
     rarity = (share of Commons / share of that rarity among the tier's drops) ** RARITY_ALPHA:
     scarcer is dearer, but not one-for-one, since a Rare does the same job as a Common with a
     little more. liquidity = (classes that can wear it / 4) ** 0.25, held to 0.8-1.3 (SB-05).
     base(tier) is fitted (iterative scaling) so the expected TYPICAL value of an ordinary realm
     hour at every danger lands on TARGET(danger) after the danger-independent things.
  3. Legendary/Divine tiered gear, Untiered, set pieces, catalysts, Legendary/Divine eggs keep
     SB-05's time-based values (jackpots); T0-T5 Legendary/Divine are scaled by LOW_TIER_JACKPOT
     (progression gear used for a few hours is not worth the catalyst it would take to forge).
  4. Keys = KEY_SHARE of the expected value of one clear of their dungeon at the new prices.
  5. Plans = PLAN_SHARE of (the Untiered Rare it makes minus the blueprint's other inputs).
  6. Hours are drawn by resampling real kills and clears: median/mean/p90/p99 of the typical
     value and of everything (jackpots included), under live and baseline prices.

Standard library only.
"""
import argparse
import bisect
import collections
import csv
import json
import math
import random
import sys

M = 1_000_000
RARITY = ["Common", "Uncommon", "Rare", "Legendary", "Divine"]

CONFIG = {
    # Austin's typical sellable value of an ordinary active hour (2026-12-18 §5): a point inside
    # each band, interpolated geometrically between dangers. Bands: D1-5 25-150K, D6-10 150-500K,
    # D11-15 0.5-1.5M, D16-19 1.5-3M, D20 2-4M.
    "target": {1: 40_000, 5: 120_000, 6: 180_000, 10: 420_000, 11: 600_000, 15: 1_300_000, 16: 1_700_000, 19: 2_700_000, 20: 3_000_000},
    # A typical solo player's realm hour: trash kills and lair elites (assumption; the live
    # session report and resident measurements are the check).
    "kph": {1: 600, 5: 750, 10: 900, 15: 1000, 20: 1000},
    "elites_h": 6,
    # Dungeon farming: clears an hour including finding the way in.
    # Dungeon clears an hour for an organised four (Austin's D2 ruling compares dungeons with
    # the realm for that party): measured clear time of a mixed four (tools/valuation/measured/
    # dung007_clears.csv, failed runs counted) plus `between_runs_s`; `clears_h` where unmeasured.
    "clears_h": 9,
    "between_runs_s": 300,
    # A gathering hour is worth this share of a fighting hour at the danger it is done at.
    "mining_share": 0.75,
    # Ore an hour for an advanced miner (GATH-011 thread, measure_gathering, live candidate).
    "ore_h": {"Copper Ore": 481, "Iron Ore": 443, "Silver Ore": 427, "Gold Ore": 398, "Cobalt Ore": 359, "Crimsonite Ore": 314, "Riftstone Ore": 253, "Coal": 306},
    # The middle danger of each metal's three rings (gather::ring_metal); coal is mined with
    # cobalt and up.
    "ore_danger": {"Copper Ore": 2, "Iron Ore": 5, "Silver Ore": 8, "Gold Ore": 11, "Cobalt Ore": 14, "Crimsonite Ore": 17, "Riftstone Ore": 20, "Coal": 14},
    "fish": ["Perch", "Catfish", "Trout", "Eel", "Salmon", "Pufferfish", "Swordfish", "Rift Koi"],
    "fish_h": 819,
    "process_margin": {"smelt": 0.10, "tool": 0.15, "cook": 0.25, "brew": 0.20},
    # Kill-dropped abundant things (danger-independent, gold each).
    "fixed": {
        "material-0": 40,        # Ditch Weed (herb): five brew a 1,000-gold-shop potion
        "material-2": 120,       # Essence: every bench, forge and tool recipe burns it
        "Health Potion": 400, "Mana Potion": 400,   # 40% of the shop's 1,000
        "Tincture of Fury": 2_000, "Tincture of Warding": 2_000,   # 40% of the shop's 5,000
        "Potion of Recall": 10_000,
        "Elixir of Fortune": 25_000,
        "stat_elixir": 40_000,   # Elixir of HP/MP/ATT/DEF/SPD/DEX/VIT/WIS (+1 for good)
        "egg": [2_500, 8_000, 30_000],   # found Common/Uncommon/Rare eggs (Pet Sitter sells 30K/100K/400K)
        "Bank Expansion": 500_000,       # = the vault upgrade it replaces (town::VAULT_UPGRADE_PRICE)
        "Gold Pouch": 50_500,            # the gold inside, on average
    },
    # Ordinary rarity price factors: scarcity (Common count / this rarity's count, measured
    # per tier) to this power, at least `rarity_floor` (Austin 2026-12-18 22:18 UTC: Uncommon a
    # meaningful upgrade, Rare rewarding to obtain).
    "rarity_alpha": 0.75,
    "rarity_floor": [1.0, 2.5, 8.0],
    "liquidity": (0.8, 1.3),
    # Legendary and Divine tiered gear: the median piece of each tier lands here (Austin's
    # scale: T0-T5 are outgrown in hours, so advanced/endgame bands; T6-T8 Legendary "desirable
    # high-rarity" 0.5-5M, T9-T10 Legendary and T6-T8 Divine "exceptional" 5-50M, T9-T10 Divine
    # "rare endgame" 50-250M). Pieces keep SB-05's spread around the median (class reach).
    "jackpot_median": {
        3: {0: 15_000, 1: 25_000, 2: 40_000, 3: 70_000, 4: 120_000, 5: 200_000, 6: 1_000_000, 7: 1_500_000, 8: 2_500_000, 9: 6_000_000, 10: 10_000_000},
        4: {0: 60_000, 1: 100_000, 2: 160_000, 3: 280_000, 4: 480_000, 5: 800_000, 6: 6_000_000, 7: 9_000_000, 8: 15_000_000, 9: 40_000_000, 10: 75_000_000},
    },
    "key_share": 0.35,
    "plan_share": 0.5,
    # Fewer-drops candidate (option A): ordinary gear and found eggs per kill divided by this,
    # Legendary/Divine/Untiered per kill unchanged.
    "volume_div": 1,
    "hours": 3000,
    "seed": 7,
}

JACKPOT_CATS = {"untiered", "set"}

# Austin 2026-12-18 23:29 UTC "Exceptional Equipment Valuation Correction" (word for word in
# docs/exceptional-valuation-2026-12-18.md): no default valuation over ~1.2B at any rarity; the
# finished item at its top rarity sits in its category's band. His approved Untiered time
# categories (SB-01, sb01_ut_categories.csv) map onto his valuation categories:
UT_BANDS = {
    "Accessible": (1e6, 25e6),        # Accessible UT
    "Uncommon": (25e6, 50e6),         # Desirable UT
    "Rare": (50e6, 150e6),            # Rare endgame
    "Exceptional": (150e6, 300e6),    # Exceptional and best-in-slot
    "Mega-rare": (300e6, 600e6),      # Mega-rare
    "Mythical": (600e6, 1.2e9),       # Mythical jackpot
}
# The finished (Divine) value's share at each rarity: each step adds an enchantment, so each
# is worth clearly more than the one below (his "upgrading justified by effectiveness").
UT_LADDER = [0.30, 0.38, 0.50, 0.70, 1.0]
VALUE_MAX = 1.2e9

# Keys are `key-<dungeon index>`; the index is the dungeon's place in content/world.json.
try:
    import os
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "content", "world.json")) as _f:
        _ds = json.load(_f).get("dungeons", [])
        DUNGEON_IDS = [d.get("id") for d in _ds]
        DUNGEON_DANGER = {d.get("id"): max(d.get("danger", 0) or 0, d.get("tier", 0) or 0) for d in _ds}
except OSError:
    DUNGEON_IDS, DUNGEON_DANGER = [], {}


def interp(points, d):
    ks = sorted(points)
    if d <= ks[0]:
        return points[ks[0]]
    if d >= ks[-1]:
        return points[ks[-1]]
    i = bisect.bisect_right(ks, d)
    a, b = ks[i - 1], ks[i]
    t = (d - a) / (b - a)
    return points[a] * (points[b] / points[a]) ** t


def tier_num(label):
    if not label:
        return None
    if label == "UT":
        return 11
    try:
        return int(label.lstrip("T"))
    except ValueError:
        return None


def is_jackpot(cat, rarity, key):
    if cat in JACKPOT_CATS:
        return True
    if cat == "gear" and rarity >= 3:
        return True
    if cat == "egg" and rarity >= 3:
        return True
    return key in ("Divine Catalyst",) or key.startswith("Plan:")


def load_units(path):
    """{(activity, danger): {unit: [(key, rarity, cat, tier, qty, live_each)]}}"""
    acts = collections.defaultdict(lambda: collections.defaultdict(list))
    with open(path) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            acts[(r["activity"], int(r["danger"]))][int(r["unit"])].append((r["key"], int(r["rarity"]), r["category"], r["tier"], int(r["qty"]), int(r["live_each"])))
    return acts


def unit_counts(path_log_or_cfg, acts):
    """How many units each activity ran (empty units leave no rows): from the run's env."""
    return {k: max(v) + 1 if v else 0 for k, v in acts.items()}


def load_catalogue(path):
    rows = []
    with open(path) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            r["rarity"] = int(r["rarity"])
            r["classes"] = int(r["classes"] or 0)
            r["live_each"] = int(r["live_each"])
            rows.append(r)
    # Egg items appear twice (Market egg book and item list): keep the book rows, by rarity.
    names = {"Common Egg": 0, "Uncommon Egg": 1, "Rare Egg": 2, "Legendary Egg": 3, "Divine Egg": 4}
    out, seen = [], set()
    for r in rows:
        if r["category"] == "egg":
            if r["key"] in names:
                r["rarity"] = names[r["key"]]
            if (r["key"], r["rarity"]) in seen:
                continue
        seen.add((r["key"], r["rarity"]))
        out.append(r)
    return out


def load_sb05(path):
    v = {}
    with open(path) as f:
        for r in csv.DictReader(f):
            rr = RARITY.index(r["rarity"]) if r["rarity"] in RARITY else 0
            val = int(float(r["candidate_value"] or 0))
            v[(r["key"], rr)] = val
            v[(r["name"], rr)] = val
    return v


def load_chains(path):
    rows = []
    with open(path) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            ins = []
            for part in filter(None, r["inputs"].split(";")):
                k, q = part.rsplit(":", 1)
                rar = 0
                if "@" in k:
                    k, rar = k.rsplit("@", 1)
                    rar = int(rar)
                ins.append((k, rar, int(q)))
            r["ins"] = ins
            rows.append(r)
    return rows


class Baseline:
    def __init__(self, cat, units, chains, sb05, c):
        self.cat, self.units, self.chains, self.sb05, self.c = cat, units, chains, sb05, c
        self.price = {}      # (key, rarity) -> value
        self.why = {}
        self.info = {(r["key"], r["rarity"]): r for r in cat}
        self.sb01 = {}       # key -> SB-01 Untiered category row (set by main)

    def set(self, k, r, v, why):
        self.price[(k, r)] = int(round(v))
        self.why[(k, r)] = why

    def get(self, k, r=0):
        return self.price.get((k, r), self.price.get((k, 0)))

    # ---- 1. danger-independent things ----------------------------------------------------
    def fixed_things(self):
        c = self.c
        T = lambda d: interp(c["target"], d)
        for ore, d in c["ore_danger"].items():
            v = c["mining_share"] * T(d) / c["ore_h"][ore]
            self.set(ore, 0, v, f"mining hour at D{d}: {c['mining_share']:.0%} of {T(d)/1e3:.0f}K / {c['ore_h'][ore]} an hour")
        self.set("material-1", 0, self.get("Iron Ore"), "= Iron Ore")
        f = c["fixed"]
        for k in ("material-0", "material-2", "Health Potion", "Mana Potion", "Tincture of Fury", "Tincture of Warding", "Potion of Recall", "Elixir of Fortune", "Bank Expansion", "Gold Pouch"):
            self.set(k, 0, f[k], "abundance value (CONFIG fixed)")
        self.set("material-3", 0, f["Health Potion"], "= Health Potion")
        for r in self.cat:
            if r["category"] == "elixir" and r["key"] != "Elixir of Fortune":
                self.set(r["key"], 0, f["stat_elixir"], "stat elixir, abundance value")
            if r["category"] == "egg" and r["rarity"] < 3:
                self.set(r["key"], r["rarity"], f["egg"][r["rarity"]], "found egg, abundance value (the Pet Sitter's price is a ceiling)")
            if r["category"] == "egg" and r["rarity"] >= 3:
                v = self.sb05.get(("token-" + r["key"].lower().replace(" ", "-"), 0)) or self.sb05.get((r["key"], 0)) or r["live_each"]
                self.set(r["key"], r["rarity"], v, "SB-05 found-egg time value (kept)")
        # Processed goods at input cost plus a margin (smelt first: tools and food use bars).
        for op in ("smelt", "brew", "cook", "tool"):
            for row in self.chains:
                if row["op"] != op:
                    continue
                cost = 0
                for k, rr, q in row["ins"]:
                    v = self.get(k, rr)
                    if v is None:
                        v = self.sb05.get((k, rr), 0)
                    cost += v * q
                cost /= max(1, int(row["output_qty"] or 1))
                key = row["output_key"]
                v = cost * (1 + c["process_margin"][op])
                if op == "brew" and self.get(key) is not None:
                    if v > self.get(key):
                        self.why[(key, 0)] += f"; brewing costs {v:.0f}"
                    continue
                if (key, 0) not in self.price:
                    self.set(key, 0, v, f"{op}: inputs {cost:.0f} + {c['process_margin'][op]:.0%}")
        # Fish: a rod of tier t lands the first t+2 fish, the lower of two draws
        # (gather::roll), so P(fish i) = (2(n-i)-1)/n^2. Solved from the cheapest fish up so
        # each rod's hour pays mining_share of the target at its metal's danger (rod t ~ metal t).
        names = c["fish"]
        dang = list(c["ore_danger"].values())[:7]
        vals = []
        for t in range(7):
            n = min(t + 2, len(names))
            H = c["mining_share"] * T(dang[t]) / c["fish_h"]
            if t == 0:
                vals = [H * 0.6]
            p = [(2 * (n - i) - 1) / n ** 2 for i in range(n)]
            known = sum(p[i] * vals[i] for i in range(len(vals)))
            vals.append(max((H - known) / p[n - 1], vals[-1] * 1.2))
        for i, name in enumerate(names):
            v = float(f"{vals[min(i, len(vals) - 1)]:.2g}")
            self.set(name, 0, v, f"fishing hour: rod T{max(i - 1, 0)} pays {c['mining_share']:.0%} of the target at its metal's danger, {c['fish_h']} fish an hour")
        # Anything else kept (SB-05 kept today's).
        for r in self.cat:
            if r["category"] == "resource" and (r["key"], 0) not in self.price:
                v = self.sb05.get((r["key"], 0)) or r["live_each"]
                self.set(r["key"], 0, v, "SB-05 (kept)")

    # ---- 3. jackpots ---------------------------------------------------------------------
    def jackpots(self):
        jm = {int(k): {int(t): v for t, v in row.items()} for k, row in self.c["jackpot_median"].items()}
        groups = collections.defaultdict(list)
        for r in self.cat:
            t = tier_num(r["tier"])
            if r["category"] == "gear" and r["rarity"] >= 3 and t is not None and self.sb05.get((r["key"], r["rarity"])):
                groups[(t, r["rarity"])].append(self.sb05[(r["key"], r["rarity"])])
        med = {k: sorted(v)[len(v) // 2] for k, v in groups.items()}
        for r in self.cat:
            k, rr, cat = r["key"], r["rarity"], r["category"]
            t = tier_num(r["tier"])
            if cat == "gear" and rr >= 3 or cat in ("untiered", "set"):
                v = self.sb05.get((k, rr))
                why = "SB-05 time value (kept)"
                if v is None:
                    v = r["live_each"]
                    why = "not in SB-05: live guide kept (review)"
                if cat == "gear" and t is not None and t in jm.get(rr, {}):
                    m = med.get((t, rr))
                    spread = v / m if m and why.startswith("SB-05") else 1.0
                    v = float(f"{jm[rr][t] * spread:.2g}")
                    why = f"T{t} {RARITY[rr]} median {jm[rr][t]/1e6:g}M (Austin's scale) x SB-05 spread {spread:.2f}"
                self.set(k, rr, v, why)
            if k == "Divine Catalyst":
                self.set(k, 0, self.sb05.get((k, 0), r["live_each"]), "SB-05 time value (kept)")

    def ut_categories(self, sb01):
        """Every Untiered identity by Austin's categories: the finished Divine in its band,
        placed by acquisition time (SB-01 Divine mean hours) and how many classes wear it; the
        lower rarities by `UT_LADDER`. Replaces the SB-05 time values (up to 6.6B)."""
        if not sb01:
            return
        groups = collections.defaultdict(list)
        classes = {r["key"]: r["classes"] for r in self.cat if r["category"] == "untiered"}
        for k, row in sb01.items():
            if k not in classes:
                continue
            h = float(row.get("Divine_mean_h") or row.get("target_mean_h") or 1)
            groups[row["category"]].append((math.log(max(h, 1)) + math.log(self.liquidity(classes[k])), k))
        for cat, items in groups.items():
            lo, hi = UT_BANDS[cat]
            items.sort()
            n = len(items)
            for i, (_, k) in enumerate(items):
                pos = 0.1 + 0.8 * (i / (n - 1) if n > 1 else 0.5)
                top = min(lo * (hi / lo) ** pos, VALUE_MAX)
                for rr in range(5):
                    v = float(f"{top * UT_LADDER[rr]:.2g}")
                    self.set(k, rr, v, f"UT {cat} (SB-01): Divine {top/1e6:.0f}M in {lo/1e6:g}-{hi/1e6:g}M by acquisition time and classes; x{UT_LADDER[rr]:.2f} at this rarity")

    def untiered_below_rare(self):
        """Untiered home and pool rows drop plain (Common); SB-05's time value of that drop route
        sits on the Rare row. Common and Uncommon are the Rare less the forge steps up to it
        (essence, ingots at these prices), so forging an Untiered up neither makes nor loses."""
        step = {}
        for row in self.chains:
            if row["op"] == "forge" and int(row["output_rarity"] or 0) in (1, 2):
                cost = sum((self.get(k, rr) or 0) * q for k, rr, q in row["ins"] if k != row["output_key"])
                step[(row["output_key"], int(row["output_rarity"]))] = cost
        for r in self.cat:
            if r["category"] != "untiered" or r["rarity"] != 2:
                continue
            k, rare = r["key"], self.get(r["key"], 2)
            if rare is None:
                continue
            u = max(rare - step.get((k, 2), 0), rare * 0.5)
            c = max(u - step.get((k, 1), 0), rare * 0.4)
            self.set(k, 1, float(f"{u:.3g}"), f"Untiered Rare {rare/1e6:.1f}M less the forge step to Rare ({step.get((k, 2), 0)/1e6:.2f}M)")
            self.set(k, 0, float(f"{c:.3g}"), f"the drop (plain): Untiered Rare {rare/1e6:.1f}M less both forge steps")

    # ---- 2. ordinary gear ----------------------------------------------------------------
    def liquidity(self, classes):
        lo, hi = self.c["liquidity"]
        return min(hi, max(lo, (max(classes, 1) / 4) ** 0.25))

    def rarity_factors(self):
        cnt = collections.defaultdict(lambda: [0, 0, 0])
        for (act, d), us in self.units.items():
            if act not in ("realm", "elite"):
                continue
            for items in us.values():
                for k, rr, cat, tier, q, _ in items:
                    t = tier_num(tier)
                    if cat == "gear" and rr < 3 and t is not None:
                        cnt[t][rr] += q
        a = self.c["rarity_alpha"]
        self.rf = {}
        for t in range(12):
            cC, cU, cR = cnt.get(t, [0, 0, 0])
            if cC and cU and cR:
                self.rf[t] = [1.0, (cC / cU) ** a, (cC / cR) ** a]
            else:
                self.rf[t] = [1.0, 2 ** a * 1.4, 6 ** a * 1.4]
            fl = self.c["rarity_floor"]
            self.rf[t] = [max(f, fl[i]) for i, f in enumerate(self.rf[t])]
        return self.rf

    def gear_weight(self, key, rr):
        info = self.info.get((key, rr))
        t = tier_num(info["tier"]) if info else None
        if t is None:
            return None, 0.0
        return t, self.rf[t][rr] * self.liquidity(info["classes"])

    def hour_expect(self, act, d, scale, priced_only=True):
        """Expected typical non-gear value and per-tier weighted gear counts for one hour."""
        us = self.units.get((act, d), {})
        n = self.n_units[(act, d)]
        if not n:
            return 0.0, collections.Counter()
        ng, gw = 0.0, collections.Counter()
        for items in us.values():
            for k, rr, cat, tier, q, _ in items:
                if is_jackpot(cat, rr, k):
                    continue
                if cat == "gear":
                    t, w = self.gear_weight(k, rr)
                    if t is not None:
                        gw[t] += q * w * scale / n / self.c["volume_div"]
                    continue
                if cat == "coins":
                    ng += q * scale / n
                    continue
                v = self.get(k, rr)
                if v is not None:
                    ng += q * v * scale / n / (self.c["volume_div"] if cat == "egg" else 1)
        return ng, gw

    def fit_gear(self):
        c = self.c
        self.rarity_factors()
        need = {}
        rows = {}
        for d in range(1, 21):
            kph = interp(c["kph"], d)
            ng1, gw1 = self.hour_expect("realm", d, kph)
            ng2, gw2 = self.hour_expect("elite", d, c["elites_h"])
            T = interp(c["target"], d)
            need[d] = max(T - ng1 - ng2, 0.3 * T)
            rows[d] = gw1 + gw2
            self.nongear_h = getattr(self, "nongear_h", {})
            self.nongear_h[d] = ng1 + ng2
        B = {t: 1000.0 * (1.6 ** t) for t in range(11)}
        for _ in range(200):
            for t in range(11):
                num = den = 0.0
                for d in range(1, 21):
                    E = sum(B[s] * w for s, w in rows[d].items() if s in B)
                    if E <= 0 or rows[d].get(t, 0) <= 0:
                        continue
                    share = B[t] * rows[d][t] / E
                    num += share * math.log(need[d] / E)
                    den += share
                if den:
                    B[t] *= math.exp(num / den)
        # Higher tiers never cheaper than lower ones.
        for t in range(1, 11):
            B[t] = max(B[t], B[t - 1])
        self.B, self.need = B, need
        for r in self.cat:
            if r["category"] != "gear" or r["rarity"] >= 3:
                continue
            t = tier_num(r["tier"])
            if t is None or t > 10:
                continue
            liq = self.liquidity(r["classes"])
            v = B[t] * self.rf[t][r["rarity"]] * liq
            v = float(f"{v:.2g}")
            self.set(r["key"], r["rarity"], v, f"base T{t} {B[t]/1e3:.1f}K x rarity {self.rf[t][r['rarity']]:.2f} x liquidity {liq:.2f} ({r['classes']} classes)")

    # ---- 4-5. keys and plans -------------------------------------------------------------
    def keys_plans(self):
        dungeons = {}
        for (act, d), us in self.units.items():
            if act.startswith("dungeon:"):
                n = self.n_units[(act, d)]
                tot = sum(self.value(items)[0] + self.value(items)[1] for items in us.values())
                dungeons[act.split(":", 1)[1]] = tot / max(n, 1)
        self.clear_value = dungeons
        self.shop = {row["output_key"]: sum(q for k, _, q in row["ins"] if k == "gold") for row in self.chains if row["op"] == "shop_buy"}
        for r in self.cat:
            if r["category"] != "key":
                continue
            d = r["key"][4:] if r["key"].startswith("key-") else None
            d = DUNGEON_IDS[int(d)] if d and d.isdigit() and int(d) < len(DUNGEON_IDS) else d
            shop = self.shop.get(r["key"])
            if d in dungeons:
                v = float(f"{self.c['key_share'] * dungeons[d]:.2g}")
                why = f"{self.c['key_share']:.0%} of one clear's expected value ({dungeons[d]/1e3:.0f}K)"
                if shop is not None and shop < v:
                    v, why = shop, why + f"; the shop sells it for {shop/1e3:.0f}K, a ceiling"
                self.set(r["key"], 0, v, why)
            elif d in DUNGEON_DANGER and dungeons:
                # Not cleared in the harness (an event or Abyss dungeon): the measured dungeon of
                # the nearest danger stands in for it.
                dd = DUNGEON_DANGER[d]
                near = min(dungeons, key=lambda x: (abs(DUNGEON_DANGER.get(x, 0) - dd), x))
                v = float(f"{self.c['key_share'] * dungeons[near]:.2g}")
                why = f"{self.c['key_share']:.0%} of a clear of {near} (nearest measured danger to D{dd})"
                if shop is not None and shop < v:
                    v, why = shop, why + f"; the shop sells it for {shop/1e3:.0f}K, a ceiling"
                self.set(r["key"], 0, v, why)
            else:
                self.set(r["key"], 0, r["live_each"], "no dungeon uses this key id yet (reserved, never drops): live guide kept")
        for row in self.chains:
            if row["op"] != "blueprint":
                continue
            out = self.get(row["output_key"], 0)
            plan = [k for k, _, _ in row["ins"] if k.startswith("Plan:")]
            if out is None or not plan:
                continue
            other = sum((self.get(k, rr) or 0) * q for k, rr, q in row["ins"] if not k.startswith("Plan:"))
            v = max(self.c["plan_share"] * (out - other), out * 0.05)
            self.set(plan[0], 0, v, f"{self.c['plan_share']:.0%} of (the Untiered it makes {out/1e6:.1f}M - other inputs {other/1e6:.2f}M)")

    def value(self, items, live=False, thin=1):
        """(typical, jackpot) gold of one unit's items; under the fewer-drops candidate
        (`thin` > 1) ordinary gear and found eggs count 1/thin (expected value)."""
        t, j, parts = self.value_parts(items, live)
        return t + sum(parts) / thin, j

    def value_parts(self, items, live=False):
        """(typical not thinned, jackpot, [each ordinary gear piece or found egg])."""
        typ = jack = 0
        parts = []
        for k, rr, cat, tier, q, live_each in items:
            if cat == "coins":
                typ += q
                continue
            v = live_each if live else self.get(k, rr)
            if v is None:
                # Every drop is in the catalogue (weapon variants included since REV-103); a
                # design that is not would pay nothing under the baseline.
                v = live_each if live or cat != "gear" else 0
            if is_jackpot(cat, rr, k):
                jack += v * q
            elif cat in ("gear", "egg"):
                parts.extend([v] * q)
            else:
                typ += v * q
        return typ, jack, parts

    def build(self, n_units):
        self.n_units = n_units
        self.fixed_things()
        self.jackpots()
        self.untiered_below_rare()
        self.ut_categories(self.sb01)
        self.fit_gear()
        self.keys_plans()
        # Weapon variants: the same gun with another name and picture, same stats, so the same
        # price as the standard gun of their family and tier, at every rarity.
        for r in self.cat:
            b = r.get("base") or ""
            if b and self.get(b, r["rarity"]) is not None:
                self.set(r["key"], r["rarity"], self.get(b, r["rarity"]), f"weapon variant of {b}: same stats, same price")
        # Anything left: live guide, marked for review.
        for r in self.cat:
            if (r["key"], r["rarity"]) not in self.price:
                self.set(r["key"], r["rarity"], r["live_each"], "no route: live guide kept (review)")

    # ---- 6. hours -------------------------------------------------------------------------
    def hours(self, act_units, n_units, per_hour, live, rng, n_hours, thin=1):
        """Draw hours: per_hour units from each (activity) pool, resampled. Returns sorted
        (typical, total) lists."""
        pools = []
        for key, k in per_hour:
            n = n_units.get(key, 0)
            if not n:
                continue
            us = act_units[key]
            vals = [self.value_parts(us.get(i, []), live) for i in range(n)]
            pools.append((vals, k))
        typ, tot = [], []
        for _ in range(n_hours):
            a = b = 0.0
            for vals, k in pools:
                kk = int(k) + (1 if rng.random() < k - int(k) else 0)
                for _ in range(kk):
                    t, j, parts = vals[rng.randrange(len(vals))]
                    a += t + (sum(parts) if thin == 1 else sum(v for v in parts if rng.random() * thin < 1))
                    b += j
            typ.append(a)
            tot.append(a + b)
        return sorted(typ), sorted(tot)


def measured_clears(c):
    """Clears an hour of a mixed four by dungeon, from the measured clear times."""
    import os
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "measured", "dung007_clears.csv")
    runs = collections.defaultdict(list)
    try:
        with open(path) as f:
            for r in csv.DictReader(f):
                if r["party"] == "mixed four":
                    runs[r["dungeon"]].append((int(r["cleared"]), float(r["seconds"])))
    except OSError:
        return {}
    out = {}
    for d, v in runs.items():
        ok = sorted(s for cl, s in v if cl)
        if ok:
            # Failed runs cost their time too: time per success = median time / clear rate.
            out[d] = 3600 / (ok[len(ok) // 2] / (len(ok) / len(v)) + c["between_runs_s"])
    return out


def stats(xs):
    n = len(xs)
    q = lambda p: xs[min(n - 1, int(p * n))]
    return {"median": q(0.5), "mean": sum(xs) / n, "p90": q(0.9), "p99": q(0.99)}


def fmt(v):
    if v >= 1e9:
        return f"{v/1e9:.2f}B"
    if v >= 1e6:
        return f"{v/1e6:.2f}M"
    if v >= 1e3:
        return f"{v/1e3:.0f}K"
    return f"{v:.0f}"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--units", required=True)
    ap.add_argument("--catalogue", required=True)
    ap.add_argument("--chains", required=True)
    ap.add_argument("--sb05", required=True)
    ap.add_argument("--sb01", help="sb01_ut_categories.csv (default: beside --sb05)")
    ap.add_argument("--counts", required=True, help="JSON: units run per activity (trash, elites, clears, abyss, events)")
    ap.add_argument("--config", help="JSON overrides of CONFIG")
    ap.add_argument("--out", required=True, help="output folder")
    a = ap.parse_args()
    c = dict(CONFIG)
    if a.config:
        c.update(json.load(open(a.config)))
    units = load_units(a.units)
    counts = json.load(open(a.counts))
    n_units = {}
    for key in units:
        act = key[0].split(":")[0]
        n_units[key] = counts[{"realm": "trash", "elite": "elites", "dungeon": "clears", "abyss": "abyss", "event": "events"}[act]]
    bl = Baseline(load_catalogue(a.catalogue), units, load_chains(a.chains), load_sb05(a.sb05), c)
    import os
    sb01 = a.sb01 or os.path.join(os.path.dirname(a.sb05), "sb01_ut_categories.csv")
    bl.sb01 = {r["key"]: r for r in csv.DictReader(open(sb01))}
    bl.build(n_units)
    import os
    os.makedirs(a.out, exist_ok=True)
    # Registry.
    with open(os.path.join(a.out, "baseline_registry.csv"), "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["key", "name", "category", "tier", "slot", "classes", "rarity", "live_guide", "baseline", "ratio", "route"])
        for r in bl.cat:
            v = bl.price[(r["key"], r["rarity"])]
            w.writerow([r["key"], r["name"], r["category"], r["tier"], r["slot"], r["classes"], RARITY[r["rarity"]] if r["category"] in ("gear", "untiered", "set", "egg") else "", r["live_each"], v, f"{v / max(r['live_each'], 1):.4f}", bl.why[(r["key"], r["rarity"])]])
    # The game's table (`--baseline-prices`): Market code and value, then what it is, for review.
    with open(os.path.join(a.out, "baseline-prices.tsv"), "w") as f:
        f.write("code\tvalue\tkey\trarity\troute\n")
        f.write("# ECON-BASE day-zero baseline guide prices (candidate, off). Generated by tools/valuation/baseline.py;\n")
        f.write("# loaded by `server --baseline-prices` from content/economy/baseline-prices.tsv. Do not edit by hand.\n")
        for r in bl.cat:
            if not r.get("code"):
                continue
            v = max(1, int(round(bl.price[(r["key"], r["rarity"])])))
            f.write(f"{r['code']}\t{v}\t{r['key']}\t{r['rarity']}\t{bl.why[(r['key'], r['rarity'])]}\n")
    # Hours.
    rng = random.Random(c["seed"])
    res = []
    for d in range(1, 21):
        kph = interp(c["kph"], d)
        per = [(("realm", d), kph), (("elite", d), c["elites_h"])]
        for live in (True, False):
            typ, tot = bl.hours(units, n_units, per, live, rng, c["hours"], thin=1 if live else c["volume_div"])
            res.append({"activity": "realm", "danger": d, "prices": "live" if live else "baseline", "target": interp(c["target"], d), **{f"typ_{k}": v for k, v in stats(typ).items()}, **{f"all_{k}": v for k, v in stats(tot).items()}})
    clears = measured_clears(c)
    for (act, d) in sorted(k for k in units if k[0].startswith("dungeon:")):
        per = [((act, d), clears.get(act.split(":", 1)[1], c["clears_h"]))]
        for live in (True, False):
            typ, tot = bl.hours(units, n_units, per, live, rng, c["hours"] // 3, thin=1 if live else c["volume_div"])
            res.append({"activity": act, "danger": d, "prices": "live" if live else "baseline", "target": interp(c["target"], d), **{f"typ_{k}": v for k, v in stats(typ).items()}, **{f"all_{k}": v for k, v in stats(tot).items()}})
    for act, d in (("abyss", 20), ("event", 6)):
        for live in (True, False):
            typ, tot = bl.hours(units, n_units, [((act, d), 1)], live, rng, c["hours"], thin=1 if live else c["volume_div"])
            res.append({"activity": act + " (one run/kill)", "danger": d, "prices": "live" if live else "baseline", "target": 0, **{f"typ_{k}": v for k, v in stats(typ).items()}, **{f"all_{k}": v for k, v in stats(tot).items()}})
    with open(os.path.join(a.out, "baseline_hours.csv"), "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(res[0].keys()))
        w.writeheader()
        for r in res:
            w.writerow({k: (round(v) if isinstance(v, float) else v) for k, v in r.items()})
    json.dump({"config": {k: v for k, v in c.items()}, "base_by_tier": {t: round(v) for t, v in bl.B.items()}, "rarity_factors": {t: [round(x, 3) for x in v] for t, v in bl.rf.items()}, "nongear_per_realm_hour": {d: round(v) for d, v in bl.nongear_h.items()}, "clear_value": {k: round(v) for k, v in bl.clear_value.items()}}, open(os.path.join(a.out, "baseline_summary.json"), "w"), indent=1, default=str)
    print("base by tier:", {t: fmt(v) for t, v in bl.B.items()})
    print("rarity factors:", {t: [round(x, 2) for x in v] for t, v in bl.rf.items() if t <= 10})
    print(f"{'activity':28} {'D':>2} {'prices':8} {'target':>7} | typical med / mean / p90 / p99 | all med / mean / p90 / p99")
    for r in res:
        print(f"{r['activity']:28} {r['danger']:>2} {r['prices']:8} {fmt(r['target']):>7} | {fmt(r['typ_median'])} / {fmt(r['typ_mean'])} / {fmt(r['typ_p90'])} / {fmt(r['typ_p99'])} | {fmt(r['all_median'])} / {fmt(r['all_mean'])} / {fmt(r['all_p90'])} / {fmt(r['all_p99'])}")


if __name__ == "__main__":
    main()
