# LotL dev team

Austin asked for "a whole dev team for the project, all fine tuned specifically for their role"
(2026-12-16 06:08 UTC). The roles are Claude Code agents in `.claude/agents/` at the repo root;
any session in this repo can call them by name. Keep it lean: **one lead drives**, the other
roles are called only when a task needs them. All roles follow
[ARCHITECTURE-SPEC.md](ARCHITECTURE-SPEC.md) and [REVIEW-CHARTER.md](REVIEW-CHARTER.md), and
log work in [requirements-register.md](requirements-register.md).

| Role | Agent | Owns | Hands off to |
|---|---|---|---|
| Lead / producer | `lotl-lead` | Picks work by register priority, assigns roles, keeps handoff and register current, batches Austin's questions | every role; reviewer for sign-off |
| Design reviewer (acts for Austin) | `lotl-reviewer` | Charter, approvals, candidate switch-on, release approval, REV log | owning role (returns), release |
| Economy designer | `lotl-economy` | Loot, gathering, recipes, upgrades, scrap, Market, residents, gold; candidates and per-hour measurements | reviewer |
| Gameplay programmer | `lotl-gameplay` | Kernel and shared rules: classes, abilities, statuses, bosses, dungeons, items | server (wire), techart (visuals), QA |
| Server / netcode | `lotl-server` | Protocol, instances, persistence, ledger, stability, capacity | client, QA |
| Client / performance | `lotl-client` | Rendering, UI, input, frame time, headless client | techart, QA |
| UI/UX and visual QA (Austin 2026-12-16) | `lotl-ui` | Client-wide UI audit, shared components, layout and overflow, rendered verification; ledger in `docs/ui/`; skill `.claude/skills/lotl-senior-ui-ux`; no UI deploy without Austin's OK | client (perf), techart, economy (data), QA |
| Technical artist / VFX | `lotl-techart` | Real sprites for every ability stage, item, enemy, status; coverage matrix; 2d-art repo | server (missing wire data), reviewer |
| QA / test | `lotl-qa` | Regression, headless checks, save compatibility, measurement checks | reviewer, owning role |
| Release engineer | `lotl-release` | Private VPS releases with rollback copy and save backup; rollback | register (DEPLOY, REV) |

## Flow

1. Lead takes the highest open register row and assigns it.
2. The role builds it on `main` (no PRs), with tests, docs, handoff and register rows.
3. QA confirms the regression (or the release workflow's test step on the same commit).
4. Reviewer checks it against the charter: Approved, Approved with follow-ups, or Returned. Logged as a REV row.
5. Approved visual/correctness fixes and passing candidates go to the release engineer for the
   private VPS (tests on, no wipe).

## What reaches Austin

Only the charter's section 2 list, batched by the lead into one short message: forks his goals do
not settle, real money, any wipe, public or Steam release, numbers he said he sets himself with no
target given.

## Notes

- Austin's repos `Claude-Code-Game-Studios` and `awesome-gamedev-agent-skills` were suggested as
  sources of role prompts; they are outside this project's GitHub access, so these agents were
  written from the project's own rules. Add the repos to the project to borrow from them.
- UI/UX role added 2026-12-16 from Austin's directive ([UI-DIRECTIVE.md](UI-DIRECTIVE.md)). For UI
  changes his words override the reviewer's release permission: nothing UI-only is deployed
  until he says so. Its thread is "Overhaul the game client UI".
