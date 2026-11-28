# STATUS (F1)

Updated: 2026-11-27. Branch `main`, local only (no remote).

## Done
- Workspace: `domain`, `app`, `frontend`, `server`; Leptos 0.8 SSR + hydrate, Axum 0.8, sqlx 0.8 (rustls/ring, runtime queries), cargo-leptos 0.3.12 build (fallback `tools/build.sh`).
- Schema `migrations/0001_init.sql`: orgs, users, sessions, programs (weights jsonb), program_members, teams, team_members, mentor_assignments, skills, tracks, modules (+prereqs, items, item marks, skill weights, progress), rubrics + criteria, tasks (+skill weights, starts), submissions (versioned, link/text/file), reviews, milestones (+requirements, status), invites, activity_log. Migrations run on start; `PRE_MIGRATE_CMD` hook runs before pending migrations.
- Auth: argon2id, server-side sessions (sha256 of token), HttpOnly SameSite=Lax cookie, Origin/Referer CSRF check, page guards by role, password change closes other sessions, org deactivation closes sessions.
- Root: create org + coordinator, activate/deactivate. Invites (`/join/<CODE>`, team-bound, max uses) for participants and mentors; landing invite form goes to `/join?code=` then `/join/<CODE>`.
- Coordinator: programmes (create, switch, archive = read-only), ranking weights, map editor (tracks, modules with x/y, XP, check type, prerequisites with cycle check, topics/materials/quiz/practical items, skill weights), rubrics (`Criterion | max | weight`), tasks to team/person/all with due date, weight, rubric, hand-in type; teams, member moves, mentor assignment, milestone gates, dashboard (heatmap teams x modules, at-risk: overdue or 7 days inactive, recent activity), CSV ranking export.
- Participant: home (KPIs, due soon, current module, team news), SVG knowledge map (done/in progress/pending/open/locked, click to module), module page (mark items, finish, server-graded multiple-choice quiz with 60% pass, practical hand-in to mentor), tasks list/page (start, hand in link/text, file upload up to 10 MB: pdf, png, jpg, zip, pptx, docx, xlsx, txt, md under `DATA_DIR/uploads`), ranking (people/teams with breakdown), profile (skill radar, finished modules, badges, task history, rank), team page (members, mentors, gates), settings (password, AZ/EN, light/dark).
- Mentor: review queue (assigned teams only), rubric scoring with accept/revise (comment required for revise), version history, practical verification.
- Seed: `munsifim seed [--reset]`, fictional "ASOİU İnkubasiya Mərkəzi (demo)", "Startap İnkubasiyası 2026 Payiz", 3 tracks, 12 modules, 6 teams, 24 participants, 3 mentors, 15 tasks with mixed states, 3 milestones, invites `DEMO2026` / `MENTOR26`, second org "Bakı Akselerator (demo)".
- Design: `style/tokens.css` is the design system v1 file (verbatim, from `~/projects/munsifim-design`), fonts in `style/fonts`, landing prototype (AZ + EN) ported into the Leptos SSR route `/` and `/en` with its markup, classes and copy unchanged (`tools/import-design.py`), app screens use `style/app.css` bridged to the tokens.
- Tests: domain unit tests, app unit tests (i18n completeness and copy rules, SVG, auth helpers, parsers), integration tests against throwaway databases (auth over HTTP, org isolation 404s, roles, map unlock/quiz/practical, task to review to ranking flow, invites and archived programmes, seed), puppeteer e2e (`tools/e2e.cjs`).
- Dockerfile (multi-stage, cargo-leptos build, debian-slim runtime); not built here (no Docker on this host).

## F2-UI (branch f2-ui, worktree ../munsifim-ui)
Design system applied to every screen, landing copy in i18n, missing editing, notifications, public board, root panel.
- Styles: `style/tokens.css`, `components.css`, `app.css`, `landing.css` are verbatim copies from munsifim-design (`tools/import-design.py`, class names unchanged). App-only additions in `style/munsif.css`. Old bridge CSS removed.
- Icons: Lucide, generated into `crates/app/src/icons.rs` by `tools/icons.py`.
- Shell: sidebar on desktop, bottom tab bar on phones (4 or 5 items per role), bell with unread count, "More" menu page on phones.
- Screens rebuilt on design markup: home (focus module ring, this week, team), knowledge map (lanes per track, round nodes, gates as flags, list view, side panel), module, tasks, task + hand-in + history, mentor queue, rubric review (pip scale), ranking (score bars, formula), profile (radar with programme median, badges, gates), team (gates, members), settings, dashboard (heatmap with 5 levels, at risk, exports), programmes, people, tasks admin, map editor, root.
- Landing: all copy (AZ + EN) in `i18n.rs` (`land.*`), markup and classes from the prototype, previews drawn with the app's SVG helpers. "Proqram yarat" opens `/request`: a request form stored in `contact_requests` (migration 0100), honeypot field, visible to root. FAQ about munsif.az reworded neutrally. "Demo" button replaced by "Ekranlara baxın" (anchor to the screens section).
- Editing: programmes (name, kind, dates, public board), tracks (rename, reorder, delete when empty), modules (edit, delete when nobody started), items (edit, reorder, delete), quiz questions (structured editor: options, right answer radio, reorder, 2..10 options), rubrics (criteria rows editor, frozen once used in a review), tasks (edit; delete only without hand-ins), teams (rename, delete when empty), invites (delete), milestones (create/edit with module and task checkboxes, delete before anyone passed). Every delete asks for confirmation inline.
- Map editor: drag and drop nodes with snap to column and track lane (pointer events, saved via `move_module`), keyboard fallback (arrow keys on a focused node, plus a position pad), side panel with details, items, prerequisites, skill weights.
- Exports: ranking and task results as CSV and XLSX (`rust_xlsxwriter`, headers in the user's language).
- Public leaderboard: programme setting (off by default), `/o/<org-slug>/p/<id>/reytinq`, display names, team names and score parts only; unknown, private or inactive org answers 404.
- Notifications (migration 0101): new task, review result, practical approved or sent back, gate passed, deadline within 24 h (created lazily, de-duplicated). Bell + `/notifications`, mark one or all as read.
- Root panel: platform stats, organisations with counts (programmes, participants, teams, mentors, hand-ins, last activity), contact requests with handled flag, new organisation form.
- Tests: integration test `f2_editing_isolation_notifications_public_board` (cross-org NotFound for every new endpoint, participant and mentor cannot edit, guarded deletes, quiz validation, notifications, public board 404, contact requests root only, XLSX export access). e2e covers all screens and roles at 1440/1024/390 in light and dark, 150 % font overflow at 360/390, map drag and keyboard move, task create/edit/delete, request form, public board.

## Last verification (2026-11-27)
- `cargo fmt --check` clean; `cargo clippy --all-targets --release` and `cargo clippy -p frontend --target wasm32-unknown-unknown --features hydrate`: 0 warnings (only the host zig linker note on linked binaries).
- `cargo test --release`: 60 passed (domain 36, app 16, server unit 1, integration 7 against throwaway PostgreSQL databases).
- `cargo leptos build --release`: OK (wasm 2.6 MB after wasm-opt).
- `node tools/e2e.cjs` against the release server on a fresh seed: 0 console errors, 0 5xx, 48 screenshots (1440 and 390) in `~/projects/munsifim-ops/shots/`.

## In progress / known gaps (F2 and later)
- App screens use our own `app.css` on design tokens; the design system's `components.css` + `css/app.css` (sidebar layout, tab bar, their map style with lanes and round nodes) are not yet applied to the app screens.
- Landing copy is imported HTML (from the design sources), not in `i18n.rs`; its FAQ mentions munsif.az, owner should confirm. "Proqram yarat" buttons go to `/login`.
- DemoDay module (jurors via QR, live scores, stage timer, reveal) and SQLite import from old munsif.im: F2. DemoDay weight exists in the ranking (0 by default).
- No quiz editor beyond "one option per line + right number"; no editing/deleting tasks, rubrics, teams; no XLSX export; no notifications (e-mail/Telegram); no public ranking board.
- Uploaded files are not virus-scanned; downloads are attachment-only and access-checked.
- `PRE_MIGRATE_CMD` is a hook placeholder; the Docker image includes `pg_dump`.
- Map positions are grid cells (column/row) set in the editor; no drag and drop.

## Next
1. Apply `components.css` + `css/app.css` of the design system to app screens (sidebar, tab bar, map style).
2. F2 DemoDay in Rust and SQLite import.
3. Deploy to a parallel subdomain via Coolify after owner approval.

## How to run
See README.md ("Local run" and "Checks"). Short version:
```bash
source ~/projects/munsifim-ops/env.sh
~/projects/munsifim-ops/pg.sh start
cargo leptos build --release
./target/release/munsifim seed --reset
~/projects/munsifim-ops/srv.sh start            # http://127.0.0.1:3200
node tools/e2e.cjs
```
