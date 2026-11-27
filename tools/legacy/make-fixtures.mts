// Writes DemoDayMark SQLite databases of several schema versions (v3, v6 by SQL,
// v7..v11 with the frozen writers of those releases, v16 with the current code)
// and the ranking the Node app itself computes for every program in each file
// (expected.json). Used by crates/server/tests/dd_import.rs.
//
// Run (Node 22, DemoDayMark's tsx; the DemoDayMark repo is only read):
//   cd ~/projects/DemoDayMark && node_modules/.bin/tsx <worktree>/tools/legacy/make-fixtures.mts <outdir>
import fs from "node:fs";
import path from "node:path";
const DDM = "/home/hermes/projects/DemoDayMark";
const out = path.resolve(process.argv[2] ?? "fixtures");
fs.mkdirSync(path.join(out, "uploads"), { recursive: true });

const { openDb } = await import(`${DDM}/server/db.ts`);
const Database = (await import(`${DDM}/node_modules/better-sqlite3/lib/index.js`)).default;
const { loadConfig } = await import(`${DDM}/server/config.ts`);
const { Repo } = await import(`${DDM}/server/repo.ts`);
const { TeamRepo } = await import(`${DDM}/server/teamrepo.ts`);
const { adminResults } = await import(`${DDM}/server/views.ts`);
const { ensureBaseline, seedOrgEvent, hashPassword } = await import(`${DDM}/server/baseline.ts`);
const { revealSnapshot } = await import(`${DDM}/server/views.ts`);
const L8 = { b: await import(`${DDM}/test/fixtures/legacy-acf187a/baseline.ts`), r: await import(`${DDM}/test/fixtures/legacy-acf187a/repo.ts`), t: await import(`${DDM}/test/fixtures/legacy-acf187a/teamrepo.ts`) };
const L9 = { b: await import(`${DDM}/test/fixtures/legacy-537b462/baseline.ts`), r: await import(`${DDM}/test/fixtures/legacy-537b462/repo.ts`), t: await import(`${DDM}/test/fixtures/legacy-537b462/teamrepo.ts`) };
const L10 = { b: await import(`${DDM}/test/fixtures/legacy-468f2a0/baseline.ts`), r: await import(`${DDM}/test/fixtures/legacy-468f2a0/repo.ts`), t: await import(`${DDM}/test/fixtures/legacy-468f2a0/teamrepo.ts`) };
const L11 = { b: await import(`${DDM}/test/fixtures/legacy-e5464a2/baseline.ts`), r: await import(`${DDM}/test/fixtures/legacy-e5464a2/repo.ts`), t: await import(`${DDM}/test/fixtures/legacy-e5464a2/teamrepo.ts`) };

const tmp = fs.mkdtempSync(path.join(out, ".work-"));
const cfgFor = (dir: string) => loadConfig({
  dataDir: dir, dbFile: path.join(dir, "ignite.db"), backupDir: path.join(dir, "backups"), uploadsDir: path.join(out, "uploads"),
  adminUsername: "admin", adminPassword: "admin-pass-123", origins: [], sessionSecret: "s", webDir: "/nonexistent", soffice: "", backupIntervalMs: 0,
});
const T0 = 1_760_000_000_000;

/** Scores like the archive tests: deterministic, varied, some ties. */
function fill(repo: any, tag: string, o: { jurors?: number; teams?: number; partial?: boolean; files?: (teamId: number, i: number) => void } = {}) {
  const db = repo.db;
  const teams = repo.teams();
  const n = Math.min(o.teams ?? 4, teams.length);
  const names = [`Pycore ${tag}`, `Tusi Lab ${tag}`, `Əkinçi AI ${tag}`, `Qala ${tag}`, `Xəzər ${tag}`, `Bulud ${tag}`];
  for (let i = 0; i < n; i++) db.prepare("UPDATE teams SET name=?, project=?, entry_score=? WHERE id=?").run(names[i], `Layihə ${i + 1}`, 40 - i * 3 + (i === 2 ? 0.5 : 0), teams[i].id);
  const crit = repo.criteria();
  const jurors = Array.from({ length: o.jurors ?? 3 }, (_, i) => repo.createUser("juror", `${tag}-j${i}`, `Münsif ${tag} ${i + 1}`, "x"));
  jurors.forEach((j: any) => repo.createInvite(j.id, `hash-${tag}-${j.id}`, 3600_000));
  let k = 0;
  for (const j of jurors) for (const t of teams.slice(0, n)) {
    k++;
    const values: Record<string, number> = Object.fromEntries(crit.map((c: any, ci: number) => [c.key, Math.max(1, Math.min(c.maxScore, ((k * 7 + ci * 3) % c.maxScore) + 1))]));
    if (o.partial && k === 2) delete values[crit[crit.length - 1].key];
    repo.upsertScore(j.id, t.id, values, null, `qeyd ${k}`, ["Güclü komanda"]);
    if (repo.recordScore) repo.recordScore("submit", j.id, t.id, values, null, `qeyd ${k}`, ["Güclü komanda"]);
    repo.audit(j.id, "score.submit", { teamId: t.id, values, total: null, note: `qeyd ${k}`, tags: ["Güclü komanda"] });
  }
  o.files?.(teams[0].id, 0);
  o.files?.(teams[1].id, 1);
}

const addFiles = (trepo: any, tag: string) => (teamId: number, i: number) => {
  const stored = `pres-${tag}-${i}`.padEnd(37, "0") + ".pdf";
  trepo.addFile({ teamId, kind: "presentation", stored, origName: `${tag}-${i}.pdf`, ext: "pdf", size: 10, pages: 2, conv: null, by: "team" });
  if (i === 0) fs.writeFileSync(path.join(out, "uploads", stored), "%PDF-1.4\n1 0 obj << /Type /Page >>\n%%EOF\n"); // the second file is missing
};

/** v3 / v6 by plain SQL (no release writer needed): raw rows as those schemas held them. */
function sqlFixture(v: 3 | 6, file: string) {
  const db = openDb(file, { upTo: v });
  const ins = (sql: string, ...a: unknown[]) => db.prepare(sql).run(...a);
  ins(`INSERT INTO event (id, name, date, include_entry, entry_max${v >= 6 ? ", product, reveal_top" : ""}) VALUES (1, ?, '12.05.2025', 1, 50${v >= 6 ? ", 'DemoDay', 3" : ""})`, v >= 6 ? "Ignite" : "Ignite Demo Day");
  ins("INSERT INTO users (id, role, username, display_name, password_hash, active, created_at) VALUES (1, 'admin', 'admin', 'Koordinator', 'not-a-hash', 1, ?)", T0);
  const crit = [["teqdimat", "Təqdimat qabiliyyəti", 5], ["komanda", "Komandanın qabiliyyəti", 10], ["biznes", "Biznes Model", 10], ["mehsul_bazar", "Məhsul-Bazar uyğunluğu", 10], ["bazar", "Bazar", 10], ["tesir", "Təsir qabiliyyəti", 5]] as const;
  crit.forEach(([k, n, m], i) => ins("INSERT INTO criteria (id, order_index, key, name, weight, max_score) VALUES (?, ?, ?, ?, ?, ?)", i + 1, i, k, n, m, m));
  const teams = ["Alfa", "Beta", "Qamma", "Delta", "Epsilon"];
  teams.forEach((t, i) => ins("INSERT INTO teams (id, order_index, name, project, active, entry_score) VALUES (?, ?, ?, ?, ?, ?)", i + 1, i, t, `Layihə ${t}`, i === 4 ? 0 : 1, [41.5, 38, 45, 38, 30][i] + (v >= 6 ? 1 : 0)));
  for (let j = 1; j <= 4; j++) ins("INSERT INTO users (id, role, username, display_name, password_hash, active, created_at) VALUES (?, 'juror', ?, ?, 'x', ?, ?)", 10 + j, `j${j}`, `Münsif ${j}`, j === 4 ? 0 : 1, T0);
  let id = 0;
  for (let j = 1; j <= 4; j++) for (let t = 1; t <= 5; t++) {
    if (j === 3 && t === 2) continue; // never scored
    const values: Record<string, number> = Object.fromEntries(crit.map(([k, , m], ci) => [k, Math.max(1, Math.min(m, ((j * 5 + t * 3 + ci) % m) + 1))]));
    if (j === 2 && t === 3) delete values.bazar; // incomplete
    const at = T0 + v * 86_400_000 + (++id) * 60_000;
    ins(`INSERT INTO scores (id, juror_id, team_id, values_json, total, note, created_at, updated_at${v >= 4 ? ", tags_json" : ""}) VALUES (?, ?, ?, ?, NULL, ?, ?, ?${v >= 4 ? ", '[\"Güclü komanda\"]'" : ""})`, id, 10 + j, t, JSON.stringify(values), `qeyd ${id}`, at, at);
    ins("INSERT INTO audit_log (actor_id, action, payload_json, created_at) VALUES (?, 'score.submit', ?, ?)", 10 + j, JSON.stringify({ teamId: t, values, total: null, note: `qeyd ${id}` }), at);
  }
  // Alfa and Delta tie on everything but the order (shared rank in the old app)
  ins("UPDATE scores SET values_json = (SELECT values_json FROM scores WHERE juror_id = 11 AND team_id = 1) WHERE team_id = 4 AND juror_id = 11");
  if (v >= 6) {
    ins("UPDATE event SET reveal_enabled = 1, reveal_step = 2, reveal_snapshot = ?, final_order_json = ? WHERE id = 1",
      JSON.stringify({ createdAt: T0, maxTotal: 100, entries: [{ teamId: 3, name: "Qamma", project: "", rank: 1, avg: 81.5, n: 3 }, { teamId: 1, name: "Alfa", project: "", rank: 2, avg: 79, n: 3 }] }), JSON.stringify([3, 1, 2]));
  }
  db.close();
}

async function legacyFixture(v: 7 | 8 | 9 | 10 | 11, file: string) {
  const dir = fs.mkdtempSync(path.join(tmp, `v${v}-`));
  const cfg = cfgFor(dir);
  const db = openDb(file, { upTo: v });
  const tag = `v${v}`;
  if (v <= 8) {
    const repo = new L8.r.Repo(db);
    await L8.b.ensureBaseline(repo, cfg);
    fill(repo, tag, { jurors: 3, partial: true, files: v === 8 ? addFiles(new L8.t.TeamRepo(db, "s"), tag) : undefined });
    db.prepare("UPDATE event SET name='Ignite', product='DemoDay', include_entry=1 WHERE id=1").run();
  } else if (v === 9) {
    const repo = new L9.r.Repo(db, 1, "root");
    await L9.b.ensureBaseline(repo, cfg);
    fill(repo, tag, { files: addFiles(new L9.t.TeamRepo(db, "s", 1), tag) });
    db.prepare("UPDATE event SET name='TechConnect', product='Hakaton', include_entry=1 WHERE org_id=1").run();
    db.prepare("INSERT INTO orgs (id, slug, name, created_at) VALUES (2, 'beta', 'Beta', 1700000000000)").run();
    const beta = new L9.r.Repo(db, 2, "beta");
    L9.b.seedOrgEvent(beta, cfg, "Beta");
    ["A", "B", "C", "D"].forEach(n => beta.addTeam(n, ""));
    fill(beta, "beta", { jurors: 2 });
    beta.createUser("admin", "beta-coord", "Beta Koordinator", await L9.b.hashPassword("legacy-pass-123"));
    db.prepare("UPDATE users SET is_root = 0 WHERE username = 'beta-coord'").run();
  } else {
    const L = v === 10 ? L10 : L11;
    await L.b.ensureBaseline(db, cfg);
    const repo = new L.r.Repo(db, 1, "root");
    fill(repo, tag, { files: addFiles(new L.t.TeamRepo(db, "s", 1, repo.eventId), tag) });
    db.prepare("UPDATE event SET name='Ignite', product='DemoDay', include_entry=1 WHERE org_id=1").run();
    if (v === 11) {
      const now = T0 + 86_400_000;
      const row = db.prepare("SELECT * FROM event WHERE org_id = 1").get();
      db.prepare("UPDATE events SET status='archived', archived_at=?, settings_json=?, stats_json='{}', name='Ignite DemoDay' WHERE id=?").run(now, JSON.stringify(row), repo.eventId);
      db.prepare("INSERT INTO events (org_id, name, status, created_at) VALUES (1, 'TechConnect Hakaton', 'active', ?)").run(now);
      db.prepare("UPDATE event SET name='TechConnect', product='Hakaton', current_team_id=NULL, include_entry=0 WHERE org_id=1").run();
      const tc = new L11.r.Repo(db, 1, "root");
      tc.addCriterion({ key: "tc", name: "Texniki həll", description: "", maxScore: 10 });
      ["TC Bir", "TC İki", "TC Üç"].forEach(n => tc.addTeam(n, ""));
      fill(tc, "tc", { teams: 3, jurors: 2 });
    }
  }
  db.close();
}

/** v16 with the current code: two orgs, archived + active programs, a coordinator with a real argon2 hash, a team link. */
async function currentFixture(file: string) {
  const dir = fs.mkdtempSync(path.join(tmp, "v16-"));
  const cfg = cfgFor(dir);
  const db = openDb(file);
  await ensureBaseline(db, cfg);
  const root = new Repo(db, 1, "root");
  fill(root, "ig", { jurors: 4, partial: true, files: addFiles(new TeamRepo(db, "s", 1, root.eventId), "ig") });
  db.prepare("UPDATE event SET name='Ignite DemoDay', product='', include_entry=1 WHERE org_id=1").run();
  // archive it like "Yeni proqram yarat" does, with a frozen reveal
  const ar = new Repo(db, 1, "root");
  ar.setReveal({ enabled: true, step: 3, snapshot: revealSnapshot(ar, cfg) });
  const now = T0 + 86_400_000;
  const row = db.prepare("SELECT * FROM event WHERE org_id = 1").get();
  db.prepare("UPDATE events SET status='archived', archived_at=?, settings_json=?, stats_json='{}', name='Ignite DemoDay' WHERE id=?").run(now, JSON.stringify(row), ar.eventId);
  db.prepare("INSERT INTO events (org_id, name, status, created_at) VALUES (1, 'TechConnect Hakaton', 'active', ?)").run(now);
  db.prepare("UPDATE event SET name='TechConnect Hakaton', current_team_id=NULL, include_entry=0, reveal_enabled=0, reveal_step=0, reveal_snapshot=NULL WHERE org_id=1").run();
  const tc = new Repo(db, 1, "root");
  for (const c of ar.criteria()) tc.addCriterion({ key: c.key, name: c.name, description: c.description, maxScore: c.maxScore });
  ["TC Bir", "TC İki", "TC Üç", "TC Dörd"].forEach(n => tc.addTeam(n, ""));
  fill(tc, "tc", { teams: 4, jurors: 3 });
  // a deleted team leaves a history marker; an update leaves old -> new
  const extra = tc.addTeam("Silinən", "");
  tc.recordRemoval("team.delete", null, 2, { teamId: extra.id, teamName: "Silinən" });
  tc.deleteTeam(extra.id);
  const j0 = tc.jurors()[0];
  const t0 = tc.teams()[0];
  const crit = tc.criteria();
  const vals = Object.fromEntries(crit.map((c: any) => [c.key, c.maxScore]));
  tc.upsertScore(j0.id, t0.id, vals, null, "dəyişdi", []);
  tc.recordScore("update", j0.id, t0.id, vals, null, "dəyişdi", []);
  // second org with its own coordinator (argon2 hash from the app) and a team link
  db.prepare("INSERT INTO orgs (id, slug, name, created_at) VALUES (2, 'idda', 'IDDA', ?)").run(T0);
  const idda = seedOrgEvent(db, 2, "idda", cfg, "IDDA Hakaton 2026");
  ["Kod 1", "Kod 2", "Kod 3"].forEach(n => idda.addTeam(n, ""));
  fill(idda, "idda", { teams: 3, jurors: 3 });
  idda.createUser("admin", "idda-coord", "IDDA Koordinator", await hashPassword("legacy-pass-123"));
  const link = new TeamRepo(db, "s", 2, idda.eventId).issueLink(idda.teams()[0].id);
  db.close();
  return { teamCode: link.code };
}

const files: Record<string, unknown> = {};
sqlFixture(3, path.join(out, "v3.db"));
sqlFixture(6, path.join(out, "v6.db"));
for (const v of [7, 8, 9, 10, 11] as const) await legacyFixture(v, path.join(out, `v${v}.db`));
const cur = await currentFixture(path.join(out, "v16.db"));
files["v16.db"] = { teamCode: cur.teamCode, coordinator: "idda-coord", password: "legacy-pass-123" };

// What the Node app shows: open a COPY with the current code (it migrates the copy) and rank every program.
const expected: Record<string, unknown> = {};
for (const f of ["v3.db", "v6.db", "v7.db", "v8.db", "v9.db", "v10.db", "v11.db", "v16.db"]) {
  const copy = path.join(tmp, `copy-${f}`);
  fs.copyFileSync(path.join(out, f), copy);
  const raw = new Database(path.join(out, f), { readonly: true });
  const schema = raw.pragma("user_version", { simple: true });
  raw.close();
  const db = openDb(copy);
  const cfg = cfgFor(tmp);
  const progs: Record<string, unknown> = {};
  for (const o of db.prepare("SELECT id, slug FROM orgs ORDER BY id").all() as Array<{ id: number; slug: string }>) {
    for (const e of db.prepare("SELECT id FROM events WHERE org_id = ? ORDER BY id").all(o.id) as Array<{ id: number }>) {
      const repo = new Repo(db, o.id, o.slug, e.id);
      const r = adminResults(repo, cfg).results;
      progs[`${o.slug}:${e.id}`] = r.ranking.map((x: any) => ({ name: x.team.name, rank: x.rank, score: x.score, demo: x.demo, entry: x.entry, n: x.n }));
    }
  }
  const counts = Object.fromEntries(["teams", "criteria", "scores", "score_history"].map(t => [t, (db.prepare(`SELECT COUNT(*) n FROM ${t}`).get() as { n: number }).n]));
  db.close();
  expected[f] = { schema, programs: progs, counts, ...(files[f] as object ?? {}) };
}
fs.writeFileSync(path.join(out, "expected.json"), JSON.stringify(expected, null, 1));
fs.rmSync(tmp, { recursive: true, force: true });
console.log(`fixtures written to ${out}`);
