# Working on LotL

- **Read `docs/ARCHITECTURE-SPEC.md` first.** Several threads work here at once: it says who
  owns each shared system, where its one implementation lives, and how to merge. Follow it.
- Read `docs/README.md` before any change, and the topic file it points to. Austin's standing
  rules are in `docs/vision-and-rules.md`; check a plan against them.
- Build and test from this folder: `cargo test --release`. Read `docs/ENGINE-RULES.md` before
  touching `crates/kernel`, `crates/protocol` or `crates/server`.
- The kernel is deterministic (integers, seeded RNG, no clocks, no random-order maps). Shared
  rules live in `crates/shared`. Never renumber item ids. Bump `PROTOCOL` for wire or shared-rule
  changes. Gold and items move only through the ledger.
- The game uses no third-party crates (the launcher in `launcher/` is the exception).
- Never mention RotMG or other games in player-facing text.
- With every change: add a dated section to `HANDOFF.md`, update the matching `docs/` file and
  `docs/roadmap.md` in the same commit.
- Check UI with the headless client at `--size 2560x1369` (`docs/testing-and-tools.md`).
