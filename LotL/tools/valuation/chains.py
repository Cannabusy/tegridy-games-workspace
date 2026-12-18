#!/usr/bin/env python3
"""Production chains under a price table (ECON-BASE, Austin's day-zero directive section 2
point 6): what every conversion in the game costs and returns, and which ones make a loop.

    # 1. The conversions, from the game's own functions under deploy/server.args, and (to try
    #    the tool before a new table exists) every thing they mention at the live guide:
    LOTL_OUT=/tmp/day_zero_chains.tsv LOTL_PRICES_OUT=/tmp/day_zero_live_prices.csv \\
      cargo test --release -p lw-kernel --test day_zero_chains -- --ignored --nocapture

    # 2. Price them:
    python3 tools/valuation/chains.py --chains /tmp/day_zero_chains.tsv \\
      --prices /tmp/day_zero_live_prices.csv --out /tmp/chains.md --csv /tmp/chains.csv

    python3 tools/valuation/chains.py --test      # the detection proved on a tiny table

The price table is a CSV `key,rarity,value`: rarity 0-4 for gear and eggs, blank or 0 for
everything else; value is gold for one. `gold` is worth 1 unless the table says otherwise.

Flags on a conversion:
  LOOP        it is a step of a cycle of conversions that hands back more value than it takes:
              one piece goes round once (craft, then scrap; forge, then scrap), the cycle's own
              products cancel, and what it buys and what is left over are priced. The cycle
              is cut at its bars or Essence, so a craft that is merely worth more than it costs
              is FREE_VALUE, not a loop (see `Loop`). `LOOP!` when the cycle leaves more of
              something and less of nothing: it pays at any prices.
  FREE_VALUE  what comes out is worth over 1.5 times what goes in, and the station takes no
              time to speak of (`--free-hours`, a quarter of an hour).
  DEAD        what comes out is worth under half of what goes in: nobody does it for profit.
              Not necessarily wrong (scrap is meant to lose), so it is listed, not judged.
  SINK        nothing tradeable comes out (a station tier, a reroll, a pet level, bank slots).
  UNPRICED    a key is missing from the price table; the row has no margin.

Loops are found by graph search, twice over. First every simple cycle of up to `--max-cycle`
conversions that passes at most one hub (a thing over `--hub-degree` conversions consume:
bars, Essence, gold) is walked and priced exactly. Then a cheapest-way-to-make pass over all
conversions at once looks for anything that gets cheaper by being made from itself, which
finds cycles of any length through any number of hubs; each one it finds is priced the same
way.

Standard library only.
"""
import argparse
import csv
import io
import math
import re
import sys
from collections import defaultdict

GOLD = ("gold", 0)
EPS = 1e-9


# ---- Reading ----------------------------------------------------------------------------------

def parse_things(text):
    """`key:qty;key@rarity:qty` -> [((key, rarity), qty)]."""
    out = []
    for part in filter(None, (p.strip() for p in text.split(";"))):
        name, _, qty = part.rpartition(":")
        m = re.fullmatch(r"(.*)@([0-4])", name)
        thing = (m.group(1), int(m.group(2))) if m else (name, 0)
        out.append((thing, float(qty)))
    return out


def show(thing):
    return thing[0] if thing[1] == 0 else f"{thing[0]}@{thing[1]}"


class Conv:
    def __init__(self, idx, row):
        self.idx = idx
        self.op = row["op"]
        self.station = row.get("station", "")
        self.notes = row.get("notes", "") or ""
        self.hours = float(row.get("hours") or 0)
        self.ins = parse_things(row.get("inputs", "") or "")
        self.outs = []
        if (row.get("output_key") or "").strip():
            rarity = (row.get("output_rarity") or "").strip()
            self.outs.append(((row["output_key"].strip(), int(rarity) if rarity else 0), float(row.get("output_qty") or 1)))
        self.outs += parse_things(row.get("more_outputs", "") or "")
        self.raw = row

    def label(self):
        return f"{self.op}: {' + '.join(f'{q:g} {show(t)}' for t, q in self.ins) or 'nothing'} -> {' + '.join(f'{q:g} {show(t)}' for t, q in self.outs) or '(service)'}"


def read_chains(path):
    with open(path, newline="", encoding="utf-8") as f:
        return [Conv(i, row) for i, row in enumerate(csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE))]


def read_prices(path):
    prices = {}
    with open(path, newline="", encoding="utf-8-sig") as f:
        for row in csv.DictReader(f):
            key = (row.get("key") or "").strip()
            if not key or (row.get("value") or "").strip() == "":
                continue
            rarity = (row.get("rarity") or "").strip()
            prices[(key, int(rarity) if rarity else 0)] = float(row["value"])
    prices.setdefault(GOLD, 1.0)
    return prices


def shop_reprice(convs, prices):
    """`gold=2x_out` (town::shop_cost): the shop asks twice a piece's plain worth, rounded up to 100."""
    n = 0
    for c in convs:
        if "gold=2x_out" in c.notes and c.outs and c.outs[0][0] in prices:
            gold = math.ceil(2 * prices[c.outs[0][0]] / 100) * 100
            c.ins = [(t, gold if t == GOLD else q) for t, q in c.ins]
            n += 1
    return n


# ---- One conversion ------------------------------------------------------------------------------

def value(things, prices):
    """Total worth, or None if any is unpriced."""
    total = 0.0
    for t, q in things:
        if t not in prices:
            return None
        total += q * prices[t]
    return total


def assess(convs, prices, free_hours):
    for c in convs:
        c.missing = sorted({show(t) for t, _ in c.ins + c.outs if t not in prices})
        c.cost, c.worth = value(c.ins, prices), value(c.outs, prices)
        c.margin = None if c.cost is None or c.worth is None else c.worth - c.cost
        c.pct = None if c.margin is None or c.cost <= 0 else 100.0 * c.margin / c.cost
        c.flags = []
        if c.missing:
            c.flags.append("UNPRICED")
        if not c.outs:
            c.flags.append("SINK")
        elif c.margin is not None:
            if c.worth > 1.5 * c.cost and c.hours <= free_hours:
                c.flags.append("FREE_VALUE")
            if c.worth < 0.5 * c.cost:
                c.flags.append("DEAD")


# ---- Loops ---------------------------------------------------------------------------------------

class Loop:
    """A cycle of conversions: `steps` are (conversion, the thing it passes on to the next).

    A cycle is cut at one of its things: the first step runs once, each later step as often
    as the step before feeds it, and what the last step hands back of the cut thing is set
    against what the first took. Everything else the steps take or give is bought or sold at
    its price. Where it is cut matters: cut at the bars, a craft-and-scrap pair is one piece
    going round once and the gain reads in bars; cut at the piece, it is "scrap one piece and
    craft a twentieth of another", which pays whenever crafting alone is worth more than it
    costs. That is a profitable craft, not a loop. So a cycle is cut at its hubs (the stackable
    goods many conversions take: bars, Essence): it is a loop if some hub cut pays. A cycle
    with no hub on it is a loop only if every cut pays. A cut that leaves more of something and
    less of nothing pays at any prices."""

    def __init__(self, steps, convs, prices, hubs):
        n = len(steps)
        at_hubs = [(k + 1) % n for k, (_, t) in enumerate(steps) if t in hubs]
        cuts = [self.cut(steps[k:] + steps[:k], convs, prices) for k in (at_hubs or range(n))]
        good = [c for c in cuts if c["physical"] or (c["gain"] is not None and c["gain"] > EPS)]
        self.paying = bool(good) if at_hubs else len(good) == n
        # Shown: the best hub cut that pays; with no hub, the cut that pays least.
        pick = max(good, key=lambda c: c["gain"] or 0) if at_hubs and good else min(cuts, key=lambda c: c["gain"] if c["gain"] is not None else 0)
        self.__dict__.update(pick)
        self.physical = self.physical and self.paying
        self.key = frozenset(ci for ci, _ in steps)

    @staticmethod
    def cut(steps, convs, prices):
        scale, scales = 1.0, []
        for k, (ci, _) in enumerate(steps):
            if k:
                link = steps[k - 1][1]
                scale *= dict(convs[steps[k - 1][0]].outs)[link] / dict(convs[ci].ins)[link]
            scales.append(scale)
        # Runs of the smallest step are whole: a craft-and-scrap loop reads "per piece".
        low = min(scales)
        scales = [s / low for s in scales]
        net = defaultdict(float)
        for (ci, _), s in zip(steps, scales):
            for t, q in convs[ci].outs:
                net[t] += s * q
            for t, q in convs[ci].ins:
                net[t] -= s * q
        net = {t: q for t, q in net.items() if abs(q) > 1e-6}
        missing = sorted({show(t) for t in net if t not in prices})
        return {
            "steps": steps,
            "scales": scales,
            "net": net,
            # More of something and less of nothing.
            "physical": bool(net) and all(q > 0 for q in net.values()),
            "missing": missing,
            "gain": None if missing else sum(q * prices[t] for t, q in net.items()),
            "spent": None if missing else -sum(q * prices[t] for t, q in net.items() if q < 0),
        }

    def pays(self):
        return self.paying

    def text(self, convs):
        return " => ".join(f"{s:g}x [{convs[ci].label()}]" for (ci, _), s in zip(self.steps, self.scales))

    def net_text(self):
        return ", ".join(f"{q:+g} {show(t)}" for t, q in sorted(self.net.items(), key=lambda x: x[1])) or "nothing"


def graph(convs):
    consumers, producers = defaultdict(list), defaultdict(list)
    for c in convs:
        if not c.outs:
            continue
        for t in {t for t, _ in c.ins}:
            consumers[t].append(c.idx)
        for t in {t for t, _ in c.outs}:
            producers[t].append(c.idx)
    return consumers, producers


def walk_cycles(convs, hub_degree, max_cycle):
    """Every simple cycle of up to `max_cycle` conversions that passes at most one hub, each
    once: from its hub if it has one, else from its least thing."""
    consumers, producers = graph(convs)
    hubs = {t for t, cs in consumers.items() if len(cs) > hub_degree}
    order = {t: n for n, t in enumerate(sorted(set(consumers) | set(producers)))}
    found = []

    def search(start, allowed):
        # (thing reached, steps so far, things on the path, conversions on the path)
        stack = [(start, [], {start}, set())]
        while stack:
            at, steps, seen, used = stack.pop()
            for ci in consumers.get(at, ()):
                if ci in used:
                    continue
                for t in {t for t, _ in convs[ci].outs}:
                    if t == start:
                        found.append(steps + [(ci, t)])
                    elif t not in seen and allowed(t) and len(steps) + 1 < max_cycle and t in consumers:
                        stack.append((t, steps + [(ci, t)], seen | {t}, used | {ci}))

    for h in sorted(hubs, key=order.get):
        search(h, lambda t: t not in hubs)
    for s in sorted((t for t in consumers if t not in hubs), key=order.get):
        search(s, lambda t, s=s: t not in hubs and order[t] > order[s])
    return found, hubs


def cheapest(convs, prices, rounds=64):
    """The cheapest way to come by each thing: buy it at its price, or make it from things come
    by the cheapest way (other outputs of the same conversion sold at their price). With no
    loop this settles in as many rounds as the longest chain (about ten: smelt, bench, four
    forge steps, scrap); a thing whose own cheapest recipe leads back to itself is on a cycle,
    whatever its length and however many hubs it passes, and `find_loops` then prices that
    cycle as it does the walked ones. A loop that feeds itself drives its costs toward nothing
    and may not come to rest in `rounds`. Returns (cost, the conversion each is made by,
    settled)."""
    priced = [c for c in convs if c.outs and not c.missing]
    cost, made_by = dict(prices), {}
    settled = False
    for _ in range(rounds):
        changed = False
        for c in priced:
            spent = sum(q * cost[t] for t, q in c.ins)
            sold = sum(q * prices[t] for t, q in c.outs)
            for t, q in c.outs:
                # At best free: a thing that comes with others worth more than the inputs costs
                # nothing, not less (a negative cost would run away round a cycle that loses).
                each = max(0.0, (spent - (sold - q * prices[t])) / q)
                if each < cost[t] - 1e-9 * max(1.0, abs(cost[t])):
                    cost[t], made_by[t], changed = each, c.idx, True
        if not changed:
            settled = True
            break
    return cost, made_by, settled


def recipe_cycles(convs, made_by):
    """Cycles in the made-by graph: thing -> the made things its recipe takes."""
    cycles, state = [], {}
    for root in made_by:
        if root in state:
            continue
        path, stack = [], [(root, iter([t for t, _ in convs[made_by[root]].ins if t in made_by]))]
        state[root] = 1
        path.append(root)
        while stack:
            at, it = stack[-1]
            nxt = next(it, None)
            if nxt is None:
                state[at] = 2
                path.pop()
                stack.pop()
            elif state.get(nxt) == 1:
                # ring[k] takes ring[k + 1], and the last takes the first. Read backwards it is the
                # order things are made in: each one's maker passes it on to the maker before it.
                ring = path[path.index(nxt):]
                cycles.append([(made_by[t], t) for t in ring[::-1]])
            elif nxt not in state:
                state[nxt] = 1
                path.append(nxt)
                stack.append((nxt, iter([t for t, _ in convs[made_by[nxt]].ins if t in made_by])))
    return cycles


def normalise(steps, convs):
    """Rotate a cycle so each step's passed-on thing is an input of the next (and the last's of the first)."""
    for shift in range(len(steps)):
        s = steps[shift:] + steps[:shift]
        if all(s[k][1] in dict(convs[s[(k + 1) % len(s)][0]].ins) and s[k][1] in dict(convs[s[k][0]].outs) for k in range(len(s))):
            return s
    return None


def find_loops(convs, prices, hub_degree, max_cycle):
    cycles, hubs = walk_cycles(convs, hub_degree, max_cycle)
    loops, walked = {}, 0
    for steps in cycles:
        walked += 1
        lp = Loop(steps, convs, prices, hubs)
        if lp.pays() and (lp.key not in loops or (lp.gain or 0) > (loops[lp.key].gain or 0)):
            loops[lp.key] = lp
    cost, made_by, settled = cheapest(convs, prices)
    deep = []
    for steps in recipe_cycles(convs, made_by):
        steps = normalise(steps, convs)
        if steps is None:
            continue
        lp = Loop(steps, convs, prices, hubs)
        if lp.key in loops:
            continue
        if lp.pays():
            loops[lp.key] = lp
        else:
            deep.append(lp)
    for lp in loops.values():
        for ci in lp.key:
            flag = "LOOP!" if lp.physical else "LOOP"
            flags = convs[ci].flags
            if "LOOP!" not in flags:
                if "LOOP" in flags:
                    flags.remove("LOOP")
                flags.append(flag)
    return sorted(loops.values(), key=lambda l: -(l.gain if l.gain is not None else math.inf)), {"walked": walked, "hubs": hubs, "settled": settled, "fed": deep, "cost": cost, "made_by": made_by}


# ---- Writing ---------------------------------------------------------------------------------------

def gold(v):
    if v is None:
        return ""
    if not math.isfinite(v):
        return "no floor"
    a = abs(v)
    if a >= 1e9:
        return f"{v / 1e9:.2f}B"
    if a >= 1e6:
        return f"{v / 1e6:.2f}M"
    if a >= 1e4:
        return f"{v / 1e3:.0f}K"
    return f"{v:,.0f}"


def pct(v):
    return "" if v is None else f"{v:+,.0f}%"


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "|".join("---" for _ in head) + "|"]
    out += ["| " + " | ".join(str(x).replace("|", "/") for x in r) + " |" for r in rows]
    return "\n".join(out) + "\n"


def median(v):
    v = sorted(v)
    return None if not v else (v[len(v) // 2] if len(v) % 2 else (v[len(v) // 2 - 1] + v[len(v) // 2]) / 2)


def conv_row(c, n=1):
    out = " + ".join(f"{q:g} {show(t)}" for t, q in c.outs) or "(service)"
    ins = " + ".join(f"{q:g} {show(t)}" for t, q in c.ins)
    return [c.op, n, out, ins, gold(c.cost), gold(c.worth), gold(c.margin), pct(c.pct), " ".join(c.flags)]


CONV_HEAD = ["op", "rows alike", "output (first of them)", "inputs", "input cost", "output value", "margin", "margin %", "flags"]


def alike(cs):
    """Rows of one op with the same cost, worth and flags (the same recipe on designs priced
    alike) as one line: [(first of them, how many)], in the order given."""
    groups = {}
    for c in cs:
        groups.setdefault((c.op, round(c.cost or 0), round(c.worth or 0), tuple(c.flags)), []).append(c)
    return [(g[0], len(g)) for g in groups.values()]


def route(t, convs, made_by, most=7):
    """How the cheapest way makes `t`: its last step first, then the steps that make what that
    step takes, each step once (`scrap` named by the piece scrapped, the rest by what they make)."""
    seen, todo = [], [t]
    while todo:
        at = todo.pop(0)
        if at not in made_by:
            continue
        c = convs[made_by[at]]
        name = f"{c.op}({show(c.ins[0][0]) if c.op == 'scrap' and c.ins else show(c.outs[0][0])})"
        if name not in seen:
            seen.append(name)
            todo += [i for i, _ in c.ins]
    return " <= ".join(seen[:most]) + (f" <= ... ({len(seen) - most} more)" if len(seen) > most else "")


def report(convs, prices, loops, info, args, repriced):
    w = io.StringIO()
    w.write("# Production chains under a price table\n\n")
    w.write(f"Conversions: `{args.chains}` ({len(convs)} rows). Prices: `{args.prices}` ({len(prices)} things).")
    w.write(f" Shop gear repriced at twice the table ({repriced} rows).\n\n" if args.shop_reprice else " Shop gold is the game's own asking price today.\n\n")
    w.write("Margin = output value - input cost at the table's prices, for one run. The Market's 2% sale tax and the time to gather are not in it. Every row is in the CSV; the lists here fold rows of one op with the same cost, value and flags into one line.\n\n")

    w.write("## Conversions by op\n\n")
    by_op = defaultdict(list)
    for c in convs:
        by_op[c.op].append(c)
    flags = ["LOOP!", "LOOP", "FREE_VALUE", "DEAD", "SINK", "UNPRICED"]
    rows = []
    for op, cs in sorted(by_op.items()):
        pcts = [c.pct for c in cs if c.pct is not None and c.outs]
        rows.append([op, len(cs)] + [sum(f in c.flags for c in cs) or "" for f in flags] + [pct(min(pcts)) if pcts else "", pct(median(pcts)), pct(max(pcts)) if pcts else ""])
    w.write(table(["op", "rows"] + flags + ["margin % min", "median", "max"], rows))

    w.write("\n## Loops\n\n")
    w.write(f"{info['walked']:,} cycles of up to {args.max_cycle} conversions walked (hubs, over {args.hub_degree} consumers: {', '.join(sorted(show(h) for h in info['hubs'])) or 'none'}). ")
    w.write("The cheapest-way pass (all conversions at once, any cycle length, any number of hubs) ")
    if not info["settled"]:
        w.write("**had not come to rest when it was stopped: something keeps getting cheaper by being made from itself.**\n\n")
    elif info["fed"] or any(len(lp.key) > args.max_cycle or sum(t in info["hubs"] for _, t in lp.steps) > 1 for lp in loops):
        w.write("found recipes that lead back to themselves; each is priced below.\n\n")
    else:
        w.write("found no recipe that leads back to itself beyond the cycles walked.\n\n")
    if loops:
        w.write(f"**{len(loops)} loops that pay.** Gain is for the runs shown; `net` is everything the cycle takes (-) and leaves (+) once its own products cancel.\n\n")
        rows = [[n + 1, "any prices" if lp.physical else "at these prices", gold(lp.gain), gold(lp.spent), lp.text(convs), lp.net_text()] for n, lp in enumerate(loops[: args.loops])]
        w.write(table(["#", "pays", "gain", "spent", "steps", "net"], rows))
        if len(loops) > args.loops:
            w.write(f"\n{len(loops) - args.loops} more in the CSV (`loop` column).\n")
    else:
        w.write("**No loop pays at these prices.**\n")
    if info["fed"]:
        w.write(f"\n{len(info['fed'])} cycles are part of a cheapest way but do not pay cut at a hub: they ride on a step that is worth more than it costs by itself (FREE_VALUE), not on going round. First few:\n\n")
        w.write(table(["gain at table prices", "steps"], [[gold(lp.gain), lp.text(convs)] for lp in info["fed"][:3]]))

    def top(title, pick, key, note=""):
        cs = sorted((c for c in convs if pick(c)), key=key)
        w.write(f"\n## {title} ({len(cs)} rows)\n\n{note}")
        if cs:
            w.write(table(CONV_HEAD, [conv_row(c, n) for c, n in alike(cs)[: args.top]]))

    top("FREE_VALUE: output worth over 1.5x the inputs, largest margin first", lambda c: "FREE_VALUE" in c.flags, lambda c: -c.margin)
    top("DEAD: output worth under half the inputs, largest loss first", lambda c: "DEAD" in c.flags and c.op != "scrap", lambda c: c.margin, "Without scrap, which is meant to lose (next list).\n\n")
    top("Scrap: what it gives back against the piece's price, best first", lambda c: c.op == "scrap" and c.margin is not None, lambda c: -c.pct if c.pct is not None else 0, "A scrap worth more than the piece means the piece is priced under the bars and Essence in it.\n\n")
    top("Largest margins either way, without scrap", lambda c: c.margin is not None and c.outs and c.op != "scrap", lambda c: -abs(c.margin))

    w.write("\n## Sinks: what a service costs\n\n")
    rows = []
    for op, cs in sorted(by_op.items()):
        costs = [c.cost for c in cs if not c.outs and c.cost is not None]
        if costs:
            rows.append([op, len(costs), gold(min(costs)), gold(median(costs)), gold(max(costs)), gold(sum(costs))])
    w.write(table(["op", "rows", "least", "median", "most", "all of them once"], rows))

    # The cheapest way to come by a thing against its price: a chain of steps, not one.
    cost, made_by = info["cost"], info["made_by"]
    w.write("\n## The cheapest way to come by a thing\n\n")
    w.write("Buy it at its price, or make it from inputs come by the cheapest way: a whole chain (the shop, then scrap; smelt, then the bench), other outputs sold at their price. Where a hub is made for less than its price, that chain is a cheaper source of it than the price says.\n\n")
    w.write(table(["hub", "price", "cheapest", "how"], [[show(t), gold(prices.get(t)), gold(cost.get(t)), route(t, convs, made_by) or "buy it"] for t in sorted(info["hubs"])]))
    under = sorted(((prices[t] - cost[t], t) for t in made_by if math.isfinite(cost[t]) and cost[t] < args.made_under * prices[t]), reverse=True)
    groups = {}
    for _, t in under:
        groups.setdefault((round(prices[t]), round(cost[t]), convs[made_by[t]].op), []).append(t)
    w.write(f"\nThings made for under {args.made_under:.0%} of their price: {len(under)} (`--made-under`). Largest gap first, things priced and made alike on one line.\n\n")
    if under:
        w.write(table(["thing (first of them)", "alike", "price", "made for", "how"], [[show(ts[0]), len(ts), gold(prices[ts[0]]), gold(cost[ts[0]]), route(ts[0], convs, made_by)] for ts in list(groups.values())[: args.top]]))

    missing = defaultdict(int)
    for c in convs:
        for k in c.missing:
            missing[k] += 1
    w.write(f"\n## UNPRICED keys ({len(missing)})\n\n")
    if missing:
        w.write(table(["key", "rows that need it"], sorted(missing.items(), key=lambda x: -x[1])[:60]))
        if len(missing) > 60:
            w.write(f"\n{len(missing) - 60} more: see the CSV.\n")
    else:
        w.write("None.\n")
    return w.getvalue()


def write_csv(path, convs, loops):
    in_loop = defaultdict(list)
    for n, lp in enumerate(loops):
        for ci in lp.key:
            in_loop[ci].append(n + 1)
    with open(path, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["row", "op", "station", "output_key", "output_rarity", "output_qty", "more_outputs", "inputs", "hours", "input_cost", "output_value", "margin", "margin_pct", "flags", "loop", "unpriced", "notes"])
        num = lambda v: "" if v is None else f"{v:.2f}".rstrip("0").rstrip(".")
        for c in convs:
            r = c.raw
            w.writerow([c.idx + 1, c.op, c.station, r.get("output_key", ""), r.get("output_rarity", ""), r.get("output_qty", ""), r.get("more_outputs", ""), ";".join(f"{show(t)}:{q:g}" for t, q in c.ins), r.get("hours", ""), num(c.cost), num(c.worth), num(c.margin), num(c.pct), " ".join(c.flags), " ".join(map(str, in_loop.get(c.idx, []))), " ".join(c.missing), c.notes])


# ---- The self-test -----------------------------------------------------------------------------------

def self_test():
    def build(rows):
        head = ["op", "station", "output_key", "output_rarity", "output_qty", "inputs", "hours", "notes", "more_outputs"]
        return [Conv(i, dict(zip(head, r))) for i, r in enumerate(rows)]

    prices = {GOLD: 1.0, ("ore", 0): 10.0, ("bar", 0): 25.0, ("essence", 0): 40.0, ("sword", 0): 2_000.0, ("sword", 1): 5_000.0, ("axe", 0): 600.0, ("pick", 0): 200.0, ("herb", 0): 5.0, ("potion", 0): 100.0, ("x", 0): 1.0, ("y", 0): 2.0, ("a", 0): 5.0, ("b", 0): 5.0}
    rows = [
        # Honest: a profitable craft and a scrap that loses are not a loop.
        ["smelt", "Forge", "bar", "", "1", "ore:2", "0", "", ""],
        ["bench", "Bench", "sword", "0", "1", "bar:40;essence:10", "0", "", ""],
        ["scrap", "Forge", "bar", "", "2", "sword@0:1", "0", "", "essence:1"],
        # The obvious pair: an axe scraps for more bars than it takes.
        ["bench", "Bench", "axe", "0", "1", "bar:20", "0", "", ""],
        ["scrap", "Forge", "bar", "", "22", "axe@0:1", "0", "", ""],
        # Four steps, priced: forge the sword up, scrap it for ore worth more than the forging.
        ["forge", "Forge", "sword", "1", "1", "sword@0:1;essence:5", "0", "", ""],
        ["scrap", "Forge", "ore", "", "300", "sword@1:1", "0", "", ""],
        # Flags.
        ["brew", "Alchemy", "potion", "", "1", "herb:2", "0", "", ""],
        ["brew_slow", "Alchemy", "potion", "", "1", "herb:2", "5", "", ""],
        ["pet_level", "Pet Sitter", "", "", "0", "gold:500", "0", "", ""],
        ["cook", "Alchemy", "stew", "", "1", "fish:2", "0", "", ""],
        # More things made of bars, so bars are a hub (over two consumers).
        ["tool", "Bench", "pick", "", "1", "bar:5", "0", "", ""],
    ]
    convs = build(rows)
    assess(convs, prices, 0.25)
    cycles, hubs = walk_cycles(convs, hub_degree=2, max_cycle=8)
    assert hubs == {("bar", 0)}, hubs
    # (0, 1, 2, 5, 6) is the long way round: the scrapped sword's Essence pays for part of a forging.
    assert {tuple(sorted(ci for ci, _ in c)) for c in cycles} == {(0, 1, 5, 6), (0, 1, 2, 5, 6), (1, 2), (3, 4)}, "the walk finds every cycle"
    loops, info = find_loops(convs, prices, hub_degree=2, max_cycle=8)
    flags = [set(c.flags) for c in convs]
    keys = {tuple(sorted(lp.key)) for lp in loops}
    assert (3, 4) in keys, f"the craft-and-scrap pair is a loop: {keys}"
    axe = next(lp for lp in loops if tuple(sorted(lp.key)) == (3, 4))
    assert axe.physical and abs(axe.gain - 2 * 25.0) < 1e-6 and axe.net == {("bar", 0): 2.0}, (axe.gain, axe.net)
    # 40 bars -> sword -> sword@1 -> 300 ore -> 150 bars: 110 bars ahead for 15 Essence bought on the way.
    long = next((lp for lp in loops if tuple(sorted(lp.key)) == (0, 1, 5, 6)), None)
    assert long is not None, f"the four-step loop through bench, forge, scrap and smelt: {keys}"
    assert not long.physical and abs(long.gain - (110 * 25.0 - 15 * 40.0)) < 1e-6, (long.gain, long.net)
    assert len(loops) == 2 and "LOOP" not in flags[2] and "LOOP!" not in flags[2], "a profitable craft and a losing scrap are no loop"
    assert "LOOP!" in flags[3] and "LOOP!" in flags[4] and all("LOOP" in flags[k] for k in (0, 1, 5, 6))
    assert "FREE_VALUE" in flags[7] and "FREE_VALUE" not in flags[8], "free value needs no station time"
    assert "DEAD" in flags[2] and "DEAD" not in flags[1]
    assert flags[9] == {"SINK"} and "UNPRICED" in flags[10] and convs[10].margin is None
    assert abs(convs[1].margin - (2000 - 40 * 25 - 10 * 40)) < 1e-6 and abs(convs[1].pct - 100 * 600 / 1400) < 1e-6
    # One piece round once pays even where the piece is priced far over what it takes to make:
    # 10 bars -> a hook -> 5 bars and a pearl worth 6 bars. Cut at the bars (a hub) it is a loop.
    p2 = {GOLD: 1.0, ("bar", 0): 1.0, ("hook", 0): 20.0, ("pearl", 0): 6.0, ("pick", 0): 9.0, ("rod", 0): 9.0}
    hook = [["bench", "B", "hook", "0", "1", "bar:10", "0", "", ""], ["scrap", "F", "bar", "", "5", "hook@0:1", "0", "", "pearl:1"], ["tool", "B", "pick", "", "1", "bar:9", "0", "", ""], ["tool", "B", "rod", "", "1", "bar:9", "0", "", ""]]
    c2 = build(hook)
    assess(c2, p2, 0.25)
    l2, _ = find_loops(c2, p2, hub_degree=2, max_cycle=8)
    assert len(l2) == 1 and not l2[0].physical and abs(l2[0].gain - 1.0) < 1e-6 and l2[0].net == {("bar", 0): -5.0, ("pearl", 0): 1.0}, [(l.gain, l.net) for l in l2]
    # A forge step worth far more than it costs and a scrap that loses are no loop, though cut at
    # the piece ("scrap one, forge five more from its bars and five bought plain hooks") the
    # cycle shows a gain: that gain is the forging's own margin, five times over.
    p2.update({("hook", 0): 50.0, ("hook", 1): 200.0})
    forge = [["forge", "F", "hook", "1", "1", "hook@0:1;bar:2", "0", "", ""], ["scrap", "F", "bar", "", "10", "hook@1:1", "0", "", ""]] + hook[2:]
    c2 = build(forge)
    assess(c2, p2, 0.25)
    at_piece = Loop.cut([(1, ("bar", 0)), (0, ("hook", 1))], c2, p2)
    assert abs(at_piece["gain"] - (4 * 200.0 - 5 * 50.0)) < 1e-6, "the cut at the piece does show a gain"
    assert Loop.cut([(0, ("hook", 1)), (1, ("bar", 0))], c2, p2)["gain"] < 0, "one piece round once loses"
    l2, _ = find_loops(c2, p2, hub_degree=2, max_cycle=8)
    assert not l2 and "FREE_VALUE" in c2[0].flags and "DEAD" in c2[1].flags, "so it is FREE_VALUE and DEAD, not a loop"
    # With nothing a hub, a cycle is a loop only if every cut pays.
    l2, _ = find_loops(c2, p2, hub_degree=24, max_cycle=8)
    assert not l2, "the cut at the bars loses"

    # A loop through two hubs, which the walk leaves to the cheapest-way pass: 10 x -> a -> 6 y,
    # 10 y -> b -> 20 x, so 10 x come back as 12. No single step shows it.
    rows = [
        ["make_a", "S", "a", "", "1", "x:10", "0", "", ""],
        ["break_a", "S", "y", "", "6", "a:1", "0", "", ""],
        ["make_b", "S", "b", "", "1", "y:10", "0", "", ""],
        ["break_b", "S", "x", "", "20", "b:1", "0", "", ""],
    ]
    convs = build(rows)
    assess(convs, prices, 0.25)
    walked, hubs = walk_cycles(convs, hub_degree=0, max_cycle=8)
    assert hubs == {("x", 0), ("y", 0), ("a", 0), ("b", 0)} and not walked, "with every thing a hub the walk finds nothing"
    loops, info = find_loops(convs, prices, hub_degree=0, max_cycle=8)
    assert len(loops) == 1 and loops[0].key == frozenset({0, 1, 2, 3}) and loops[0].physical, "the cheapest-way pass finds the two-hub loop"
    assert all("LOOP!" in c.flags for c in convs)
    # The same four steps with b breaking into 10 x, not 20 (10 x -> 6 y -> 0.6 b -> 6 x), are no loop.
    rows[3][4] = "10"
    convs = build(rows)
    assess(convs, prices, 0.25)
    loops, info = find_loops(convs, prices, hub_degree=0, max_cycle=8)
    assert not loops and info["settled"], "a cycle that loses is not flagged"

    # `gold=2x_out`: the shop follows the table.
    convs = build([["shop_buy", "Shop", "axe", "0", "1", "gold:999999", "0", "gold=2x_out", ""]])
    assert shop_reprice(convs, prices) == 1 and convs[0].ins == [(GOLD, 1200)]
    assert parse_things("Plan: Dead Star:1;sword@3:2") == [(("Plan: Dead Star", 0), 1.0), (("sword", 3), 2.0)]
    print("chains.py self-test: ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--chains", default="/tmp/day_zero_chains.tsv", help="the conversions (day_zero_chains test output)")
    ap.add_argument("--prices", help="price table CSV: key,rarity,value")
    ap.add_argument("--out", help="write the markdown report here (default: stdout)")
    ap.add_argument("--csv", help="write every conversion with cost, value, margin and flags here")
    ap.add_argument("--top", type=int, default=15, help="rows in each top list")
    ap.add_argument("--loops", type=int, default=25, help="loops listed in the report (all are in the CSV)")
    ap.add_argument("--max-cycle", type=int, default=8, help="longest cycle the walk follows")
    ap.add_argument("--hub-degree", type=int, default=24, help="a thing more conversions than this consume is a hub")
    ap.add_argument("--free-hours", type=float, default=0.25, help="station hours under which a big margin is FREE_VALUE")
    ap.add_argument("--made-under", type=float, default=0.5, help="list things the chains make for under this share of their price")
    ap.add_argument("--shop-reprice", action="store_true", help="shop gear costs twice the table's price (rows noted gold=2x_out), as town::shop_cost does when items.json sets a value")
    ap.add_argument("--test", action="store_true", help="prove the detection on a tiny synthetic table")
    args = ap.parse_args()
    if args.test:
        return self_test()
    if not args.prices:
        ap.error("--prices is needed (or --test)")
    convs, prices = read_chains(args.chains), read_prices(args.prices)
    repriced = shop_reprice(convs, prices) if args.shop_reprice else 0
    assess(convs, prices, args.free_hours)
    loops, info = find_loops(convs, prices, args.hub_degree, args.max_cycle)
    text = report(convs, prices, loops, info, args, repriced)
    if args.out:
        with open(args.out, "w", encoding="utf-8") as f:
            f.write(text)
    else:
        sys.stdout.write(text)
    if args.csv:
        write_csv(args.csv, convs, loops)
    print(f"{len(convs)} conversions, {len(loops)} loops that pay, {sum('FREE_VALUE' in c.flags for c in convs)} FREE_VALUE, {sum('DEAD' in c.flags for c in convs)} DEAD, {sum('SINK' in c.flags for c in convs)} SINK, {sum('UNPRICED' in c.flags for c in convs)} UNPRICED", file=sys.stderr)


if __name__ == "__main__":
    main()
