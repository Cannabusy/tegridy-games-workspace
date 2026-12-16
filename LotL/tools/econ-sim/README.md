# econ-sim (ECON-013)

A modeled economy simulation (P121 §38). It is a weekly cohort model covering population
scenarios, 30-day to 10-year horizons, live/monthly/seasonal reward budgets, dungeon coin
configurations, and low/medium/high monetization. It uses only the Python standard library.
Every assumption is in `DEFAULTS`; override any of them with a JSON file passed to `--config`.

```
python3 econ_sim.py --test
python3 econ_sim.py --out report.md --csv all.csv [--config overrides.json]
```

Results and findings: [docs/economy-simulation-econ013-2026-12-16.md](../../docs/economy-simulation-econ013-2026-12-16.md).
Its outputs are model results, not measured data.
