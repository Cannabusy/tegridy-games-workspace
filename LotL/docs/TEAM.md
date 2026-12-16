# LotL dev team

Austin asked for "a whole dev team for the project, all fine tuned specifically for their role"
(2026-12-16 06:08 UTC). The roles are Claude Code agents in `.claude/agents/` at the repo root;
any session in this repo can call them by name. Keep it lean: **one lead drives**, the other
roles are called only when a task needs them. All roles follow
[ARCHITECTURE-SPEC.md](ARCHITECTURE-SPEC.md) and [REVIEW-CHARTER.md](REVIEW-CHARTER.md), and
log work in [requirements-register.md](requirements-register.md).

## Hierarchy (Austin, 2026-12-16 06:57 UTC)

```
Project owner (Austin): final design authority
  └─ Project coordinator: lotl-lead
       ├─ Server            ├─ Gameplay        ├─ Economy
       ├─ Client            ├─ UI/UX           ├─ Technical art
       └─ Quality assurance + Independent review (lotl-qa, lotl-reviewer)
            └─ Release management (lotl-release)
```

Independent verification comes before integration and before any authorised deployment.
Normally only **two or three implementation threads run at once**, not every role:

| Thread | Covers |
|---|---|
| Gameplay and economy | Loot, rarity, recipes, gathering, equipment, progression |
| Client and presentation | UI overhaul, ability sprites, animation, visual consistency |
| Engineering and verification | Performance, networking, persistence, regression testing |

## Roles, models and effort

Model and effort are set in each agent's frontmatter (`model`, `effort`), following Austin's
allocation. Where a model is not available in an installation, the agent falls back to the
session's model.

| Role | Agent | Model | Effort | Owns | Hands off to |
|---|---|---|---|---|---|
| Project coordinator | `lotl-lead` | Opus 5.5 | High | Picks work by register priority, assigns roles, keeps handoff and register current, batches Austin's questions | every role; reviewer for sign-off |
| Independent review, major architecture decisions, security and transaction auditing (acts for Austin) | `lotl-reviewer` | Fable | High | Charter, approvals, candidate switch-on, release approval, REV log, ARCHITECTURE-SPEC changes, ledger/duplication audits | owning role (returns), release |
| Server engineering, networking and concurrency | `lotl-server` | Opus 5.5 | High | Protocol, instances, persistence, ledger, stability, capacity | client, QA |
| Economy architecture | `lotl-economy` | Fable | High | Loot, gathering, recipes, upgrades, scrap, Market, residents, gold; candidates and per-hour measurements | reviewer |
| Gameplay implementation | `lotl-gameplay` | Opus 5.5 | Medium | Kernel and shared rules: classes, abilities, statuses, bosses, dungeons, items | server (wire), techart (visuals), QA |
| Client / performance | `lotl-client` | Opus 5.5 | Medium | Rendering, input, frame time, headless client | techart, QA |
| UI/UX engineering and visual QA | `lotl-ui` | Opus 5.5 | Medium | Client-wide UI audit, shared components, layout and overflow, rendered verification; ledger in `docs/ui/`; skill `.claude/skills/lotl-senior-ui-ux`; no UI deploy without Austin's OK | client (perf), techart, economy (data), QA |
| Technical art integration | `lotl-techart` | Opus 5.5 | Medium | Real sprites for every ability stage, item, enemy, status; coverage matrix; 2d-art repo | server (missing wire data), reviewer |
| QA and regression testing | `lotl-qa` | Opus 5.5 | Medium | Regression, headless checks, save compatibility, measurement checks | reviewer, owning role |
| Release management | `lotl-release` | Opus 5.5 | Medium | Private VPS releases with rollback copy and save backup; rollback | register (DEPLOY, REV) |
| Documentation and routine asset integration | `lotl-docs` | Sonnet | Medium | HANDOFF, docs, register upkeep, importing already-chosen art | lead; reviewer for asset imports |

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
