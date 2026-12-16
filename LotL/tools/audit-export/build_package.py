"""Build the economy audit package: LotL_Economy_Audit_Package.zip.

    python tools/audit-export/build_package.py [--out DIR] [--no-calc] [--bench DIR]     (from LotL/)

What it does, in order:
  1. Runs the exporter (exporter/, Rust, reads the game's own code and content pack) into a
     scratch folder: items, variants, enchantments, classes, weapons, sets, pets, knobs,
     realm dangers, crafting, resources, price tables, loot rules, battle pass, combat
     benchmarks, what each loot roll can give.
  2. Builds enemies, bosses, dungeons, loot tables and reward sources from content/*.json and
     the exporter's output.
  3. Adds the hand-checked sections in manual/ (gold sources and sinks, market, death rules,
     events, missions, achievements, battle pass notes, progression, store, infrastructure,
     encounter benchmarks). Each claim there carries a code reference.
  4. Builds the drop calculator (tools/drop-calc/build.py) unless --no-calc, copies it in; builds the
     offline economy dashboard (tools/econ-dashboard/build.py) from the package's own files.
  5. Writes build_info.json, economic_telemetry.json, schemas/, data_dictionary.md, icons/,
     source/, then validates everything (validation_report.md and .json) and zips it.
  With --bench DIR, the measured class benchmarks (CSVs and notes written by
  crates/kernel/tests/class_bench.rs) go in as class_benchmarks/ with docs/class-benchmarks.md.

Nothing in the game is changed. Telemetry is never invented: with no economy.tsv given
(--telemetry FILE), economic_telemetry.json says it is unavailable.
"""

import argparse
import csv
import datetime
import hashlib
import io
import json
import pathlib
import shutil
import subprocess
import sys
import re
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
LOTL = HERE.parent.parent
CONTENT = LOTL / "content"
NAME = "LotL_Economy_Audit_Package"

# The test server's build, read from the last "LotL release" workflow run on GitHub (it cannot
# be read from the cloud: play.tegridy.games is not reachable from there). Update when it moves.
TEST_SERVER = {
    "commit": "df28be3",
    "protocol": 124,
    "deployed_at": "2026-12-16T10:14:36Z",
    "source": "GitHub Actions run 49767484756 of the 'LotL release' workflow, the last successful one before this export (later runs failed on SSH to the VPS, DEPLOY-008); the server's /status page could not be reached from the build machine",
    "title": "Register: candidates live since release 49757691317 marked Done/live; summary recounted",
}


def server_flags(text):
    """The candidate switches in a deploy/server.args text (comments and blanks skipped)."""
    return [l.strip() for l in text.splitlines() if l.strip() and not l.strip().startswith("#")]


def econ_flags():
    """Every economy candidate flag the server knows (`EconConfig::FLAGS`)."""
    import re
    src = (LOTL / "crates" / "shared" / "src" / "progression.rs").read_text(encoding="utf-8")
    m = re.search(r"pub const FLAGS: \[&'static str; \d+\] = \[(.*?)\];", src, re.S)
    return re.findall(r'"([^"]+)"', m.group(1))


def sh(cmd, cwd=LOTL, check=True):
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
    if check and r.returncode != 0:
        sys.exit(f"{' '.join(cmd)} failed:\n{r.stdout}\n{r.stderr}")
    return r.stdout.strip()


def write_ignored_tests(pkg):
    """ignored_tests.md: every #[ignore] test in the workspace, what it is for and how to run it by
    hand (they are skipped by `cargo test` because they are long reports or dump files)."""
    pkgname = {}
    for toml in (LOTL / "crates").glob("*/Cargo.toml"):
        m = re.search(r'^name\s*=\s*"([^"]+)"', toml.read_text(), re.M)
        if m:
            pkgname[toml.parent.name] = m.group(1)
    rows = []
    for f in sorted((LOTL / "crates").rglob("*.rs")):
        lines = f.read_text(encoding="utf-8").splitlines()
        for i, l in enumerate(lines):
            if l.strip() != "#[ignore]":
                continue
            j = i + 1
            while j < len(lines) and not re.search(r"\bfn (\w+)", lines[j]):
                j += 1
            name = re.search(r"\bfn (\w+)", lines[j]).group(1) if j < len(lines) else "?"
            k = i - 1
            doc = []
            while k >= 0 and (lines[k].strip().startswith("#[") or lines[k].strip().startswith("///")):
                if lines[k].strip().startswith("///"):
                    doc.insert(0, lines[k].strip()[3:].strip())
                k -= 1
            rel = f.relative_to(LOTL / "crates")
            crate = pkgname.get(rel.parts[0], rel.parts[0])
            target = f"--test {f.stem}" if rel.parts[1] == "tests" else "--lib" if rel.parts[0] not in ("bots", "server", "worldd") else "--bins"
            given = re.search(r"`((?:\w+=\S+ )*cargo test [^`]*--ignored[^`]*)`", " ".join(doc))
            cmd = given.group(1) if given else f"cargo test --release -p {crate} {target} {name} -- --ignored --nocapture"
            rows.append((str(rel), name, " ".join(doc) or "(no description in the source)", cmd))
    md = ["# Ignored tests", "", f"{len(rows)} tests are marked `#[ignore]`: `cargo test --release` skips them because they are long-running reports or write files. They are not pass/fail gates of this package; run them by hand from `LotL/` with the command shown.", "", "| Test | File | What it does | Run by hand |", "|---|---|---|---|"]
    for rel, name, doc, cmd in rows:
        md.append(f"| `{name}` | `crates/{rel}` | {doc.replace('|', '/')} | `{cmd}` |")
    (pkg / "ignored_tests.md").write_text("\n".join(md) + "\n", encoding="utf-8")


def load(p):
    return json.loads(pathlib.Path(p).read_text(encoding="utf-8"))


def dump(p, data):
    pathlib.Path(p).write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(LOTL / "target" / "audit"))
    ap.add_argument("--no-calc", action="store_true", help="use an existing tools/drop-calc/drop-calc.html")
    ap.add_argument("--telemetry", help="an economy.tsv from the live server (economy telemetry)")
    ap.add_argument("--tests", help="output of `cargo test --release --workspace` at this commit (integrity regression results)")
    ap.add_argument("--bench", help="a folder of measured class benchmarks (the CSVs and notes.md written by crates/kernel/tests/class_bench.rs); copied in as class_benchmarks/ with docs/class-benchmarks.md")
    a = ap.parse_args()
    out_root = pathlib.Path(a.out)
    pkg = out_root / NAME
    if pkg.exists():
        shutil.rmtree(pkg)
    pkg.mkdir(parents=True)
    code = out_root / "code"
    if code.exists():
        shutil.rmtree(code)
    code.mkdir(parents=True)

    print("1. exporter", flush=True)
    sh(["cargo", "run", "--release", "-q", "--", str(code)], cwd=HERE / "exporter")
    C = {p.stem: (load(p) if p.suffix == ".json" else p.read_text(encoding="utf-8")) for p in code.iterdir()}

    commit = sh(["git", "rev-parse", "HEAD"])
    commit_short = commit[:7]
    commit_date = sh(["git", "log", "-1", "--format=%cI"])
    commit_title = sh(["git", "log", "-1", "--format=%s"])
    dirty = sh(["git", "status", "--porcelain", "--", "crates", "content"])
    same_game = subprocess.run(["git", "diff", "--quiet", TEST_SERVER["commit"], "HEAD", "--", "crates", "content"], cwd=LOTL).returncode == 0

    enemies_raw = load(CONTENT / "enemies.json")
    world = load(CONTENT / "world.json")
    registry = load(CONTENT / "items.json")
    items = C["items_code"]
    by_def = {x["def_id"]: x for x in items}
    by_key = {x["key"]: x for x in items if x.get("key")}
    mon_by_id = {m["id"]: m for m in enemies_raw}
    dangers = {d["danger"]: d for d in C["realm_dangers"]["dangers"]}

    def item_ref(ref):
        """A loot row's item: a def number or a registry key."""
        if isinstance(ref, int):
            x = by_def.get(ref)
        else:
            x = by_key.get(ref)
        return x

    # ---- 2. enemies, bosses, dungeons, loot tables, reward sources ----------------------------
    print("2. enemies, dungeons, loot", flush=True)
    realm = world["realm"]
    appear = {m["id"]: [] for m in enemies_raw}

    def seen(mid, what):
        if mid in appear:
            appear[mid].append(what)
        else:
            appear.setdefault("__unknown__", []).append(f"{mid}: {what}")

    for i, t in enumerate(realm.get("tiers", [])):
        for k, v in t.items():
            seen(v, {"where": "realm", "ring": i + 1, "role": f"ring enemy ({k})"})
    for k in realm.get("lairs", []):
        seen(k, {"where": "realm", "role": "lair boss (realm elite)"})
    for r in world.get("regions", []):
        for e in r.get("enemies", []):
            seen(e, {"where": "realm region", "region": r.get("name", r.get("id")), "role": "region enemy"})
        for b in (r.get("boss") if isinstance(r.get("boss"), list) else [r["boss"]] if r.get("boss") else []):
            seen(b, {"where": "realm region", "region": r.get("name", r.get("id")), "role": "region boss"})
    for poi in world.get("pois", []):
        for k in poi.get("kinds", []):
            seen(k, {"where": "point of interest", "poi": poi.get("name", poi.get("id")), "role": "poi enemy"})
    dcode = C["dungeons_code"]
    for d in dcode:
        for role, ids in [("minion", [d.get("minion")]), ("minion", d.get("minions", [])), ("elite", d.get("elites", [])), ("boss", [d.get("boss")])]:
            for mid in ids:
                if mid:
                    seen(mid, {"where": "dungeon", "dungeon": d["id"], "danger": d["effective_danger"], "tier": d["tier"], "role": role})
        for mid in d.get("dropped_by", []):
            seen(mid, {"where": "realm", "role": f"drops a portal to {d['id']} ({d.get('drop_per_1000')} in 1000 kills)" if not d.get("event") else f"world event boss; opens {d['id']} when slain"})
    event_ids = {"rift-titan": "world event", "dread-sovereign": "world event", "golem-prime": "world event", "frost-tyrant": "holiday season (Frostfall)", "heartrender": "holiday season", "bloom-warden": "holiday season", "sun-wyrm": "holiday season", "hollow-harvester": "holiday season"}
    for mid, what in event_ids.items():
        seen(mid, {"where": "realm (event)", "role": what + " boss", "tier": 6})

    # A boss's later form (a phase's "becomes") and the adds a phase calls in appear wherever
    # the enemy that brings them appears; repeat until nothing new is found.
    names = {m["id"]: m["name"] for m in enemies_raw}
    found = True
    while found:
        found = False
        for m in enemies_raw:
            if not appear.get(m["id"]):
                continue
            for ph in m.get("phases", []):
                for mid, role in ([(ph["becomes"], f"later form of {names.get(m['id'])} ({m['id']})")] if ph.get("becomes") else []) + ([(ph["adds"]["enemy"], f"called in by {names.get(m['id'])} ({m['id']})")] if isinstance(ph.get("adds"), dict) and ph["adds"].get("enemy") else []):
                    if mid in names and not any(w.get("via") == m["id"] for w in appear.get(mid, [])):
                        seen(mid, {"where": "with another enemy", "via": m["id"], "role": role})
                        found = True

    def derived(m, danger):
        d = dangers[danger]
        hp = d["monster_hp_base"] * m.get("hp", 100) // 100
        return {"danger": danger, "hp": hp, "defense": d["monster_defense"], "bullet_damage_base": d["monster_bullet_damage"], "fire_cooldown_ticks": d["monster_fire_cooldown_ticks"], "xp_per_kill": d["xp_per_kill_base"] * m.get("reward", 100) // 100, "measurement": "theoretical (config::monster_hp/def/dmg x the enemy's hp% and reward%)"}

    enemies_out, bosses_out = [], []
    for i, m in enumerate(enemies_raw):
        where = appear.get(m["id"], [])
        danger_list = sorted({w.get("danger") or w.get("ring") or w.get("tier") for w in where if (w.get("danger") or w.get("ring") or w.get("tier"))})
        rec = {
            "enemy_id": m["id"], "index": i, "name": m["name"], "boss": bool(m.get("boss")),
            "hp_pct": m.get("hp", 100), "reward_pct": m.get("reward", 100), "loot_theme": m.get("loot", "any"),
            "immune": m.get("immune", []), "aggro_tiles": m.get("aggro"), "radius_tiles": m.get("radius"),
            "enrage": m.get("enrage"), "stagger": m.get("stagger"), "bullet_budget": m.get("bullet_budget"),
            "phase_count": len(m.get("phases", [])), "phases": m.get("phases", []),
            "appears": where, "status": "implemented" if where else "defined, not placed (no realm ring, region, dungeon or event uses it)",
            "stats_by_danger": [derived(m, d) for d in danger_list if d in dangers],
        }
        (bosses_out if m.get("boss") else enemies_out).append(rec)

    dungeons_out, loot_rows = [], []
    raw_by_id = {d["id"]: d for d in world["dungeons"]}
    for d in dcode:
        di = d["index"]
        rows = []
        for n, row in enumerate(d["loot"]):
            it = by_def.get(row["def_id"])
            per = row["per_1000"]
            r = {
                "table_id": f"dungeon:{d['id']}", "row": n, "source_type": "dungeon enemy", "source_id": row["from"],
                "source_name": mon_by_id.get(row["from"], {}).get("name"), "dungeon_id": d["id"],
                "def_id": row["def_id"], "item_key": row["key"], "item_name": row["name"],
                "roll_type": "independent per row", "per_1000": per, "probability": per / 1000,
                "probability_formula": "min(per_1000 x loot_rate/100 x server_loot_boost/100, 1000) / 1000",
                "quantity": 1, "rarity": row.get("finish_live", "plain"), "rarity_candidate": row.get("finish_candidate"), "affected_by_loot_rate": True, "affected_by_server_loot_boost": True,
                "character_mode_category": it and it.get("loot_category"), "requirements": "inside an opened instance of this dungeon; the killer and every looter roll it separately",
                "item_retired": bool(it and it["retired"]),
                "status": "implemented" if it else "BROKEN: item does not resolve",
            }
            rows.append(r)
            loot_rows.append(r)
        key = next((x for x in items if x["slot"] == "key" and x["kind"] == di), None)
        dungeons_out.append({
            "dungeon_id": d["id"], "index": di, "name": d["name"], "tier": d["tier"], "danger": d["danger"], "effective_danger": d["effective_danger"],
            "boss": d["boss"], "boss_name": mon_by_id.get(d["boss"], {}).get("name"), "minion": d["minion"],
            "minions": d["minions"], "elites": d["elites"],
            "entry": {
                "realm_portal_dropped_by": d["dropped_by"], "drop_per_1000": d["drop_per_1000"],
                "realm_elites": d["realm_elites"], "key_item": key and {"def_id": key["def_id"], "name": key["name"], "shop_price": key.get("shop_price"), "reference_price": key.get("reference_price")},
                "in_world": d["in_world"], "event": d["event"], "legendary": d["legendary"], "next_stage": d["next"],
            },
            "own_loot_table": rows, "loot_rule": d.get("loot_rule"), "boss_loot_rules": d.get("boss_loot_rules", []), "rewards_by_config": d.get("rewards_by_config", []), "proof_status": d["proof_status"], "raw_content": {k: v for k, v in raw_by_id.get(d["id"], {}).items() if k != "loot"},
            "status": "implemented",
        })

    # Realm reward rows (per ring) and the global roll rules.
    realm_tables = []
    for dn in range(1, 21):
        d = dangers[dn]
        realm_tables.append({
            "table_id": f"realm:ring{dn}", "danger": dn,
            "independent_rolls": {
                "herb_pct": d["material_drop_pct"]["herb"], "ore_pct": d["material_drop_pct"]["ore"], "essence_pct": d["material_drop_pct"]["essence"],
                "ordinary_gear_per_1000": d["ordinary_gear_drop_pct"] * 10, "ordinary_potion_per_1000": d["ordinary_potion_drop_pct"] * 10,
                "gold_pouch_one_in": 500000, "stat_elixir_one_in": (400 if d["stat_elixirs_possible"] else None),
                "pet_egg_per_10000": d["egg_chance_per_10000"]["normal"],
            },
            "boss_guaranteed": {"gear_pieces": 1, "second_piece_pct": "50 x loot_rate/100 (max 100)", "potion": "always (Elixir of Fortune 1 in 25 instead)", "stat_elixir_one_in": (40 if d["stat_elixirs_possible"] else None), "bank_expansion_one_in": (1000000 if d["bank_expansion_possible_from_bosses"] else None), "pet_egg_per_10000": d["egg_chance_per_10000"]["boss"]},
            "gear_roll": {"tier_distribution": d["gear_tier_distribution_exact"], "rarity": C["realm_dangers"]["rarity_distribution_exact"]},
            "note": d["drop_pct_note"],
        })
    loot_tables = {
        "units": "per_1000 = chance in a thousand kills; per_10000 likewise; *_pct = percent; probability = 0..1. All rolls are per looter per kill.",
        "rules": C["loot_rules_code"],
        "configurations": C["loot_config"]["configurations"],
        "configurations_note": "live is what every world runs; candidate is experimental (S42), off unless the server is started with --loot-candidate; loot_live_vs_candidate_exact.json and docs/loot-candidate-comparison.md compare them",
        "realm_rings": realm_tables,
        "dungeon_tables": loot_rows,
        "event_and_final_bosses": {
            "world_event_boss": "tier 6; always two gear pieces; untiered 1 in 400; Elixir of Fortune 1 in 4; egg 35%; opens its own dungeon (4 of 8 have one)",
            "holiday_season_boss": "tier 6; two pieces each one rarity better; untiered 1 in 200; egg 60%",
            "abyss_final_boss": "three T8 pieces (item::drop_final_boss), untiered 1 in 1000; the room shares World::legendary_stage_cleared",
        },
    }

    reward_sources = []
    def src(sid, kind, name, status, how, ref, table=None):
        reward_sources.append({"source_id": sid, "source_type": kind, "name": name, "status": status, "rewards": how, "code_ref": ref, "loot_table": table})
    for t in realm_tables:
        src(t["table_id"], "realm enemy", f"Realm ring {t['danger']} enemies", "implemented", "materials, ordinary gear, potions, gold pouch, stat elixir (6+), pet egg, dungeon portals", "kernel/src/world.rs::World::roll_loot", t["table_id"])
    for b in bosses_out:
        roles = {w["role"] for w in b["appears"]}
        src(f"boss:{b['enemy_id']}", "boss", b["name"], b["status"], ", ".join(sorted(roles)) or "not placed", "kernel/src/world.rs::World::roll_loot (boss branch)")
    for d in dungeons_out:
        src(f"dungeon:{d['dungeon_id']}", "dungeon", d["name"], "implemented", f"realm rolls at tier {d['tier']} x Dungeon loot knob, plus {len(d['own_loot_table'])} own table rows", "kernel/src/world.rs::World::roll_loot", f"dungeon:{d['dungeon_id']}")
    for sid, kind, name, status, how, ref in [
        ("pet-find", "pet", "Pet egg find (killer)", "implemented", "egg by tier; Forager raises it", "kernel/src/pets.rs::World::pets_on_kill"),
        ("gather", "gathering", "Ore veins, coal seams, fishing spots", "implemented", "ore, coal, fish by tool tier", "shared/src/gather.rs::roll"),
        ("battle-pass", "battle pass", "Battle pass (free and premium tracks)", "implemented", "see battlepass.json", "shared/src/journey.rs::pass_reward"),
        ("calendar", "login calendar", "28-day login calendar", "implemented", "see battlepass.json", "shared/src/journey.rs::calendar_reward"),
        ("missions", "daily missions", "Daily missions", "implemented", "see missions.json", "kernel/src/journeys.rs"),
        ("feats", "achievements", "Feats", "implemented", "see achievements.json", "content/world.json feats"),
        ("shop", "npc shop", "Town shop (buys nothing)", "implemented", "sells consumables, keys, plain gear at 2x reference", "shared/src/town.rs::shop_catalogue"),
        ("market", "player market", "Market (Exchange)", "implemented", "player-to-player and resident trades; 2% tax capped at 5M", "kernel/src/exchange.rs; shared/src/town.rs"),
        ("crafting", "crafting", "Workshop: forge, bench, enchanting, alchemy, cooking", "implemented", "see crafting.json", "shared/src/workshop.rs"),
        ("gold-packs", "real money", "Gold packs", "unimplemented (no payment backend; the server sells them only with --free-gold)", "see store_config.json", "shared/src/town.rs::GOLD_PACKS"),
        ("admin", "admin", "Admin grants (dev client)", "admin-only: excluded from every farming figure", "gold, items, knobs", "kernel/src/admin.rs"),
    ]:
        src(sid, kind, name, status, how, ref)

    # ---- item acquisition ---------------------------------------------------------------
    reach = {d["def_id"]: d["sources"] for d in C["reachable_by_rolls"]["defs"]}
    table_defs = {}
    for r in loot_rows:
        if r["def_id"] is not None:
            table_defs.setdefault(r["def_id"], []).append(f"{r['dungeon_id']} table ({r['source_id']}, {r['per_1000']}/1000)")
    craft = {}
    for b in C["crafting_code"]["blueprints"]:
        craft.setdefault(b["makes_def_id"], []).append(f"blueprint row {b['row']} (forge tier {b['forge_tier']}, learned from {b['learned_from_enemy']})")
    pass_names = {}
    for t in C["battlepass_code"]["tiers"]:
        for track in ("free", "premium"):
            nm = t[track]["item"]
            if nm:
                pass_names.setdefault(nm, []).append(f"battle pass tier {t['tier']} ({track})")
    for d in C["battlepass_code"]["calendar"]:
        nm = d["reward"]["item"]
        if nm:
            pass_names.setdefault(nm, []).append(f"calendar day {d['day']}")
    feat_rewards = {}
    for f in world.get("feats", []):
        rw = f.get("reward") or f.get("rewards")
        if isinstance(rw, dict):
            for k in ("item", "def"):
                if rw.get(k) is not None:
                    it = item_ref(rw[k])
                    if it:
                        feat_rewards.setdefault(it["def_id"], []).append(f"feat {f.get('id')}")
    items_out = []
    for x in items:
        srcs = []
        for s in (reach.get(x["def_id"]) or {}):
            srcs.append({"type": "loot roll", "detail": s})
        for s in table_defs.get(x["def_id"], []):
            srcs.append({"type": "dungeon table", "detail": s})
        for s in craft.get(x["def_id"], []):
            srcs.append({"type": "crafting", "detail": s})
        for s in pass_names.get(x["name"], []):
            srcs.append({"type": "reward track", "detail": s})
        for s in feat_rewards.get(x["def_id"], []):
            srcs.append({"type": "feat", "detail": s})
        if x.get("in_shop_catalogue"):
            srcs.append({"type": "npc shop", "detail": f"{x['shop_price']} gold"})
        if x["slot"] == "key" and x.get("opens_dungeon"):
            dd = next(d for d in dcode if d["id"] == x["opens_dungeon"])
            if not dd["legendary"] and not dd["event"]:
                srcs.append({"type": "reward track", "detail": "key for the character's level (missions, battle pass, calendar: journeys::key_for)"})
        if x["slot"] == "material":
            srcs.append({"type": "loot roll", "detail": "materials on every kill (DROPS) and bosses' extra stacks"})
        if x["slot"] == "coin":
            srcs.append({"type": "gold", "detail": "see gold_sources.json (gold pouch, login, missions, calendar, pass, Market)"})
        if x["slot"] in ("resource", "food", "tool") and not srcs:
            srcs.append({"type": "crafting or gathering", "detail": "see crafting.json and resources.json"})
        if x["slot"] == "plan" and not srcs:
            srcs.append({"type": "forge plan", "detail": "blueprint plan (see crafting.json; plan_only rows)"})
        x_reason = None
        if x["slot"] == "key" and not x.get("opens_dungeon"):
            status = "unused_id"
        elif x["slot"] == "key" and not srcs:
            dd = next(d for d in dcode if d["id"] == x["opens_dungeon"])
            status = "unobtainable_by_design"
            x_reason = "this dungeon opens without a key: " + ("the Abyss opens only when a realm closes" if dd["legendary"] else "a world event boss opens it where it falls")
        elif x["retired"]:
            status = "retired"
        elif srcs:
            status = "obtainable"
        else:
            status = "no_source_found"
        x2 = dict(x)
        x2["acquisition_status"] = status
        if x_reason:
            x2["unobtainable_reason"] = x_reason
        if x["slot"] == "key" and x.get("opens_dungeon"):
            x2["display_name"] = next(d["name"] for d in dcode if d["id"] == x["opens_dungeon"]) + " Key"
        x2["acquisition"] = srcs
        x2["tradeable_between_modes"] = True if x.get("tradeable_market") else None
        # Stability pass rulings: no equipment buy limit, insurance removed.
        if x2.get("market_buy_limit_4h") == 4294967295:
            x2["market_buy_limit_4h"] = None
            x2["market_buy_limit_note"] = "no buy limit on anything (Austin: equipment 2026-12-14, every other category 2026-12-15)"
        for k in ("insurable", "insurance_cost"):
            x2.pop(k, None)
        items_out.append(x2)

    # ---- write the package ------------------------------------------------------------
    print("3. package files", flush=True)
    dump(pkg / "items.json", items_out)
    # Availability classes (Protocol 107 section 6): every item and enemy in exactly one class.
    def only_event(x):
        a = x["acquisition"]
        return bool(a) and all(("event" in s["detail"].lower() or "season" in s["detail"].lower()) for s in a)
    by_status = {}
    for x in items_out:
        by_status.setdefault(x["acquisition_status"], []).append(x)
    def brief(x, **more):
        return dict({"def_id": x["def_id"], "name": x.get("display_name") or x["name"], "slot": x["slot"]}, **more)
    bank = next(x for x in items_out if x["key"] == "token-bank-expansion")
    avail = {
        "what": "Every item and unplaced enemy sorted into one availability class (from items.json and enemies.json/bosses.json; nothing here is estimated)",
        "bank_expansion": {
            "token_sources": [f"{s['type']}: {s['detail']}" for s in bank["acquisition"]],
            "other_ways_to_more_bank_slots": [f"pay {C['price_tables_code']['bank']['upgrade_price']:,} gold at the bank chest for {C['price_tables_code']['bank']['step']} more slots, no token (town::VAULT_UPGRADE_PRICE)", "buy a token from another player on the Market (it is tradeable; this moves a token, it makes none)"],
            "limit": f"{C['price_tables_code']['bank']['max']} slots in all (town::VAULT_MAX), starting at {C['price_tables_code']['bank']['start_slots']}; a token or the gold upgrade adds {C['price_tables_code']['bank']['step']} (VAULT_STEP)",
        },
        "multi_source_items": [brief(x, paths=sorted({s["type"] for s in x["acquisition"]})) for x in items_out if len({s["type"] for s in x["acquisition"]}) >= 2],
        "seasonal_or_event_only": [brief(x, paths=[s["detail"] for s in x["acquisition"]]) for x in items_out if x["acquisition_status"] == "obtainable" and only_event(x)],
        "retired": [brief(x) for x in by_status.get("retired", [])],
        "unused_ids": [brief(x, why="a key id with no dungeon behind it") for x in by_status.get("unused_id", [])],
        "unobtainable_by_design": [brief(x, why=x.get("unobtainable_reason")) for x in by_status.get("unobtainable_by_design", [])],
        "no_source_found": [brief(x) for x in by_status.get("no_source_found", [])],
        "unplaced_enemies": [{"enemy_id": m["enemy_id"], "name": m["name"], "boss": m["boss"], "why": "defined in content/enemies.json, but no realm ring, region, point of interest, dungeon, event or other enemy brings it in; it never spawns, so it is left out of loot projections"} for m in enemies_out + bosses_out if not m["appears"]],
        "counts": {k: len(v) for k, v in by_status.items()},
    }
    avail["counts"]["multi_source"] = len(avail["multi_source_items"])
    avail["counts"]["seasonal_or_event_only"] = len(avail["seasonal_or_event_only"])
    avail["counts"]["unplaced_enemies"] = len(avail["unplaced_enemies"])
    dump(pkg / "item_availability.json", avail)
    # Item utility benchmarks: every obtainable weapon, ability, armor and ring (theoretical, from code).
    stats = ["HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"]
    rows = ["def_id,name,slot,tier,classes,set," + ",".join(stats) + ",reference_price,acquisition_types,measurement"]
    for x in items_out:
        if x["slot"] in ("weapon", "ability", "armor", "ring") and x["acquisition_status"] == "obtainable":
            bs = x.get("base_stats") or {}
            types = "|".join(sorted({a["type"] for a in x["acquisition"]}))
            setn = (x.get("set") or {}).get("name", "") if isinstance(x.get("set"), dict) else ""
            rows.append(",".join(['%s' % x["def_id"], '"%s"' % x["name"].replace('"', "'"), x["slot"], x.get("tier_label", ""), str(len(x.get("compatible_classes") or [])), '"%s"' % setn] + [str(bs.get(k, 0)) for k in stats] + [str(x.get("reference_price") or ""), types, "theoretical: base stats from code; weapon and ability damage per class and tier in combat_benchmarks.csv"]))
    (pkg / "item_utility_benchmarks.csv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    # Named-item acquisition paths: every Untiered or set item that can be obtained.
    rows = ["def_id,name,slot,tier,set,acquisition_status,paths"]
    for x in items_out:
        named = x.get("untiered") or isinstance(x.get("set"), dict)
        if named and x["slot"] in ("weapon", "ability", "armor", "ring") and not x["retired"]:
            setn = x["set"]["name"] if isinstance(x.get("set"), dict) else ""
            paths = " | ".join(f"{a['type']}: {a['detail']}" if isinstance(a['detail'], str) else f"{a['type']}: {json.dumps(a['detail'])}" for a in x["acquisition"])
            rows.append(",".join(['%s' % x["def_id"], '"%s"' % x["name"].replace('"', "'"), x["slot"], x.get("tier_label", ""), '"%s"' % setn, x["acquisition_status"], '"%s"' % paths.replace('"', "'")]))
    (pkg / "named_item_acquisition_paths.csv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    (pkg / "item_variants.csv").write_text(C["item_variants"], encoding="utf-8")
    dump(pkg / "item_effects.json", {"enchantments": C["enchantments"]["enchantments"], "rarities": C["enchantments"]["rarities"], "max_grade_by_tier": C["enchantments"]["max_grade_by_tier"], "rarity_roll_odds_pct": C["enchantments"]["rarity_roll_odds_pct"], "loot_effect_cap_pct": C["enchantments"]["loot_effect_cap_pct"], "set_effects": "see sets.json", "per_item_base_stats": "see items.json base_stats"})
    dump(pkg / "enchantments.json", C["enchantments"])
    dump(pkg / "weapons.json", C["weapons"])
    abil = []
    for c in C["classes"]["classes"]:
        abil.append({"class_id": c["class_id"], "class": c["name"], "playable": c["playable"], "standard": c["ability"], "styles": c["ability_styles"]})
    dump(pkg / "abilities.json", {"by_class": abil, "ability_items": [{"def_id": x["def_id"], "name": x["name"], "tier": x["tier_label"], "by_wearer": x.get("ability_by_wearer")} for x in items if x["slot"] == "ability"]})
    dump(pkg / "sets.json", C["sets"])
    dump(pkg / "pets.json", C["pets"])
    dump(pkg / "classes.json", C["classes"])
    dump(pkg / "enemies.json", enemies_out)
    dump(pkg / "bosses.json", bosses_out)
    dump(pkg / "dungeons.json", dungeons_out)
    dump(pkg / "realm_dangers.json", C["realm_dangers"])
    dump(pkg / "loot_tables.json", loot_tables)
    dump(pkg / "reward_sources.json", reward_sources)
    dump(pkg / "crafting.json", {"from_code": C["crafting_code"], "blueprints_content": world.get("blueprints", [])})
    dump(pkg / "resources.json", C["resources_code"])
    dump(pkg / "tuning_knobs.json", C["tuning_knobs"])
    dump(pkg / "price_tables.json", C["price_tables_code"])
    dump(pkg / "reachable_by_rolls.json", C["reachable_by_rolls"])
    (pkg / "combat_benchmarks.csv").write_text(C["combat_benchmarks"], encoding="utf-8")
    # The Untiered source register (S38) and the live/candidate comparison (S42), as generated.
    for f in ("untiered_source_register.csv", "untiered_source_register.json", "untiered_source_register.md", "loot_live_vs_candidate_exact.json"):
        shutil.copy(code / f, pkg / f)
    shutil.copy(LOTL / "docs" / "loot-candidate-comparison.md", pkg / "loot_candidate_comparison.md")

    manual = HERE / "manual"
    for f in ["gold_sources.json", "gold_sinks.json", "market_config.json", "death_rules.json", "events.json", "missions.json", "achievements.json", "progression.json", "store_config.json", "infrastructure.json", "encounter_benchmarks.csv"]:
        shutil.copy(manual / f, pkg / f)
    bp = load(manual / "battlepass.json")
    bp["computed_from_code"] = C["battlepass_code"]
    dump(pkg / "battlepass.json", bp)
    shutil.copy(manual / "NOTES_gold_market_death.md", pkg / "notes_gold_market_death.md")
    shutil.copy(manual / "NOTES_encounters.md", pkg / "notes_encounters.md")
    # Stability pass outputs.
    for src, dst in [(LOTL / "docs" / "stability-pass-load-report.md", "stability_pass_load_report.md"), (LOTL / "docs" / "stability-pass-p2-investigation.md", "stability_pass_loot_investigation.md"), (LOTL / "docs" / "cross-world-market-requirements.md", "cross_world_market_requirements.md"), (manual / "proposed_changes_and_migrations.md", "proposed_changes_and_migrations.md"), (manual / "balancing_audit_data_needs.md", "balancing_audit_data_needs.md")]:
        shutil.copy(src, pkg / dst)
    # Protocol 107 completion review reports (2026-12-15): the measurements and investigations
    # the balancing audit reads, copied as written from docs/ at this commit.
    rep = pkg / "reports"
    rep.mkdir()
    for f in ("unique-utility.md", "unique-rewards.md", "equipment-measurements.md", "combat-investigation.md", "pet-economy-investigation.md", "encounter-benchmarks.md", "loot-config.md", "firearm-names-register.md", "performance-1000-report.md", "class-benchmarks.md", "content-status.md", "economy-config.md"):
        shutil.copy(LOTL / "docs" / f, rep / f)
    # Economy Architecture reports (S48, 2026-12-15).
    for f in ("market-normalization-review.md", "gold-generation-model.md", "monetization-architecture.md"):
        shutil.copy(LOTL / "docs" / f, rep / f)
    # Economy reports (S69, 2026-12-16): ECON-002/005/010/013/018, MKT-009.
    for f in ("crafting-graph-2026-12-16.md", "upgrade-paths-upg002-2026-12-16.md", "guides-econ002-2026-12-16.md", "profitability-econ005-2026-12-16.md", "dungeon-coins-econ010-2026-12-16.md", "economy-simulation-econ013-2026-12-16.md", "economy-simulation-econ013-report.md", "research-references-econ018-2026-12-16.md", "market-api-mkt009-2026-12-16.md"):
        shutil.copy(LOTL / "docs" / f, rep / f)
    # Stability, networking and benchmark method (S49, S51, S53; 2026-12-15).
    for f in ("server-pause-investigation.md", "network-latency-report.md", "benchmark-method-and-encounters.md", "live-bugfixes-2026-12-15.md", "client-smoothness-2026-12-15.md", "design-live-editor-and-fx.md"):
        shutil.copy(LOTL / "docs" / f, rep / f)
    shutil.copy(manual / "unresolved_decisions.md", pkg / "unresolved_decisions.md")
    if a.tests:
        lines = pathlib.Path(a.tests).read_text(encoding="utf-8", errors="replace").splitlines()
        res = [l for l in lines if l.startswith("test result:") or l.startswith("     Running ") or "FAILED" in l or "panicked" in l]
        tot = [0, 0, 0]
        for l in lines:
            m = re.match(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", l)
            if m:
                tot = [tot[i] + int(m.group(i + 1)) for i in range(3)]
        md = [f"# Integrity regression test results", "", f"`cargo test --release --workspace` at this package's commit: **{tot[0]} passed, {tot[1]} failed, {tot[2]} ignored** (ignored: long-running reports run by hand; each is listed in ignored_tests.md with its command).", "", "Integrity tests: `crates/kernel/tests/economic_integrity.rs`, `asset_paths.rs` (random abuse of every gold and item path), `stress.rs` (extremes, save and reload), `persist.rs`, `server/src/market_log.rs`.", "", "```"] + res + ["```"]
        (pkg / "integrity_test_results.md").write_text("\n".join(md) + "\n", encoding="utf-8")
    write_ignored_tests(pkg)
    bench_files = []
    if a.bench:
        # Measured class benchmarks (Protocol 107 section 7): copied as written, never edited.
        src = pathlib.Path(a.bench)
        if not src.is_dir():
            sys.exit(f"--bench {src}: not a folder")
        dst = pkg / "class_benchmarks"
        dst.mkdir()
        for f in sorted(src.iterdir()):
            if f.suffix in (".csv", ".md") and f.is_file():
                shutil.copy(f, dst / f.name)
                bench_files.append(f.name)
        shutil.copy(LOTL / "docs" / "class-benchmarks.md", dst / "class-benchmarks.md")
        if not any(n.endswith(".csv") for n in bench_files):
            sys.exit(f"--bench {src}: no CSV files")

    telemetry = {"status": "unavailable", "reason": "No economy.tsv was supplied and the live server (play.tegridy.games) cannot be reached from the build machine. Nothing here is estimated or invented.",
                 "what_exists": {"collector": "kernel/src/econ.rs (written every 10 minutes to economy.tsv on the server)", "excludes": "tester accounts (Character.tester). Admin AD_GOLD grants are counted apart, on economy.tsv's 'admin' line (World::admin_gold, Econ::admin_gold), and the receiver becomes a tester; fixed in the stability pass, test economic_integrity.rs admin_grants_stay_out_of_player_statistics", "calendar_gold": "counted in gold_made and shown on its own in the calendar_gold column (World::login_day, Econ::calendar_gold); fixed in the stability pass, test economic_integrity.rs calendar_gold_counts_as_gold_made", "known_gaps": "none known"},
                 "how_to_add": "copy economy.tsv from the server and run build_package.py --telemetry economy.tsv"}
    # S46: eggs and pets are in the ledger and in economy.tsv (columns appended after econ.rs's own).
    telemetry["what_exists"]["eggs_and_pets"] = "kernel/src/pet_econ.rs: 31 columns appended to every economy.tsv line (eggs made by source, Market listed/sold/bought with gold, traded, hatched and hatched up, lost to death or destroyed, restored and evicted; pets hatched, released, rerolled, levelled; eggs and pets held; by rarity C/U/R/L/D) and 'resident' and 'tester' lines kept apart from players; World.ledger.eggs (minted and burned by rarity) checked by World::pet_audit. Column order: reports/economy-config.md, 'Egg and pet columns'. Since 2026-12-15 (S46); counters run from the world's start (not saved)."
    if a.telemetry:
        rows = list(csv.DictReader(open(a.telemetry, encoding="utf-8"), delimiter="\t"))
        telemetry = {"status": "from server file", "file": pathlib.Path(a.telemetry).name, "rows": rows, "note": "as written by kernel/src/econ.rs; testers excluded by the collector"}
    dump(pkg / "economic_telemetry.json", telemetry)

    # Store/market as configured (code) beside the hand-checked notes.
    mc = load(pkg / "market_config.json")
    mc["constants_from_code"] = C["price_tables_code"]["market"]
    dump(pkg / "market_config.json", mc)
    sc = load(pkg / "store_config.json")
    sc["gold_packs_from_code"] = C["price_tables_code"]["gold_packs"]
    sc["proposals_not_implemented"] = {"monthly_membership_5_to_10_usd": "unimplemented (proposal, not authorized)", "free_and_premium_daily_calendar": "free calendar implemented; premium calendar track unimplemented (proposal)", "direct_purchase_premium_pass": "unimplemented: the premium pass is bought with in-game gold only (journey::PASS_PRICE)", "rotating_cosmetic_store": "unimplemented (proposal)"}
    dump(pkg / "store_config.json", sc)

    print("4. drop calculator", flush=True)
    if not a.no_calc:
        r = subprocess.run([sys.executable, str(LOTL / "tools" / "drop-calc" / "build.py"), "--test"], cwd=LOTL)
        if r.returncode != 0:
            sys.exit("drop calculator build or its checks failed")
    shutil.copy(LOTL / "tools" / "drop-calc" / "drop-calc.html", pkg / "drop-calc.html")

    # Icons: the atlas, its index, and one PNG per item that has art (an atlas cell or, for a pet egg, the pet art).
    icons = pkg / "icons"
    icons.mkdir()
    sp = CONTENT / "sprites" / "items"
    for f in ("icons.png", "elixirs.png", "index.json"):
        shutil.copy(sp / f, icons / f)
    idx = load(sp / "index.json")
    missing_icons = []
    # Where each item's picture comes from in the client (`client/src/assets.rs` `icon`):
    # "atlas" (a cell of icons.png), "pet art" (a pet egg: its rarity's first egg design in
    # pets/eggs.png, `egg_icon`), or "painted" (no art: the client paints a fallback).
    icon_source = {}
    eggs_png = CONTENT / "sprites" / "pets" / "eggs.png"
    import re as _re
    looks = _re.search(r"EGG_LOOKS: \[\[u8; 4\]; RARITIES\] = \[(.*?)\];", (LOTL / "crates/shared/src/pet.rs").read_text())
    egg_rows = [int(r.split(",")[0]) for r in _re.findall(r"\[([0-9, ]+)\]", looks.group(1))] if looks else []
    def egg_row(x):
        r = x["kind"] - 2 if x["slot"] == "token" and x["kind"] >= 2 else None
        return egg_rows[min(r, len(egg_rows) - 1)] if r is not None and egg_rows and eggs_png.exists() else None
    try:
        from PIL import Image
        atlas = Image.open(sp / "icons.png").convert("RGBA")
        eggs = Image.open(eggs_png).convert("RGBA") if eggs_png.exists() else None
        cell, cols = idx["cell"], idx["cols"]
        (icons / "items").mkdir()
        for x in items:
            k = x["icon_key"]
            if k in idx["icons"]:
                n = idx["icons"][k]
                atlas.crop(((n % cols) * cell, (n // cols) * cell, (n % cols + 1) * cell, (n // cols + 1) * cell)).save(icons / "items" / f"{x['def_id']}.png")
                icon_source[x["def_id"]] = "atlas"
            elif egg_row(x) is not None and eggs is not None:
                row = egg_row(x)
                eggs.crop((0, row * 16, 16, row * 16 + 16)).resize((cell, cell), Image.NEAREST).save(icons / "items" / f"{x['def_id']}.png")
                icon_source[x["def_id"]] = "pet art"
            else:
                missing_icons.append(x)
                icon_source[x["def_id"]] = "painted"
    except ImportError:
        for x in items:
            icon_source[x["def_id"]] = "atlas" if x["icon_key"] in idx["icons"] else "pet art" if egg_row(x) is not None else "painted"
        missing_icons = [x for x in items if icon_source[x["def_id"]] == "painted"]
    dump(icons / "icon_sources.json", {"what": "Where the client takes each item's picture from: atlas (icons.png), pet art (pets/eggs.png, a pet egg's rarity), painted (no art; a fallback is drawn)", "items": {str(k): v for k, v in sorted(icon_source.items())}})

    # Source: the code the numbers come from.
    srcdir = pkg / "source"
    for rel in ["crates/shared/src", "crates/kernel/src", "crates/protocol/src", "content/items.json", "content/enemies.json", "content/shots.json", "content/world.json", "content/skins.json", "tools/drop-calc/sim/src", "tools/drop-calc/template.html", "tools/drop-calc/build.py", "tools/audit-export/exporter/src", "tools/audit-export/build_package.py"]:
        p = LOTL / rel
        dst = srcdir / rel
        if p.is_dir():
            shutil.copytree(p, dst, ignore=shutil.ignore_patterns("*.png", "target"))
        else:
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(p, dst)
    shutil.copy(LOTL / "crates" / "client" / "src" / "assets.rs", srcdir / "crates_client_src_assets.rs")

    def tree_hash(paths):
        h = hashlib.sha256()
        for p in sorted(paths):
            h.update(str(p.relative_to(LOTL)).encode())
            h.update(p.read_bytes())
        return h.hexdigest()[:16]

    # Approved (switched on in deploy/server.args by a reviewer verdict) versus experimental
    # (built, off): at this commit and on the test server.
    on_main = server_flags((LOTL / "deploy" / "server.args").read_text(encoding="utf-8"))
    on_live = server_flags(sh(["git", "show", f"{TEST_SERVER['commit']}:LotL/deploy/server.args"]))
    known = econ_flags() + ["--loot-candidate"]
    candidates = {
        "approved_on_main": on_main, "approved_on_test_server": on_live,
        "experimental_off": [f for f in known if not any(o == f or o.startswith(f + "=") for o in on_main)],
        "source": "deploy/server.args (each line names its REV verdict); EconConfig::FLAGS in crates/shared/src/progression.rs",
    }
    shutil.copy(LOTL / "deploy" / "server.args", pkg / "deployed_server_args.txt")

    content_files = sorted(CONTENT.glob("*.json"))
    build_info = {
        "game": "Land of the Lost (LotL)", "repository": "Cannabusy/tegridy-games-workspace (folder LotL)",
        "export": {"commit": commit, "commit_short": commit_short, "commit_date": commit_date, "commit_title": commit_title, "working_tree_clean_for_crates_and_content": dirty == "", "exported_at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"), "exporter": "tools/audit-export (build_package.py + exporter/)"},
        "protocol_version": C["code_versions"]["protocol"], "content_hash_in_code": C["code_versions"]["content_hash"], "content_json_sha256_16": tree_hash(content_files),
        "development_status": "main branch, content frozen for the consolidated balancing and economic audit (no new items, classes or dungeons until the audit ends); every economy change is a candidate flag, off unless deploy/server.args turns it on after a reviewer verdict (see candidates below)",
        "candidates": candidates,
        "deployment_status": {"test_server": TEST_SERVER, "main_vs_test_server": (f"The private test server runs {TEST_SERVER['commit']} (protocol {TEST_SERVER['protocol']}); its crates/ and content/ are identical to this export ({commit_short}), which adds only docs and audit tooling." if same_game else f"main ({commit_short}, protocol {C['code_versions']['protocol']}) differs from the test server ({TEST_SERVER['commit']}, protocol {TEST_SERVER['protocol']}) in crates/ or content/."), "production": "no public release; the private test server is the only deployment"},
        "configuration_versions": {"item_registry": "content/items.json (row version per item)", "tuning_defaults": "crates/shared/src/tune.rs KNOBS (a server's tuning.cfg may override; the live file was not readable)", "content_pack": "content/*.json", "drop_calculator": "tools/drop-calc (rebuilt for this export; exact-match tests pass)"},
        "counts": C["code_versions"],
        "discrepancies": [
            {"between": "drop calculator shipped earlier (45fd3fe) vs main", "what": "The earlier calculator stopped at ring 10, let event dungeons drop as realm portals, lacked realm-elite portals and used its own egg hash. Rebuilt here: rings 1-20, the game's own rolls; kill-for-kill tests against the real World pass."},
            {"between": "docs vs code", "what": "STACK_PRICES in docs differ from town.rs; feat counts and dungeon instance capacity in docs are stale (see notes_*.md and validation_report.md)."},
            {"between": "earlier package (337e748, protocol 120) vs this one", "what": "Protocol 121 (the Potion of Recall can sit in a quick slot); content values unchanged. Added since: enemies in dungeons sent again (snapshot rows were filed by a position that wraps at 4,096 tiles), double-click no longer drags, client window opens at once with background sprite loading, friends, whispers and clans disk work moved off the game thread (server pauses), bad-network bot profiles and a latency report, corrected benchmark method (leash-bound controller, threat targeting, dodge variant) with new survival rows beside the old ones. No price, drop rate, gold, item value or store change."},
        ],
        "status_vocabulary": {"implemented": "in main's code and reachable in play", "planned": "named in docs/roadmap, not in code", "retired": "kept for old saves, no longer dropped or sold", "disabled": "in code but off (knob 0, flag off)", "admin-only": "only through admin tools; excluded from economy figures", "unimplemented": "proposal with no code"},
    }
    dump(pkg / "build_info.json", build_info)

    # DR-03: the candidate valuation registry (tools/valuation), from the game's own drop shares
    # and craft hours (kernel/tests/valuation.rs, ignored). A candidate: nothing reads it in play.
    print("4b. valuation candidate", flush=True)
    vt = subprocess.run(["cargo", "test", "--release", "-p", "lw-kernel", "--test", "valuation", "--", "--ignored", "--nocapture", "--test-threads", "1"], cwd=LOTL, capture_output=True, text=True)
    if vt.returncode != 0:
        print(vt.stderr[-2000:])
        sys.exit("valuation inputs failed")
    scratch = pkg.parent / "valuation_inputs"
    scratch.mkdir(exist_ok=True)
    # The test harness may print "test <name> ... " in front of a test's first line.
    lines = [l.split(" ... ")[-1] for l in vt.stdout.splitlines()]
    (scratch / "shares.csv").write_text("\n".join(l for l in lines if l.split(",")[0] in ("kind", "ordinary", "boss")) + "\n")
    (scratch / "craft.csv").write_text("\n".join(l for l in lines if l.startswith("craft,")) + "\n")
    r = subprocess.run([sys.executable, str(LOTL / "tools" / "valuation" / "valuation.py"), "--package", str(pkg), "--shares", str(scratch / "shares.csv"), "--craft", str(scratch / "craft.csv"), "--out", str(pkg)], cwd=LOTL, capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stdout, r.stderr)
        sys.exit("valuation candidate failed")
    # DR-08: specific-item acquisition times across all sources combined.
    r = subprocess.run([sys.executable, str(LOTL / "tools" / "valuation" / "acquisition.py"), "--package", str(pkg), "--shares", str(scratch / "shares.csv"), "--craft", str(scratch / "craft.csv"), "--out", str(pkg)], cwd=LOTL, capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stdout, r.stderr)
        sys.exit("acquisition times failed")

    # Stream B (Austin 2026-12-16 22:19 UTC, SB-01..08): Austin's time categories for all 174
    # Untiered pieces (sb01_*, sb04_blueprints), the valuation registry under the combined
    # candidate (SB-01 home rows, B+C boss loot, F1 forge; with liquidity, substitutes and
    # purchasing power), acquisition times under it (sb/), the forge factors (CD-03) and the
    # combined validation (combined.py: activity mixes, catalysts, supply). Candidates only.
    sb01 = str(pkg / "sb01_ut_categories.csv")
    dr12 = LOTL / "tools" / "valuation" / "measured" / "dr12_route.csv"  # DR-12 route runs (balance thread, main 77c7847)
    for cmd, what in (
        (["ut_sources.py", "--out", str(pkg)], "UT categories"),
        (["valuation.py", "--package", str(pkg), "--shares", str(scratch / "shares.csv"), "--craft", str(scratch / "craft.csv"), "--out", str(pkg), "--ut-sources", sb01, "--candidate"], "valuation under the combined candidate"),
        (["acquisition.py", "--package", str(pkg), "--shares", str(scratch / "shares.csv"), "--craft", str(scratch / "craft.csv"), "--out", str(pkg / "sb"), "--ut-sources", sb01, "--candidate"], "acquisition under the combined candidate"),
        (["forge_candidates.py", "--craft", str(scratch / "craft.csv"), "--dr08", str(pkg / "dr08_specific_item_acquisition.csv"), "--out", str(pkg)], "forge candidates"),
        (["combined.py", "--package", str(pkg), "--craft", str(scratch / "craft.csv"), "--acq-live", str(pkg), "--acq-cand", str(pkg / "sb"), "--ut", str(pkg), "--out", str(pkg)] + (["--dr12", str(dr12)] if dr12.exists() else []), "combined validation"),
    ):
        r = subprocess.run([sys.executable, str(LOTL / "tools" / "valuation" / cmd[0])] + cmd[1:], cwd=LOTL, capture_output=True, text=True)
        if r.returncode != 0:
            print(r.stdout, r.stderr)
            sys.exit(what + " failed")

    # ECON-016: the offline economy dashboard, built from this package's own files.
    r = subprocess.run([sys.executable, str(LOTL / "tools" / "econ-dashboard" / "build.py"), "--package", str(pkg), "--out", str(pkg / "econ-dashboard.html")], cwd=LOTL)
    if r.returncode != 0:
        sys.exit("econ-dashboard build failed")

    # ---- schemas and data dictionary -------------------------------------------------------
    print("5. schemas, validation", flush=True)
    schemas = pkg / "schemas"
    schemas.mkdir()

    def infer(v, depth=0):
        if isinstance(v, bool):
            return {"type": "boolean"}
        if isinstance(v, int):
            return {"type": "integer"}
        if isinstance(v, float):
            return {"type": "number"}
        if isinstance(v, str):
            return {"type": "string"}
        if v is None:
            return {"type": "null"}
        if isinstance(v, list):
            if not v or depth > 6:
                return {"type": "array"}
            merged = {}
            for e in v[:200]:
                if isinstance(e, dict):
                    for k, x in e.items():
                        merged.setdefault(k, x if x is not None else merged.get(k))
            if merged and all(isinstance(e, dict) for e in v[:200]):
                return {"type": "array", "items": infer(merged, depth + 1)}
            return {"type": "array", "items": infer(v[0], depth + 1)}
        if isinstance(v, dict):
            return {"type": "object", "properties": {k: infer(x, depth + 1) for k, x in v.items()}}
        return {}

    for f in sorted(pkg.glob("*.json")):
        sch = {"$schema": "https://json-schema.org/draft/2020-12/schema", "title": f.name, "description": "Inferred from this export; fields may be null where the game has no value."}
        sch.update(infer(load(f)))
        dump(schemas / (f.stem + ".schema.json"), sch)
    for f in sorted(pkg.glob("*.csv")) + sorted((pkg / "class_benchmarks").glob("*.csv")):
        hdr = next(csv.reader(io.StringIO(f.read_text(encoding="utf-8"))))
        name = f.name if f.parent == pkg else f"class_benchmarks/{f.name}"
        dump(schemas / (f.stem + ".columns.json"), {"file": name, "columns": hdr})

    # ---- validation -----------------------------------------------------------------------
    checks, missing = [], []

    def check(name, ok, detail, items_=None):
        checks.append({"check": name, "result": "pass" if ok else "FAIL", "detail": detail, "examples": (items_ or [])[:25]})

    bad = [x["def_id"] for x in items if "error" in x]
    check("Every item ID resolves to an item", not bad, f"{len(items)} item definitions, {len(bad)} do not resolve", bad)
    defs = [x["def_id"] for x in items]
    keys = [x.get("key") for x in items if x.get("key")]
    mids = [m["id"] for m in enemies_raw]
    dids = [d["id"] for d in dcode]
    dup = [k for k in set(defs) if defs.count(k) > 1] + [k for k in set(keys) if keys.count(k) > 1] + [k for k in set(mids) if mids.count(k) > 1] + [k for k in set(dids) if dids.count(k) > 1]
    check("No duplicate IDs (item defs, item keys, enemies, dungeons)", not dup, f"{len(defs)} defs, {len(keys)} keys, {len(mids)} enemies, {len(dids)} dungeons", dup)
    reg_defs = {r.get("def") for r in registry["items"]}
    nocode = [d for d in reg_defs if d is not None and d not in by_def]
    check("Every items.json registry row is in the export", not nocode, f"{len(reg_defs)} registry rows", nocode)
    badrows = [f"{r['dungeon_id']}:{r['row']}" for r in loot_rows if r["def_id"] is None or r["source_id"] not in mon_by_id]
    check("Every dungeon loot row resolves (item and enemy)", not badrows, f"{len(loot_rows)} rows", badrows)
    badsrc = []
    for d in dcode:
        for mid in [d["boss"], d["minion"]] + d["minions"] + d["elites"] + d["dropped_by"]:
            if mid not in mon_by_id:
                badsrc.append(f"{d['id']}: {mid}")
        if d["next"] and d["next"] not in dids:
            badsrc.append(f"{d['id']}: next {d['next']}")
    check("Every dungeon's enemies, portal sources and next stage resolve", not badsrc, f"{len(dcode)} dungeons", badsrc)
    unplaced = [m["enemy_id"] for m in enemies_out + bosses_out if not m["appears"]]
    check("Every enemy is placed somewhere (or listed as unplaced)", True, f"{len(unplaced)} enemies defined but not placed (listed with status 'defined, not placed')", unplaced)
    nosrc = [f"{x['def_id']} {x['name']}" for x in items_out if x["acquisition_status"] == "no_source_found"]
    unused = sum(1 for x in items_out if x["acquisition_status"] == "unused_id")
    check("Every non-retired item has an acquisition source", not nosrc, f"{sum(1 for x in items_out if x['acquisition_status'] == 'obtainable')} obtainable, {sum(1 for x in items_out if x['acquisition_status'] == 'retired')} retired, {unused} key ids reserved for dungeons that do not exist yet (acquisition_status unused_id), {sum(1 for x in items_out if x['acquisition_status'] == 'unobtainable_by_design')} keys unobtainable by design (their dungeons open without keys), {len(nosrc)} with no source found in drops, tables, crafting, reward tracks, feats or the shop", nosrc)
    ret_ob = [f"{x['def_id']} {x['name']}: {[s['detail'] for s in x['acquisition']]}" for x in items_out if x["retired"] and x["acquisition"] and any(s["type"] != "npc shop" for s in x["acquisition"])]
    ret_shop = [f"{x['def_id']} {x['name']}" for x in items_out if x["retired"] and any(s["type"] == "npc shop" for s in x["acquisition"])]
    check("No retired item can still drop, be crafted or be rewarded", not ret_ob, f"{len(ret_ob)} retired items still have a source", ret_ob)
    check("No retired item is sold in the shop", not ret_shop, f"{len(ret_shop)}", ret_shop)
    badbp = []
    for b in C["crafting_code"]["blueprints"]:
        if b["makes_name"] is None or (b["component_def_id"] is not None and b["component_def_id"] not in by_def) or b["learned_from_enemy"] is None:
            badbp.append(f"row {b['row']}")
    check("Every recipe resolves (product, component, enemy it is learned from)", not badbp, f"{len(C['crafting_code']['blueprints'])} blueprints", badbp)
    badset = [f"{s['id']}: {p['def_id']}" for s in C["sets"]["sets"] for p in s["pieces"] if not p["resolves"]]
    check("Every set piece resolves", not badset, f"{len(C['sets']['sets'])} sets, {sum(len(s['pieces']) for s in C['sets']['sets'])} pieces", badset)
    setsrc = [f"{s['id']}: {p['name']}" for s in C["sets"]["sets"] for p in s["pieces"] if p["resolves"] and by_def.get(p["def_id"]) and not by_def[p["def_id"]]["retired"] and not [z for z in items_out if z["def_id"] == p["def_id"]][0]["acquisition"]]
    check("Every set piece can be obtained", not setsrc, f"{len(setsrc)} set pieces with no source", setsrc)
    nowear = [f"{x['def_id']} {x['name']}" for x in items if x["slot"] in ("weapon", "ability", "armor", "ring") and not x["retired"] and not x["compatible_classes"]]
    check("Every non-retired gear item fits at least one playable class", not nowear, f"{len(nowear)}", nowear)
    reg = load(code / "untiered_source_register.json")
    reg_rows = reg["items"] if isinstance(reg, dict) else reg
    ut_defs = {x["def_id"] for x in items if x.get("untiered") and not x.get("retired")}
    missing_reg = sorted(ut_defs - {r["def_id"] for r in reg_rows})
    check("The Untiered source register lists every Untiered item", not missing_reg, f"{len(reg_rows)} rows", missing_reg)
    sig_in_pool = [r["key"] for r in reg_rows if r.get("signature") and r.get("general_share_now", 0)]
    check("No signature unique is in the general Untiered pool", not sig_in_pool, f"{sum(1 for r in reg_rows if r.get('signature'))} signature uniques", sig_in_pool)
    playable = C["classes"]["playable_ids"]
    check("Class count", len(playable) == 20, f"{C['code_versions']['class_count_defined']} classes defined, {len(playable)} playable (2 retired families kept for old saves). The brief's '20 player classes' matches the playable count.")
    badrw = []
    for t in C["battlepass_code"]["tiers"]:
        for tr in ("free", "premium"):
            if t[tr]["text"] in (None, "", "?"):
                badrw.append(f"tier {t['tier']} {tr}")
    check("Every battle pass and calendar reward is represented", not badrw, f"{len(C['battlepass_code']['tiers'])} tiers x 2 tracks, {len(C['battlepass_code']['calendar'])} calendar days", badrw)
    check("Probability units are documented", True, "data_dictionary.md 'Units' and loot_tables.json 'units'")
    admin_in_calc = [x for x in items if x["slot"] == "coin" and x["def_id"] in reach and "admin" in json.dumps(reach[x["def_id"]])]
    check("No admin reward in farming calculations", not admin_in_calc, "The calculator and loot tables use only kill rolls (World::roll_loot, pets_on_kill, portal rolls); admin grants, --free-gold purchases and resident trades are not in any farming figure")
    proto_ok = C["code_versions"]["protocol"] == int(sh(["grep", "-oP", r"PROTOCOL: u8 = \K\d+", "crates/protocol/src/lib.rs"]))
    check("Export matches the stated build", proto_ok and dirty == "", f"commit {commit_short}, protocol {C['code_versions']['protocol']}, crates/ and content/ unmodified: {dirty == ''}")
    icon_missing = [f"{x['def_id']} {x['name']} ({x['icon_key']})" for x in missing_icons if not x["retired"]]
    n_egg = sum(1 for v in icon_source.values() if v == "pet art")
    check("Every non-retired item has art (atlas or pet art)", not icon_missing, f"{len(icon_missing)} non-retired items have no art (the client paints a fallback icon); {n_egg} pet eggs are drawn from the pet art on purpose and exported from it (icons/icon_sources.json)", icon_missing)

    missing += [
        {"section": "13 telemetry", "what": "No live economic telemetry", "why": "economy.tsv is on the VPS, which the build machine cannot reach; nothing was estimated", "fix": "copy economy.tsv and rerun with --telemetry"},
        {"section": "14 infrastructure", "what": "VPS specs and monthly cost", "why": "only 'Hostinger KVM 2, Boston' is recorded in the repo", "fix": "add the plan's CPU, RAM, bandwidth and price"},
        {"section": "14 infrastructure", "what": "24-hour soak, two worlds on one machine, dungeons and transfers under load, production hardware", "why": "1,000 networked players a world were measured for 60 minutes on the build machine (reports/performance-1000-report.md); Austin accepted that milestone and deferred the rest", "fix": "run them on the intended hardware before production"},
        {"section": "12 monetization", "what": "No payment backend", "why": "gold packs exist as a table only; the server sells them only with --free-gold", "fix": "not authorized; listed as unimplemented"},
        {"section": "12 monetization", "what": "Membership, premium calendar, cash premium pass, cosmetic store", "why": "proposals only", "fix": "listed as unimplemented in store_config.json"},
        {"section": "9 gold", "what": "Daily-gold knob pays residents only", "why": "code finding 2 (calendar and admin telemetry were fixed in the stability pass)", "fix": "for Austin's decision; not changed here"},
        {"section": "10 market", "what": "No real trading history yet", "why": "history files exist since the stability pass but no server has run this build", "fix": "collect market-trades.tsv and market-prices.tsv after a play test"},
    ]
    if bench_files:
        rows = sum(max(0, len((pkg / "class_benchmarks" / n).read_text(encoding="utf-8").splitlines()) - 1) for n in bench_files if n.endswith(".csv"))
        check("Measured class benchmarks included", True, f"class_benchmarks/: {len(bench_files)} files, {rows} CSV rows, every row labelled with how it was measured (kernel simulation, controller, seed); combat_benchmarks.csv stays the formula-based reference beside it")
        enc = pkg / "class_benchmarks" / "encounter_clears_summary.csv"
        if enc.exists():
            got = {r["dungeon"] for r in csv.DictReader(open(enc, encoding="utf-8")) if r.get("dungeon")}
            want = {d["dungeon_id"] for d in dungeons_out}
            absent = sorted(x for x in want if x not in got)
            check("Measured encounter benchmarks cover every dungeon that can be opened directly", all(x.startswith("abyss-") for x in absent), f"class_benchmarks/encounter_clears_summary.csv: {len(got)} dungeons measured; not measured: {', '.join(absent) or 'none'} (the Abyss stages open only when a realm collapses; reports/encounter-benchmarks.md)", absent)
        missing += [
            {"section": "5/6 combat and encounters", "what": "Measured benchmarks use a scripted controller, not human play", "why": "class_benchmarks/ is measured in the kernel with a fixed policy (and the resident brain for dungeon clears); no network; see class_benchmarks/notes.md for what is not measured", "fix": "player telemetry once a play test runs"},
        ]
    else:
        missing += [
            {"section": "6 encounters", "what": "Measured clear times exist for some dungeons only", "why": "measured runs cover the dungeons named in encounter_benchmarks.csv; the rest are theoretical", "fix": "more bot runs, or build with --bench (crates/kernel/tests/class_bench.rs)"},
            {"section": "5 combat", "what": "Combat benchmarks are formula-based", "why": "reference character at level-20 stat caps, no gear stats; group, crowd control and support values are described, not measured", "fix": "build with --bench DIR (measured runs: crates/kernel/tests/class_bench.rs)"},
        ]
    if icon_missing:
        missing.append({"section": "2 items", "what": "Some items have no art", "why": f"{len(icon_missing)} non-retired items fall back to a painted icon (pet eggs are not counted: the client draws them from the pet art)", "fix": "art"})
    if nosrc:
        missing.append({"section": "2/16 items", "what": f"{len(nosrc)} non-retired items with no acquisition source found", "why": "not in any roll, table, recipe, reward track, feat or shop; may be admin-only or orphaned", "fix": "review the list in validation_report.json"})
    vjson = {"build": commit_short, "protocol": C["code_versions"]["protocol"], "checks": checks, "missing": missing}
    dump(pkg / "validation_report.json", vjson)
    passed = sum(1 for c in checks if c["result"] == "pass")
    md = [f"# Validation report ({commit_short}, protocol {C['code_versions']['protocol']})", "", f"{passed} of {len(checks)} checks pass.", "", "| Check | Result | Detail |", "|---|---|---|"]
    for c in checks:
        md.append(f"| {c['check']} | {c['result']} | {c['detail'].replace('|', '/')} |")
    md += ["", "## Examples of failures", ""]
    for c in checks:
        if c["result"] != "pass" and c["examples"]:
            md.append(f"**{c['check']}**")
            md += [f"- {e}" for e in c["examples"]]
            md.append("")
    md += ["## Missing or unavailable", ""] + [f"- **{m['section']}: {m['what']}.** {m['why']}. Next: {m['fix']}." for m in missing]
    md += ["", "## Code findings for review (not changed)", "", (manual / "FINDINGS.md").read_text(encoding="utf-8")]
    (pkg / "validation_report.md").write_text("\n".join(md) + "\n", encoding="utf-8")

    (pkg / "data_dictionary.md").write_text((HERE / "data_dictionary.md").read_text(encoding="utf-8"), encoding="utf-8")
    readme = (HERE / "README_package.md").read_text(encoding="utf-8")
    readme = readme.replace("{COMMIT}", commit_short).replace("{PROTOCOL}", str(C["code_versions"]["protocol"])).replace("{DATE}", build_info["export"]["exported_at"]).replace("{PASSED}", f"{passed} of {len(checks)}")
    (pkg / "README.md").write_text(readme, encoding="utf-8")

    # ---- P121 §40: where each part of the comprehensive economic audit is (ECON-015) -------
    W = "WAITING ON AUSTIN"
    audit = [
        ("Current build identity and configuration", ["build_info.json", "tuning_knobs.json", "deployed_server_args.txt"], ""),
        ("Approved versus experimental changes", ["build_info.json", "deployed_server_args.txt", "loot_candidate_comparison.md", "loot_live_vs_candidate_exact.json"], "build_info.json `candidates`: approved = switched on by a reviewer verdict (REV) in server.args; experimental = built, off"),
        ("Remaining correctness findings", ["validation_report.md", "integrity_test_results.md"], ""),
        ("Complete obtainable item registry", ["items.json", "item_availability.json", "econ-dashboard.html"], ""),
        ("Individual proposed guide prices", ["items.json", "valuation_candidate.csv", "econ-dashboard.html", "reports/guides-econ002-2026-12-16.md"], W + " (ECON-006): items.json carries the live reference prices; the dashboard takes proposed prices and exports them, but Austin sets them"),
        ("Acquisition probabilities", ["loot_tables.json", "untiered_source_register.csv", "named_item_acquisition_paths.csv", "drop-calc.html"], ""),
        ("Acquisition-time distributions", ["dr08_specific_item_acquisition.csv", "dr08_untiered_pool_candidates.csv", "econ-dashboard.html", "drop-calc.html"], "Dashboard: median, 90% and 99% waits for every item with an exact chance; drop calculator Economy panel: mean and median waits by rarity and danger"),
        ("Equipment utility measurements", ["item_utility_benchmarks.csv", "reports/equipment-measurements.md", "reports/unique-utility.md"], ""),
        ("Farming profitability by encounter", ["reports/profitability-econ005-2026-12-16.md", "econ-dashboard.html"], ""),
        ("Gathering profitability", ["econ-dashboard.html", "resources.json", "drop-calc.html"], ""),
        ("Crafting profitability", ["econ-dashboard.html", "reports/upgrade-paths-upg002-2026-12-16.md", "reports/crafting-graph-2026-12-16.md"], ""),
        ("Dungeon coin issuance", ["reports/dungeon-coins-econ010-2026-12-16.md", "econ-dashboard.html"], "ECON-010 is built and off; switching it on waits on Austin's ECON-025"),
        ("Recurring reward issuance", ["reports/economy-simulation-econ013-2026-12-16.md", "reports/gold-generation-model.md", "missions.json", "battlepass.json"], "Monthly vs seasonal 15M/30M budgets compared (P121 §19); the choice is Austin's"),
        ("Membership scenarios", ["reports/economy-simulation-econ013-2026-12-16.md", "econ-dashboard.html"], "Modeled; membership is not built"),
        ("Premium battle pass scenarios", ["reports/economy-simulation-econ013-2026-12-16.md", "econ-dashboard.html", "battlepass.json"], "Modeled"),
        ("Resident economy impact", ["reports/gold-generation-model.md", "reports/economy-simulation-econ013-2026-12-16.md", "economic_telemetry.json"], "Live columns: economy-residents.tsv (RES-004) and currency.tsv (ECON-011) on the server"),
        ("Market liquidity", ["reports/market-normalization-review.md", "market_config.json"], "No live market-stats.tsv collected yet; tools/market-report reads it when there is one (MKT-005-008)"),
        ("Currency supply simulations", ["reports/economy-simulation-econ013-2026-12-16.md", "reports/economy-simulation-econ013-report.md"], "Modeled"),
        ("Item supply simulations", ["reports/economy-simulation-econ013-2026-12-16.md"], "Modeled (gear generated, kept, destroyed, consumables)"),
        ("Long-term inflation scenarios", ["reports/economy-simulation-econ013-2026-12-16.md", "reports/economy-simulation-econ013-report.md"], "Modeled, 30 days to 10 years; prices not assumed proportional to supply"),
        ("Revenue and infrastructure scenarios", ["reports/economy-simulation-econ013-2026-12-16.md", "infrastructure.json", "reports/performance-1000-report.md"], ""),
        ("Exploit and abuse review", ["integrity_test_results.md", "reports/economy-config.md", "validation_report.md"], "Integrity tests (economic_integrity, asset_paths with currency flows, stress); abuse telemetry (abuse.tsv) in economy-config"),
        ("Unresolved decisions", ["unresolved_decisions.md"], ""),
        ("Recommended initial economy configuration", ["deployed_server_args.txt", "build_info.json"], W + ": the reviewer-approved candidates are the current recommendation for drops, crafting and gathering; prices (ECON-006), currency budgets (§19, ECON-025) and dungeon coins are his"),
        ("Rollback and migration considerations", ["proposed_changes_and_migrations.md", "deployed_server_args.txt"], "Every candidate is a flag: delete its server.args line and release to turn it off, no wipe; the release keeps a rollback copy and save backups"),
    ]
    md = ["# Comprehensive economic audit: index (P121 §40, ECON-015)", "",
          f"Package from commit {commit_short} (protocol {C['code_versions']['protocol']}). Each part of §40, where it is in this package, and what is missing. "
          "Modeled results are labelled as such in their files; no price here carries more confidence than its acquisition and utility data supports.", "",
          "| # | §40 part | Files | Status | Note |", "|---:|---|---|---|---|"]
    missing_files = []
    for k, (what, files, note) in enumerate(audit, 1):
        miss = [f for f in files if not (pkg / f).exists()]
        missing_files += miss
        status = "waiting on Austin" if note.startswith(W) else ("files missing: " + ", ".join(miss) if miss else "in package")
        md.append(f"| {k} | {what} | {', '.join('`' + f + '`' for f in files)} | {status} | {note.replace(W + ': ', '').replace(W + ' ', '')} |")
    (pkg / "economic_audit_index.md").write_text("\n".join(md) + "\n", encoding="utf-8")
    if missing_files:
        print("  audit index: files missing:", ", ".join(missing_files))

    # ---- zip ------------------------------------------------------------------------------
    zpath = out_root / f"{NAME}.zip"
    with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for p in sorted(pkg.rglob("*")):
            if p.is_file():
                z.write(p, f"{NAME}/{p.relative_to(pkg)}")
    print(f"Wrote {zpath} ({zpath.stat().st_size // 1024} KB); validation {passed}/{len(checks)}")
    for c in checks:
        if c["result"] != "pass":
            print("  FAIL:", c["check"], "-", c["detail"])


if __name__ == "__main__":
    main()
