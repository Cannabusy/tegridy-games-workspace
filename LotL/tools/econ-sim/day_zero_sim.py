#!/usr/bin/env python3
"""Fresh-economy simulation for the day-zero baseline (ECON-BASE, Austin 2026-12-18 section 7).
MODELED results, not measured live data.

A new world opens with N players at 0 gold and nothing in the bank. Each player plays on a
schedule, climbs danger with active hours, and spends each hour on realm farming, dungeons,
mining, fishing or crafting. What an hour yields at each danger is MEASURED: the kernel harness
(`crates/kernel/tests/day_zero_loot.rs`) killed real monsters and cleared real dungeons under
deploy/server.args (+ the candidate flags it was run with). What it is worth is the baseline
registry (`tools/valuation/baseline.py`). Everything else (play time, progression speed, mix,
churn, deaths, how much players list, how much they need) is an assumption in CONFIG.

What it reports at each horizon (1 h ... 1 y) and population (10 ... 5,000):
- gold minted by source and burned by sink (only the game's real faucets and sinks),
- gold held per active player and by players who left,
- items made by bucket, items destroyed (deaths, consumption), Legendary/Divine/Untiered counts,
- Market turnover and tax at baseline prices, and how much of what is listed finds a buyer,
- supply against demand by bucket (pressure > 1: scarce; < 1: oversupplied). Prices are never
  forced: the pressure says which way a free Market would move them.

Usage:
    python3 tools/econ-sim/day_zero_sim.py --units U.tsv --registry R.csv [--config c.json]
        [--out report.md] [--csv all.csv]
    python3 tools/econ-sim/day_zero_sim.py --test
"""
import argparse
import collections
import csv
import json
import math
import sys

CONFIG = {
    "populations": [10, 50, 100, 500, 1000, 5000],
    "horizons_h": [1, 5, 10, 24, 168, 720, 2160, 8760],
    # Play: launch day everyone plays up to `launch_h` hours; after that `daily_h` a day on
    # average (2 h on 4 days of 7 is 1.14 h; launch weeks run hotter).
    "launch_h": 4.0,
    "daily_h": 1.5,
    # Share of active players who leave a week (replaced by new players at 0 h and 0 gold).
    "weekly_churn": 0.12,
    # Danger reached by active hours (assumption; the session reports are the check).
    "danger_by_hours": {0: 1, 2: 2, 5: 4, 10: 6, 20: 8, 40: 10, 70: 12, 110: 14, 160: 16, 230: 18, 300: 20},
    # How an active hour is spent.
    "mix": {"realm": 0.55, "dungeon": 0.25, "mining": 0.10, "fishing": 0.05, "crafting": 0.05},
    "kph": {1: 600, 5: 750, 10: 900, 15: 1000, 20: 1000},
    "elites_h": 6,
    "clears_h": 9,  # organised four: measured clear time + 5 min between runs
    # Gathering (GATH-011 finite shared nodes): full rate up to this many miners/fishers in a
    # realm, then shared; a realm holds `realm_cap` players.
    "ore_h": [481, 443, 427, 398, 359, 314, 253],
    "fish_h": 819,
    "gatherers_per_realm_full": 25,
    "realm_cap": 200,
    # Gold the game mints for a player (docs/gold-generation-model.md, exact): daily missions
    # 16,000 + login calendar 16,667 + free pass 13,333 a day, claimed by this share. Dungeon
    # coins (Table B) and Gold Pouches come from the measured units. No monetization.
    "timegated_day": 46_000,
    "claim_share": 0.7,
    # Sinks: Market tax 2%; the shop sells potions (1,000), recall (25,000), keys at their price.
    "tax_pct": 2,
    "potions_h": 6,
    "potion_price": 1_000,
    "deaths_h": {1: 0.10, 10: 0.20, 20: 0.30},
    "softcore_share": 0.6,
    # Players list this share of what they do not wear (the rest is scrapped, fed or kept).
    "list_share": 0.6,
    # Demand: four worn pieces per player, replaced each time their tier rises (tier = danger/2),
    # plus a spare set per this many players (alts, sidegrades, set swaps).
    "worn": 4,
    "spare_per_player": 0.5,
    # Stat elixirs a player wants before maxing (8 stats; caps by class ~ 10-20).
    "elixir_want": 100,
    # A listing finds a buyer in a day with chance 1 - exp(-buyers / LIQ) (buyers: active players
    # at that tier band).
    "liquidity_k": 8,
    # Gold changes hands this many times a day at most (players spend what they hold, sellers
    # spend what they earn). Market spending in a step is capped by it: buyers cannot pay with
    # gold that does not exist, so a Market that wants more than that clears lower than the
    # guide (`price_level`).
    "velocity_day": 1.0,
}

BUCKETS = ["T0-2", "T3-5", "T6-7", "T8", "T9-10", "Legendary", "Divine", "Untiered", "egg C-R", "egg L-D",
           "elixir", "key", "potion", "material", "ore/bar", "fish/food", "other"]
GEAR = ["T0-2", "T3-5", "T6-7", "T8", "T9-10"]
RARITY = ["Common", "Uncommon", "Rare", "Legendary", "Divine"]


def interp(points, d, geometric=True):
    ks = sorted(points)
    if d <= ks[0]:
        return points[ks[0]]
    if d >= ks[-1]:
        return points[ks[-1]]
    for a, b in zip(ks, ks[1:]):
        if a <= d <= b:
            t = (d - a) / (b - a)
            if geometric and points[a] > 0 and points[b] > 0:
                return points[a] * (points[b] / points[a]) ** t
            return points[a] + (points[b] - points[a]) * t


def tier_of(label):
    if label.startswith("T") and label[1:].isdigit():
        return int(label[1:])
    return None


def bucket(cat, rarity, tier, key):
    t = tier_of(tier or "")
    if cat == "untiered" or cat == "set":
        return "Untiered"
    if cat == "gear":
        if rarity == 3:
            return "Legendary"
        if rarity == 4:
            return "Divine"
        if t is None:
            return "other"
        return GEAR[0] if t <= 2 else GEAR[1] if t <= 5 else GEAR[2] if t <= 7 else GEAR[3] if t == 8 else GEAR[4]
    if cat == "egg":
        return "egg L-D" if rarity >= 3 else "egg C-R"
    if cat in ("elixir", "key", "potion", "material"):
        return cat
    if cat == "resource":
        return "fish/food" if "fish" in key.lower() or key in FISH else "ore/bar"
    if cat == "food":
        return "fish/food"
    return "other"


FISH = {"Perch", "Catfish", "Trout", "Eel", "Salmon", "Pufferfish", "Swordfish", "Rift Koi"}
METALS = ["Copper Ore", "Iron Ore", "Silver Ore", "Gold Ore", "Cobalt Ore", "Crimsonite Ore", "Riftstone Ore"]


def load(units_path, registry_path, counts):
    price = {}
    with open(registry_path) as f:
        for r in csv.DictReader(f):
            rr = RARITY.index(r["rarity"]) if r["rarity"] in RARITY else 0
            price[(r["key"], rr)] = float(r["baseline"] or 0)
    # Per unit (kill, elite, clear) by (activity, danger): count and value by bucket, coins.
    per = collections.defaultdict(lambda: collections.defaultdict(lambda: [0.0, 0.0]))
    with open(units_path) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            act = "dungeon" if r["activity"].startswith("dungeon:") else r["activity"]
            d, q, rr = int(r["danger"]), int(r["qty"]), int(r["rarity"])
            if r["category"] == "coins":
                per[(act, d)]["gold"][0] += q
                continue
            b = bucket(r["category"], rr, r["tier"], r["key"])
            v = price.get((r["key"], rr), float(r["live_each"]))
            per[(act, d)][b][0] += q
            per[(act, d)][b][1] += q * v
    n_units = {}
    clears = collections.Counter()
    with open(units_path) as f:
        seen = set()
        for r in csv.DictReader(f, delimiter="\t"):
            seen.add((r["activity"], r["danger"]))
    for act, d in seen:
        a = "dungeon" if act.startswith("dungeon:") else act
        n = counts[{"realm": "trash", "elite": "elites", "dungeon": "clears", "abyss": "abyss", "event": "events"}[a]]
        if a == "dungeon":
            clears[(a, int(d))] += n
        else:
            n_units[(a, int(d))] = n
    n_units.update(clears)
    avg = {}
    for k, bs in per.items():
        n = n_units.get(k, 1)
        avg[k] = {b: (c / n, v / n) for b, (c, v) in bs.items()}
    return price, avg


class World:
    def __init__(self, c, price, avg):
        self.c, self.price, self.avg = c, price, avg
        self.dungeon_d = sorted({d for (a, d) in avg if a == "dungeon"})
        self.cache = {}

    def danger(self, h):
        return max(1, min(20, round(interp(self.c["danger_by_hours"], h, geometric=False))))

    def hour_yield(self, d, pop):
        """One active hour at danger d: {bucket: (count, value)}, gold minted, potions found."""
        key = (d, pop)
        if key in self.cache:
            return self.cache[key]
        c, out = self.c, collections.defaultdict(lambda: [0.0, 0.0])
        gold = 0.0

        def add(act, dd, n, share):
            nonlocal gold
            for b, (cnt, val) in self.avg.get((act, dd), {}).items():
                if b == "gold":
                    gold += cnt * n * share
                else:
                    out[b][0] += cnt * n * share
                    out[b][1] += val * n * share
        m = c["mix"]
        add("realm", d, interp(c["kph"], d), m["realm"])
        add("elite", d, c["elites_h"], m["realm"])
        dd = min(self.dungeon_d, key=lambda x: (abs(x - d), -x)) if self.dungeon_d else None
        if dd is not None:
            add("dungeon", dd, c["clears_h"], m["dungeon"])
        # Gathering: crowding in a realm (finite shared nodes, GATH-011).
        realms = max(1, math.ceil(pop / c["realm_cap"]))
        gatherers = pop * (m["mining"] + m["fishing"]) / realms
        crowd = min(1.0, c["gatherers_per_realm_full"] / max(gatherers, 1e-9))
        metal = min((d - 1) // 3, 6)
        ore = c["ore_h"][metal] * m["mining"] * crowd
        out["ore/bar"][0] += ore
        out["ore/bar"][1] += ore * self.price.get((METALS[metal], 0), 0)
        fish = c["fish_h"] * m["fishing"] * crowd
        # The fish a rod of the matching tier lands, by the baseline's fishing hour.
        n = min(metal + 2, 8)
        names = ["Perch", "Catfish", "Trout", "Eel", "Salmon", "Pufferfish", "Swordfish", "Rift Koi"]
        fv = sum((2 * (n - i) - 1) / n ** 2 * self.price.get((names[i], 0), 0) for i in range(n))
        out["fish/food"][0] += fish
        out["fish/food"][1] += fish * fv
        self.cache[key] = (out, gold)
        return out, gold


def steps_to(horizon):
    t, out = 0.0, []
    while t < horizon - 1e-9:
        dt = 1.0 if t < 24 else 6.0 if t < 168 else 24.0 if t < 2160 else 168.0
        dt = min(dt, horizon - t)
        out.append((t, dt))
        t += dt
    return out


def simulate(c, w, pop, horizons):
    """Cohorts of players: [count, active hours, gold, joined]. Returns rows at each horizon."""
    cohorts = [[float(pop), 0.0, 0.0]]
    dormant_gold = 0.0
    made = collections.defaultdict(lambda: [0.0, 0.0])
    listed = collections.defaultdict(lambda: [0.0, 0.0])
    want = collections.defaultdict(float)
    destroyed_value = 0.0
    mint = collections.Counter()
    burn = collections.Counter()
    turnover = 0.0
    sold_value = 0.0
    pool = 0.0          # gold held by active players
    price_level = 1.0   # what the last step's Market cleared at, as a share of the guide
    rows = []
    hz = sorted(horizons)
    for t, dt in steps_to(hz[-1]):
        # Hours played in this step: launch day up to launch_h, then daily_h a day.
        def played(age, dt):
            if age < 24:
                return max(0.0, min(age + dt, 24) - age) * c["launch_h"] / 24 + max(0.0, age + dt - 24) * c["daily_h"] / 24
            return dt * c["daily_h"] / 24
        joined = 0.0
        for co in cohorts:
            n, h = co[0], co[1]
            age = t - co[3] if len(co) > 3 else t
            ph = played(age, dt)
            d0, d1 = w.danger(h), w.danger(h + ph)
            y, gold = w.hour_yield(d1, pop)
            for b, (cnt, val) in y.items():
                made[b][0] += cnt * ph * n
                made[b][1] += val * ph * n
                if b in GEAR or b in ("Legendary", "Divine", "Untiered", "egg C-R", "egg L-D", "key", "elixir"):
                    listed[b][0] += cnt * ph * n * c["list_share"]
                    listed[b][1] += val * ph * n * c["list_share"]
            mint["dungeon coins + pouches"] += gold * ph * n
            tg = c["timegated_day"] * c["claim_share"] * dt / 24 * n
            mint["missions + calendar + free pass"] += tg
            pool += gold * ph * n + tg
            co[2] += gold * ph + c["timegated_day"] * c["claim_share"] * dt / 24
            # Potions: what the hour drops is used first; the rest comes from the shop.
            pot_found = y.get("potion", (0, 0))[0]
            buy = max(0.0, c["potions_h"] - pot_found) * ph * n
            spend = min(pool, buy * c["potion_price"])
            burn["shop potions"] += spend
            pool -= spend
            # Deaths: a softcore death loses the pack (~ the last 30 min of loot); permadeath all
            # of that plus the worn set.
            deaths = interp(c["deaths_h"], d1) * ph * n
            pack = sum(v for b, (_, v) in y.items()) * 0.5
            destroyed_value += deaths * pack
            # Demand: worn pieces each time the tier band rises, spares, elixirs.
            t0, t1 = (d0 + 1) // 2, (d1 + 1) // 2
            if t1 > t0 or h == 0:
                b = GEAR[0] if t1 <= 2 else GEAR[1] if t1 <= 5 else GEAR[2] if t1 <= 7 else GEAR[3] if t1 == 8 else GEAR[4]
                want[b] += n * c["worn"] * (1 + c["spare_per_player"]) * max(1, t1 - t0) / max(1, {"T0-2": 3, "T3-5": 3, "T6-7": 2, "T8": 1, "T9-10": 2}[b])
            if d1 >= 6:
                want["elixir"] += n * c["elixir_want"] * ph / 300
            co[1] = h + ph
            # Churn: a share leave; as many new players join with nothing.
            gone = n * c["weekly_churn"] * dt / 168
            if gone > 0 and age >= 24:
                co[0] -= gone
                left = min(pool, co[2] * gone / max(n, 1e-9))
                dormant_gold += left
                pool -= left
                joined += gone
        if joined > 0:
            cohorts.append([joined, 0.0, 0.0, t + dt])
        # Market at the end of the step: what is listed meets what is wanted, by bucket, at
        # the guide; then capped by the gold that can change hands (`velocity_day`).
        buyers = sum(co[0] for co in cohorts)
        deals = []
        for b in list(listed):
            cnt, val = listed[b]
            if cnt <= 0:
                continue
            liq = 1 - math.exp(-buyers / c["liquidity_k"] * dt / 24)
            demand = want[b] if b in want else cnt * 0.5  # jackpots, keys, eggs: half find a buyer
            deals.append((b, min(cnt * liq, demand), val / cnt))
        wanted = sum(q * e for _, q, e in deals)
        cap = pool * c["velocity_day"] * dt / 24
        price_level = min(1.0, cap / wanted) if wanted > 0 else price_level
        for b, q, each in deals:
            paid = q * each * price_level
            turnover += q
            sold_value += paid
            tax = paid * c["tax_pct"] / 100
            burn["Market tax 2%"] += tax
            pool -= tax
            listed[b][0] -= q
            listed[b][1] -= q * each
            if b in want:
                want[b] = max(0.0, want[b] - q)
        for hzn in hz:
            if abs(t + dt - hzn) < 1e-9:
                active = sum(co[0] for co in cohorts)
                minted = sum(mint.values())
                burned = sum(burn.values())
                rows.append({
                    "players": pop, "horizon_h": hzn, "active": round(active),
                    "minted": minted, "burned": burned, "net_gold": minted - burned,
                    "gold_per_active": pool / max(active, 1), "gold_active": pool, "price_level": price_level,
                    "dormant_gold": dormant_gold, **{f"mint {k}": v for k, v in mint.items()},
                    **{f"burn {k}": v for k, v in burn.items()},
                    "items_value_made": sum(v for _, v in made.values()), "destroyed_value": destroyed_value,
                    "market_sold_value": sold_value, "market_units": turnover,
                    **{f"made {b}": made[b][0] for b in BUCKETS if made[b][0]},
                    **{f"unsold {b}": listed[b][0] for b in BUCKETS if listed[b][0] > 0.5},
                    **{f"pressure {b}": (want[b] + 1e-9) / (listed[b][0] + want[b] * 0 + 1e-9) for b in GEAR},
                    "Legendary": made["Legendary"][0], "Divine": made["Divine"][0], "Untiered": made["Untiered"][0],
                    "Legendary/player": made["Legendary"][0] / max(active, 1), "Divine/player": made["Divine"][0] / max(active, 1),
                })
    return rows


def fmt(v):
    a = abs(v)
    if a >= 1e9:
        return f"{v / 1e9:.2f}B"
    if a >= 1e6:
        return f"{v / 1e6:.2f}M"
    if a >= 1e3:
        return f"{v / 1e3:.0f}K"
    if a >= 10:
        return f"{v:.0f}"
    return f"{v:.2f}"


def report(rows):
    out = ["# Fresh-economy simulation (MODELED)", "",
           "Day zero: every player starts at 0 gold. Measured hour yields (kernel harness) x baseline prices; play, progression, mix, churn and demand are assumptions (CONFIG). No monetization, no seasonal rewards.", "",
           "| players | horizon | gold minted | burned | gold/active player | items made (guide value) | destroyed | Market paid | Market price level | Legendary | Divine | Untiered | unsold ordinary gear |",
           "|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for r in rows:
        hz = r["horizon_h"]
        hl = f"{hz} h" if hz < 24 else f"{hz // 24} d" if hz < 8760 else "1 y"
        unsold = sum(r.get(f"unsold {b}", 0) for b in GEAR)
        out.append(f"| {r['players']} | {hl} | {fmt(r['minted'])} | {fmt(r['burned'])} | {fmt(r['gold_per_active'])} | {fmt(r['items_value_made'])} | {fmt(r['destroyed_value'])} | {fmt(r['market_sold_value'])} | {r['price_level']:.0%} | {r['Legendary']:.1f} | {r['Divine']:.2f} | {r['Untiered']:.2f} | {fmt(unsold)} |")
    return "\n".join(out) + "\n"


def self_test():
    c = dict(CONFIG)
    avg = {("realm", d): {"T0-2": (0.01, 10.0), "gold": (0.1, 0)} for d in range(1, 21)}
    avg.update({("elite", d): {"Legendary": (0.001, 1000.0)} for d in range(1, 21)})
    avg.update({("dungeon", 5): {"key": (0.1, 100.0), "gold": (5000, 0)}})
    w = World(c, {}, avg)
    assert w.danger(0) == 1 and w.danger(400) == 20
    assert steps_to(25)[-1] == (24.0, 1.0)
    rows = simulate(c, w, 100, [1, 24, 168])
    assert [r["horizon_h"] for r in rows] == [1, 24, 168]
    assert rows[-1]["minted"] > rows[0]["minted"] > 0
    # Launch day: 4 h played in 24.
    assert abs(sum(1 for _ in steps_to(24)) - 24) == 0
    print("ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--units")
    ap.add_argument("--registry")
    ap.add_argument("--counts", default='{"trash":20000,"elites":2000,"clears":150,"abyss":200,"events":2000}')
    ap.add_argument("--config")
    ap.add_argument("--out")
    ap.add_argument("--csv")
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return self_test()
    c = dict(CONFIG)
    if a.config:
        c.update(json.load(open(a.config)))
    counts = json.loads(a.counts) if a.counts.strip().startswith("{") else json.load(open(a.counts))
    price, avg = load(a.units, a.registry, counts)
    w = World(c, price, avg)
    rows = []
    for pop in c["populations"]:
        rows += simulate(c, w, pop, c["horizons_h"])
    text = report(rows)
    if a.out:
        open(a.out, "w").write(text)
    print(text)
    if a.csv:
        keys = sorted({k for r in rows for k in r}, key=lambda k: (k not in ("players", "horizon_h"), k))
        with open(a.csv, "w", newline="") as f:
            wr = csv.DictWriter(f, fieldnames=keys)
            wr.writeheader()
            wr.writerows(rows)


if __name__ == "__main__":
    sys.exit(main())
