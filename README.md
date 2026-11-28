# munsif.im v2 (Münsifim platforması)

Rust full-stack platform for incubation and acceleration programmes: a knowledge
map of modules, tasks with hand-ins and mentor rubric reviews, skill profiles,
transparent rankings and a coordinator dashboard. Spec: [docs/PRODUCT.md](docs/PRODUCT.md),
progress: [docs/STATUS.md](docs/STATUS.md).

## Stack

| Part | What |
|---|---|
| `crates/domain` | pure Rust: ranking formula, skill profile, map unlock + quiz grading + prerequisite cycles, rubric aggregation, task status machine, milestone gates (unit tested, no I/O) |
| `crates/app` | Leptos 0.8 components (SSR + hydrate), shared types, i18n (AZ/EN), SVG map and radar, server functions; `ssr` module: auth, sessions, org-scoped services (sqlx, PostgreSQL) |
| `crates/frontend` | hydrate entry (wasm32) |
| `crates/server` | Axum 0.8 binary `munsifim`: auth middleware, CSRF origin check, page guards, uploads, CSV/XLSX export, migrations (+ pre-migration backup hook), demo seed, DemoDay (REST + WebSocket under `/dd`), legacy SQLite import |
| `migrations/` | PostgreSQL schema (additive only) |
| `style/` | `tokens.css`, `components.css`, `app.css`, `landing.css` (design system, verbatim), `munsif.css` (app additions), `demoday.css`, `fonts/` |
| `tools/` | `e2e.cjs`, `e2e-demoday.cjs`, `loadtest-demoday.mjs` (puppeteer / load), `docker-dryrun.sh` (Dockerfile replay without Docker), `import-design.py`, `build.sh` (build without cargo-leptos) |

## Roles and screens

| Role | Screens |
|---|---|
| visitor | `/` and `/en` landing (design prototype), `/login`, `/join/<CODE>` invite registration |
| participant | `/home`, `/map` (SVG knowledge map), `/modules/:id` (topics, quiz, practical), `/tasks`, `/tasks/:id` (hand-in: link, text, file), `/my-team`, `/ranking`, `/profile`, `/settings` |
| mentor | `/review` (queue of assigned teams + practical checks), `/review/:id` (rubric scoring, accept or revise), `/teams/:id`, `/ranking` |
| coordinator | `/panel` (heatmap teams x modules, at-risk, activity, CSV/XLSX), `/panel/map` (map editor), `/panel/tasks` (tasks + rubrics), `/panel/people` (teams, mentors, invites, milestone gates), `/panel/programs` (programmes, archive, ranking weights), DemoDay `/demoday`, `/demoday/live`, `/demoday/pult`, `/demoday/qr`, `/demoday/history` (see [docs/demoday.md](docs/demoday.md)) |
| juror / team | `/j/<code>`, `/jp/<code>`, `/juror`; `/t/<code>`, `/komanda`; screens `/o/<slug>/stage`, `/timer`, `/speaker`, `/reveal` |
| root | `/root` (organisations, coordinators, activate/deactivate) |

Rules enforced on the server: every query is scoped to the caller's organisation
and current programme (foreign ids answer 404), participants cannot review,
mentors only see assigned teams, archived programmes are read-only.

## Ranking formula

`score = 100 * (w_xp * xp_share + w_quality * task_quality + w_on_time * on_time + w_demoday * demoday)`,
weights per programme (normalised to sum 1, default 0.40 / 0.45 / 0.15 / 0).
Task quality is the weighted mean of rubric aggregates; overdue work with no
hand-in counts as 0. Every page shows the parts (see `crates/domain/src/ranking.rs`).

## Local run (this host)

```bash
source ~/projects/munsifim-ops/env.sh          # PATH, CARGO_BUILD_JOBS, zig cc wrappers, dev.env secrets
~/projects/munsifim-ops/pg.sh start            # own PostgreSQL 16 on 127.0.0.1:5460
cargo leptos build --release --precompress      # or tools/build.sh
./target/release/munsifim seed --reset         # demo org (DEMO_PASSWORD), root from ROOT_USERNAME/ROOT_PASSWORD
~/projects/munsifim-ops/srv.sh start           # http://127.0.0.1:3200
```

Demo logins (password = `DEMO_PASSWORD` from dev.env): participant `aysel.m`,
mentor `mentor.rauf`, coordinator `koordinator`, root `root` (`ROOT_PASSWORD`).
Invite codes: `DEMO2026` (participant), `MENTOR26` (mentor).

## Environment

| Var | Meaning |
|---|---|
| `DATABASE_URL` | PostgreSQL URL (required) |
| `LEPTOS_SITE_ADDR` / `SITE_ADDR` | bind address (default 127.0.0.1:3200) |
| `LEPTOS_SITE_ROOT` | built site dir (default `target/site`) |
| `STYLE_DIR` | CSS dir served at `/style` (default `style`) |
| `DATA_DIR` | uploads (`uploads/<org>/<uuid>.<ext>`), default `data` |
| `ROOT_USERNAME` + `ROOT_PASSWORD_HASH` (or `ROOT_PASSWORD` locally) | create the platform root on start if no user has that name (never overwrites) |
| `LEGACY_IMPORT_PATH`, `LEGACY_IMPORT_ORG_MAP`, `LEGACY_IMPORT_UPLOADS` | one-time import of the old SQLite at start (ledger makes re-runs no-ops) |
| `PUBLIC_URL`, `DD_DEFAULT_ORG` | base URL for QR links; org for the old `/stage`, `/timer` links |
| `DEMO_PASSWORD` | password for seeded demo users |
| `PRE_MIGRATE_CMD` | shell command run before pending migrations (e.g. `pg_dump`), abort on failure |
| `COOKIE_SECURE=1` | add `Secure` to the session cookie (behind HTTPS) |

## Checks

```bash
cargo fmt --check
cargo clippy --all-targets
cargo clippy -p frontend --target wasm32-unknown-unknown --features hydrate
TEST_DATABASE_URL=postgres://munsifim@127.0.0.1:5460/munsifim_test cargo test   # each DB test makes and drops its own database
./target/release/munsifim seed --reset && ~/projects/munsifim-ops/srv.sh restart
node tools/e2e.cjs                              # DEMO_PASSWORD, ROOT_PASSWORD; screenshots in ../munsifim-ops/shots
node tools/e2e-demoday.cjs && node tools/loadtest-demoday.mjs   # DemoDay walk and 60-juror load (fresh seed)
```

## Docker / Coolify

Multi-stage `Dockerfile`: rust:1.100.0-trixie with pinned cargo-chef, cargo-leptos,
wasm-bindgen-cli and wasm-opt from crates.io (no GitHub downloads), dependency
layers cached by `cargo chef`, debian trixie-slim runtime with `pg_dump` 17,
non-root user, volume `/app/data`, `HEALTHCHECK` (`munsifim healthcheck`).
No Docker on this host: `tools/docker-dryrun.sh` replays the build and smoke-tests
the result. Deploy and switch-over plan: [docs/deploy.md](docs/deploy.md).
