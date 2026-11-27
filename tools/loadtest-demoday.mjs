// DemoDay load test (F2 DemoDay, branch f2-demoday): 60 judges + 5 screens +
// 1 coordinator panel on the WebSocket, then
//   A) 30 stage changes from the coordinator: latency from the POST to every
//      client receiving the `stage` message (66 x 30 samples),
//   B) every judge scores every team at once: HTTP latency of the score POSTs
//      and the coordinator's `results` notification.
// Usage (server on BASE, seeded DB, DemoDay may or may not exist yet):
//   DEMO_PASSWORD=... node tools/loadtest-demoday.mjs
// Needs Node 22 and the `ws` package (WS_MODULE, default: DemoDayMark's copy).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const WebSocket = require(process.env.WS_MODULE || "/home/hermes/projects/DemoDayMark/node_modules/ws");
const BASE = process.env.BASE || "http://127.0.0.1:3220";
const JUDGES = Number(process.env.JUDGES || 60);
const SCREENS = Number(process.env.SCREENS || 5);
const ROUNDS = Number(process.env.ROUNDS || 30);
const PW = process.env.DEMO_PASSWORD;
if (!PW) {
  console.error("DEMO_PASSWORD is required");
  process.exit(2);
}
const ORIGIN = BASE;
const now = () => performance.now();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const pct = (xs, p) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length ? s[Math.min(s.length - 1, Math.ceil((p / 100) * s.length) - 1)] : NaN;
};
const stats = (xs) => ({ n: xs.length, p50: +pct(xs, 50).toFixed(1), p95: +pct(xs, 95).toFixed(1), p99: +pct(xs, 99).toFixed(1), max: +Math.max(...xs).toFixed(1) });

function cookieOf(res, name) {
  for (const c of res.headers.getSetCookie()) if (c.startsWith(`${name}=`)) return c.split(";")[0];
  return null;
}

async function call(method, path, cookie, body) {
  const r = await fetch(BASE + path, {
    method,
    headers: { origin: ORIGIN, cookie: cookie || "", ...(body ? { "content-type": "application/json" } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await r.text();
  let json = null;
  try { json = JSON.parse(text); } catch { json = text; }
  return { status: r.status, json, res: r };
}

async function must(method, path, cookie, body) {
  const r = await call(method, path, cookie, body);
  if (r.status >= 400) throw new Error(`${method} ${path} -> ${r.status} ${JSON.stringify(r.json)}`);
  return r;
}

function open(query, cookie) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(`${BASE.replace(/^http/, "ws")}/dd/ws?${query}`, { headers: { origin: ORIGIN, cookie: cookie || "" } });
    const c = { ws, waiters: [], hello: false, msgs: 0 };
    ws.on("message", (d) => {
      const m = JSON.parse(d.toString());
      c.msgs++;
      if (m.t === "hello") {
        c.hello = true;
        resolve(c);
      }
      for (const w of c.waiters.splice(0)) if (!w(m)) c.waiters.push(w);
    });
    ws.on("error", reject);
    setTimeout(() => reject(new Error(`no hello for ${query}`)), 10000);
  });
}

const waitFor = (c, pred) => new Promise((res) => c.waiters.push((m) => (pred(m) ? (res(now()), true) : false)));

(async () => {
  // coordinator session
  const login = await fetch(`${BASE}/api/login`, {
    method: "POST",
    headers: { origin: ORIGIN, "content-type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({ username: "koordinator", password: PW }),
    redirect: "manual",
  });
  const admin = cookieOf(login, "msid");
  if (!admin) throw new Error(`login failed: ${login.status}`);
  let st = await call("GET", "/dd/api/admin/state", admin);
  if (st.status === 404) {
    await must("POST", "/dd/api/admin/enable", admin, { name: "Yük testi" });
    st = await call("GET", "/dd/api/admin/state", admin);
  }
  if (st.json.locked) await must("POST", "/dd/api/admin/lock", admin, { locked: false });
  if (st.json.reveal?.enabled) await must("POST", "/dd/api/admin/reveal", admin, { op: "disable" });
  await must("POST", "/dd/api/admin/lock", admin, { locked: false });
  for (let i = st.json.teams.filter((t) => t.active).length; i < 6; i++) await must("POST", "/dd/api/admin/teams/save", admin, { name: `Yük komandası ${i + 1}`, project: "", entry_score: 30 + i });
  st = await must("GET", "/dd/api/admin/state", admin);
  const slug = st.json.org_slug;
  const teams = st.json.teams.filter((t) => t.active);
  const crit = st.json.criteria;

  // 60 judges with one-time QR links, redeemed like a phone would
  const t0 = now();
  const judges = [];
  for (let i = 0; i < JUDGES; i++) {
    const inv = (await must("POST", "/dd/api/admin/jurors/add", admin, { name: `Yük münsifi ${i + 1}` })).json;
    const code = inv.link.split("/j/")[1];
    const r = await must("POST", "/dd/api/j/redeem", "", { code, name: `Yük münsifi ${i + 1}` });
    judges.push({ cookie: cookieOf(r.res, "mjj") });
  }
  const setupMs = now() - t0;

  // WebSocket clients
  const tc = now();
  const clients = [];
  clients.push({ kind: "admin", c: await open("as=admin", admin) });
  for (let i = 0; i < SCREENS; i++) clients.push({ kind: "screen", c: await open(`o=${encodeURIComponent(slug)}`, "") });
  const jc = await Promise.all(judges.map((j) => open("as=juror", j.cookie)));
  jc.forEach((c) => clients.push({ kind: "judge", c }));
  const connectMs = now() - tc;

  // A) stage broadcasts
  const lat = { all: [], judge: [], screen: [], admin: [] };
  const postLat = [];
  for (let r = 0; r < ROUNDS; r++) {
    const team = teams[r % teams.length];
    const waits = clients.map((x) => waitFor(x.c, (m) => m.t === "stage" && m.stage.team && m.stage.team.id === team.id && m.stage.show.slide === 1).then((t) => ({ kind: x.kind, t })));
    const s = now();
    await must("POST", "/dd/api/admin/stage/team", admin, { team_id: team.id });
    postLat.push(now() - s);
    const got = await Promise.race([Promise.all(waits), sleep(5000).then(() => null)]);
    if (!got) throw new Error(`round ${r}: not every client got the stage message`);
    for (const g of got) {
      const ms = g.t - s;
      lat.all.push(ms);
      lat[g.kind].push(ms);
    }
    await sleep(100);
  }

  // B) every judge scores every team at once
  const adminWs = clients[0].c;
  let results = 0;
  adminWs.waiters.push(function count(m) {
    if (m.t === "results") results++;
    return false;
  });
  const scoreLat = [];
  const sb = now();
  let dup = 0;
  await Promise.all(
    judges.map(async (j, ji) => {
      for (const [ti, t] of teams.entries()) {
        const values = Object.fromEntries(crit.map((c, ci) => [c.key, ((ji + ti * 3 + ci) % c.max_score) + 1]));
        const op = `lt${ji}x${ti}x${Date.now().toString(36)}`;
        const s = now();
        const r = await must("POST", "/dd/api/juror/score", j.cookie, { team_id: t.id, values, note: "", tags: [], op_id: op });
        scoreLat.push(now() - s);
        if (ti === 0) {
          const again = await must("POST", "/dd/api/juror/score", j.cookie, { team_id: t.id, values, note: "", tags: [], op_id: op });
          if (again.json.duplicate) dup++;
        }
        if (!r.json.team_id) throw new Error("bad score answer");
      }
    }),
  );
  const scoreWall = now() - sb;
  await sleep(500);
  const fin = await must("GET", "/dd/api/admin/state", admin);
  const complete = fin.json.results.ranking.filter((r) => r.n >= JUDGES).length;

  const report = {
    base: BASE,
    clients: { judges: JUDGES, screens: SCREENS, admin: 1 },
    setup_ms: Math.round(setupMs),
    connect_ms: Math.round(connectMs),
    stage_broadcast_ms: { all: stats(lat.all), judges: stats(lat.judge), screens: stats(lat.screen), admin: stats(lat.admin), post: stats(postLat) },
    score_post_ms: { ...stats(scoreLat), wall_ms: Math.round(scoreWall), rps: +((scoreLat.length / scoreWall) * 1000).toFixed(1) },
    results_notifications: results,
    duplicate_ops_ignored: `${dup}/${JUDGES}`,
    teams_with_all_judges: `${complete}/${teams.length}`,
  };
  console.log(JSON.stringify(report, null, 1));
  for (const x of clients) x.c.ws.close();
  // clean up: the load-test judges stay inactive so they do not count in a real event
  for (const j of (await must("GET", "/dd/api/admin/state", admin)).json.jurors.filter((j) => j.name.startsWith("Yük münsifi"))) {
    await must("POST", "/dd/api/admin/jurors/delete", admin, { id: j.id });
  }
  if (dup !== JUDGES || complete !== teams.length) process.exit(1);
  process.exit(0);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
