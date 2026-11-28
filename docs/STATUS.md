# STATUS (release v2)

Updated: 2026-11-28. Branch `main` (fast-forwarded from `release-v2`), local only (no remote).
F1, F2-UI (branch `f2-ui`) and F2 DemoDay (branch `f2-demoday`) are merged; the feature branches are kept, their worktrees are removed.

## Done
- Workspace: `domain`, `app`, `frontend`, `server`; Leptos 0.8 SSR + hydrate, Axum 0.8, sqlx 0.8 (rustls/ring, runtime queries), cargo-leptos 0.3.12 (`--precompress` for release), fallback `tools/build.sh`.
- Schema: `0001_init` (F1), `0100_contact_requests_public_board`, `0101_notifications` (F2-UI), `0200_demoday` (DemoDay + legacy import ledger). Migrations run on start; when migrations are pending on a non-empty database `PRE_MIGRATE_CMD` runs first (image: `/app/bin/pre-migrate-backup.sh`, `pg_dump -Fc` into `DATA_DIR/backups`, newest 10 kept) and a failed backup stops the start.
- Auth: argon2id, server-side sessions (sha256 of token), HttpOnly SameSite=Lax cookie, Origin/Referer CSRF check, page guards by role, password change closes other sessions.
- F1 learning platform: knowledge map, modules, quiz, practical checks, tasks with hand-ins and rubric reviews, transparent ranking, profiles, milestone gates, invites, demo seed (`munsifim seed --reset`).
- F2-UI: design system shell (sidebar, top bar, phone tab bar, "Daha çox"), CRUD editors (programmes, tracks, modules, items, quiz, rubrics, tasks, teams, invites, gates), drag-and-drop map editor with keyboard fallback, notifications, public ranking board, root panel with contact requests, CSV/XLSX exports, landing copy in i18n (AZ/EN).
- F2 DemoDay: jurors via QR (one-time and shared), juror phone scoring with offline outbox, live panel, stage timer and screens (stage, timer, speaker, reveal), pult, reveal with suspense, score history, XLSX and print exports, WebSocket hub, programme ranking uses the DemoDay result; "Yekun sıra" (manual final order) in the live panel. DemoDay pages use the app shell (sidebar group "DemoDay", phone tab bar).
- Legacy import `munsifim import-legacy` (old Node app SQLite, schema v3..v16): one transaction, pg_dump before writing, ranking re-checked from PostgreSQL, ledger makes re-runs no-ops, `--counts-only` output without names.
- Routes: coordinator area `/panel/*`, participant team page `/my-team`. Old Node app addresses redirect: `/admin` -> `/demoday/live`, `/admin/pult` -> `/demoday/pult`, `/admin/qr` -> `/demoday/qr`, `/admin/setup` (and other `/admin/*`) -> `/demoday`, `/admin/programs` -> `/panel/programs`, `/admin/orgs` -> `/root`, `/team` and `/o/<slug>/team` -> `/komanda`, `/stage/control` -> `/demoday/pult`. Unchanged: `/login`, `/j/<code>`, `/jp/<code>`, `/t/<code>`, `/o/<slug>/stage|timer|speaker|reveal`, `/stage`, `/timer`, `/speaker`, `/reveal` (-> `DD_DEFAULT_ORG`).
- `/api/health` and `/healthz`: JSON `{ok, version, rev, db, migrations}` plus `root_bootstrap` and `legacy_import` after start; 503 when the database is down.
- Production: Dockerfile (rust:1.100.0-trixie, cargo-chef dependency layers, cargo-leptos / wasm-bindgen-cli / wasm-opt / cargo-chef pinned and installed from crates.io, debian trixie-slim runtime with pg_dump 17, uid 10001, volume `/app/data`, `HEALTHCHECK munsifim healthcheck`, SIGTERM shutdown). Root bootstrap from `ROOT_USERNAME` + `ROOT_PASSWORD_HASH` (or `ROOT_PASSWORD` locally), never overwrites an existing user. `LEGACY_IMPORT_PATH` (+ `LEGACY_IMPORT_ORG_MAP`, `LEGACY_IMPORT_UPLOADS`) imports once at start. CLI: `hash-password`, `set-password`, `audit-passwords`, `healthcheck`. `tools/docker-dryrun.sh` replays the Dockerfile without Docker. Deploy and switch-over plan (Azerbaijani): `docs/deploy.md`.

## Real-data rehearsal (2026-11-28)
A copy of the live SQLite (uploads not copied) was imported into a throwaway local database: dry run and real import report every programme `ranking EQUAL`, the second run skipped everything (ledger), every coordinator hash is a usable argon2 PHC string (`audit-passwords`), PDFs are reported missing (expected without uploads). Coordinator pages and DemoDay panels answered 200 on the imported data. The database and all temp files were deleted. No real names or numbers are recorded in git.

## Last verification (2026-11-28, release-v2)
- `cargo fmt --check` clean; `cargo clippy --all-targets --release` and `cargo clippy -p frontend --target wasm32-unknown-unknown --features hydrate --release`: 0 warnings (only the host zig linker note).
- `cargo test --release`: 111 passed (domain 61, app 20, server unit 14, integration 9, DemoDay 4, legacy import 3), DB tests on throwaway databases.
- `cargo leptos build --release --precompress`: OK; wasm 6.0 MB, served as 1.5 MB brotli / 2.6 MB gzip.
- `node tools/e2e.cjs` (fresh seed): 210 screenshots (1440/1024/390, light and dark), 150 % font at 360/390, 0 console errors, 0 5xx, no horizontal overflow, copy rules ok.
- `node tools/e2e-demoday.cjs` (fresh seed): 32 screenshots, final order edit/save/reset, coordinator panels at 1024/390/dark, 0 console errors, 0 5xx.
- `node tools/loadtest-demoday.mjs`: 60 jurors + 5 screens + 1 panel on WebSocket; stage broadcast p50 44 ms, p95 150 ms (1980 deliveries); 360 simultaneous score POSTs p50 435 ms, p95 1.5 s, 92 req/s, every result notification delivered, repeated op ids ignored 60/60.
- `tools/docker-dryrun.sh` (2026-11-28, rev 5b68463, CARGO_BUILD_JOBS=2): clean context from `git archive`, tools from crates.io only, cargo chef cook, `cargo leptos build --release --precompress` with an empty cargo-leptos cache (server 15m49s), smoke on a throwaway database: health ok, root bootstrap created then `exists` on restart, LEGACY_IMPORT_PATH v16 fixture imported with ranking equal then `already_imported`, static files 200, `/admin` 303. DRYRUN OK. With CARGO_BUILD_JOBS=3 the server build was OOM-killed on this host, hence `ARG CARGO_BUILD_JOBS=2` in the Dockerfile.

## Known gaps
- The Docker image itself is not built here (no Docker on this host); the dry run is the substitute. The first Coolify build is the real test of the base images and the Debian package.
- pg_dump in the image is 17: the Coolify PostgreSQL must be 17 or older.
- PPTX upload needs LibreOffice (`SOFFICE`), not in the image: DemoDay accepts PDF only.
- Juror sessions and unused one-time juror QR codes do not migrate: jurors need new QR codes after the switch.
- Wasm bundle is 6 MB raw (1.5 MB brotli); no code splitting yet.
- Uploaded files are not virus-scanned; downloads are attachment-only and access-checked.
- No e-mail/Telegram notifications (in-app only); landing FAQ mentions munsif.az (owner to confirm).

## How to run
See README.md ("Local run", "Checks") and docs/deploy.md. Short version:
```bash
source ~/projects/munsifim-ops/env.sh
~/projects/munsifim-ops/pg.sh start
cargo leptos build --release --precompress
./target/release/munsifim seed --reset
~/projects/munsifim-ops/srv.sh start            # http://127.0.0.1:3200
node tools/e2e.cjs && node tools/e2e-demoday.cjs
```
