// munsif.im DemoDay end-to-end walk (F2 DemoDay, branch f2-demoday):
// coordinator creates the DemoDay, teams, judges (QR links) -> a judge signs in
// with the QR link on a 390 px phone and scores (also offline: the outbox sends
// it later) -> the team signs in with its link and uploads a PDF -> live panel,
// stage / timer / speaker / reveal screens (no visible controls, clicker turns
// slides) -> results reveal -> exports. Fails on console errors or 5xx.
//
// Usage (server on BASE with a freshly seeded DB):
//   DEMO_PASSWORD=... node tools/e2e-demoday.cjs
// Env: BASE (default http://127.0.0.1:3220), SHOTS (default ../munsifim-ops/shots-dd)
const path = require("path");
const fs = require("fs");
const puppeteer = require(process.env.PUPPETEER_CORE || "/home/hermes/.hermes/tools/shotkit/node_modules/puppeteer-core");
const CHROME = process.env.CHROME || "/home/hermes/.hermes/tools/chromium-1208/chrome-linux64/chrome";
const BASE = process.env.BASE || "http://127.0.0.1:3200";
const SHOTS = process.env.SHOTS || path.resolve(__dirname, "../../munsifim-ops/shots-dd");
const DEMO = process.env.DEMO_PASSWORD;
if (!DEMO) {
  console.error("DEMO_PASSWORD is required");
  process.exit(2);
}
fs.mkdirSync(SHOTS, { recursive: true });
for (const f of fs.readdirSync(SHOTS)) if (f.endsWith(".png")) fs.unlinkSync(path.join(SHOTS, f));

const problems = [];
const notes = [];
let shotNo = 0;
let expect4xx = false;
let offlineWindow = false; // judge 1 is offline on purpose: network errors are expected

function attach(page, label) {
  page.on("console", (m) => {
    if (m.type() !== "error") return;
    if (expect4xx && /status of 4\d\d/.test(m.text())) return;
    if (offlineWindow && label === "judge1" && /ERR_INTERNET_DISCONNECTED|WebSocket|Failed to fetch|ERR_NAME|net::/.test(m.text())) return;
    problems.push(`[${label}] console: ${m.text()} @ ${page.url()}`);
  });
  page.on("pageerror", (e) => problems.push(`[${label}] pageerror: ${e.message} @ ${page.url()}`));
  page.on("response", (r) => {
    if (r.status() >= 500) problems.push(`[${label}] HTTP ${r.status()} ${r.url()}`);
  });
  return page;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function settle(page) {
  await page.waitForNetworkIdle({ idleTime: 300, timeout: 15000 }).catch(() => {});
}

async function shot(page, name, { full = true } = {}) {
  await page.bringToFront();
  const vp = page.viewport();
  const file = path.join(SHOTS, `${String(++shotNo).padStart(2, "0")}-${name}-${vp.width}.png`);
  await page.screenshot({ path: file, fullPage: full });
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  if (overflow > 1) problems.push(`[layout] ${name} @${vp.width}: horizontal overflow ${overflow}px`);
  const text = await page.evaluate(() => document.body.innerText);
  for (const bad of ["\u2014", "\u2013", " \u00b7 ", "\u201c", "\u201d"]) {
    if (text.includes(bad)) problems.push(`[copy] ${name} contains ${JSON.stringify(bad)}`);
  }
  if (text.split("\n").some((l) => l.trim() === "?")) problems.push(`[i18n] missing key on ${name}`);
  return file;
}

async function go(page, url) {
  const res = await page.goto(BASE + url, { waitUntil: "networkidle0", timeout: 30000 });
  await settle(page);
  if (res && res.status() >= 500) problems.push(`${url} status ${res.status()}`);
  return res;
}

/** JSON call with the page's cookies (same origin). */
async function api(page, method, url, body) {
  return page.evaluate(
    async (method, url, body) => {
      const r = await fetch(url, {
        method,
        headers: body ? { "content-type": "application/json" } : {},
        body: body ? JSON.stringify(body) : undefined,
      });
      const t = await r.text();
      let j = null;
      try { j = JSON.parse(t); } catch { j = t; }
      return { status: r.status, body: j, type: r.headers.get("content-type") };
    },
    method,
    url,
    body ?? null,
  );
}

async function must(page, method, url, body) {
  const r = await api(page, method, url, body);
  if (r.status >= 400) problems.push(`[api] ${method} ${url} -> ${r.status} ${JSON.stringify(r.body)}`);
  return r.body;
}

/** A small valid 3-page PDF (built by hand; pdf.js renders it). */
function makePdf() {
  const objs = [];
  const pages = [1, 2, 3];
  objs.push("<< /Type /Catalog /Pages 2 0 R >>");
  objs.push(`<< /Type /Pages /Kids [${pages.map((_, i) => `${3 + i * 2} 0 R`).join(" ")}] /Count ${pages.length} >>`);
  for (const n of pages) {
    const stream = `0.42 0.29 0.94 rg 0 0 960 540 re f 1 1 1 rg BT /F1 72 Tf 80 300 Td (Pycore slayd ${n}) Tj ET BT /F1 28 Tf 80 220 Td (DemoDay e2e test) Tj ET`;
    objs.push(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] /Resources << /Font << /F1 ${3 + pages.length * 2} 0 R >> >> /Contents ${4 + (n - 1) * 2} 0 R >>`);
    objs.push(`<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`);
  }
  objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
  let out = "%PDF-1.4\n";
  const offs = [];
  objs.forEach((o, i) => {
    offs.push(out.length);
    out += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const x = out.length;
  out += `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n${offs.map((o) => String(o).padStart(10, "0") + " 00000 n \n").join("")}`;
  out += `trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${x}\n%%EOF\n`;
  const f = path.join(require("os").tmpdir(), `dd-e2e-${process.pid}.pdf`);
  fs.writeFileSync(f, out, "latin1");
  return f;
}

/** Every button/link/input on a projector screen must be invisible. */
async function noControls(page, name) {
  const visible = await page.evaluate(() =>
    [...document.querySelectorAll("button, a, input, select, textarea")]
      .filter((e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }))
      .map((e) => e.outerHTML.slice(0, 80)),
  );
  if (visible.length) problems.push(`[screen] ${name}: visible controls ${JSON.stringify(visible)}`);
  else notes.push(`${name}: 0 visible controls`);
}

(async () => {
  const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ["--no-sandbox", "--autoplay-policy=no-user-gesture-required"], protocolTimeout: 120000 });
  const pdf = makePdf();
  try {
    // ---------- coordinator: create the DemoDay ----------
    const coordCtx = await browser.createBrowserContext();
    const coord = attach(await coordCtx.newPage(), "coord");
    await coord.setViewport({ width: 1440, height: 900 });
    await go(coord, "/login");
    await coord.type('input[name="username"]', "koordinator");
    await coord.type('input[name="password"]', DEMO);
    await Promise.all([coord.waitForNavigation({ waitUntil: "networkidle0" }), coord.click('button[type="submit"]')]);
    expect4xx = true; // the gate asks the API first (404 not_enabled)
    await go(coord, "/demoday");
    await coord.waitForSelector(".dd-gate", { timeout: 15000 });
    await shot(coord, "setup-gate");
    await coord.type("#dd-ename", "Payız DemoDay");
    await coord.click(".dd-gate button[type=submit]");
    await coord.waitForSelector(".dd-tabs", { timeout: 15000 });
    expect4xx = false;
    await settle(coord);
    const st0 = await must(coord, "GET", "/dd/api/admin/state");
    const slug = st0.org_slug;
    if (st0.criteria.length !== 6) problems.push(`default criteria ${st0.criteria.length}`);
    if (st0.criteria.reduce((a, c) => a + c.max_score, 0) !== 50) problems.push("default criteria do not sum to 50");
    await must(coord, "POST", "/dd/api/admin/settings", { upload_deadline: Date.now() + 2 * 86400e3 + 3 * 3600e3 + 125e3, date: "28.11.2026" });
    // teams
    const teamNames = [["Pycore", "Ağıllı enerji sayğacı", 41.5], ["Tusi Lab", "Məktəb üçün robot dəsti", 38], ["Əkinçi AI", "Torpaq analizi", 44], ["Qala Tech", "Turizm bələdçisi", 36]];
    for (const [name, project, entry] of teamNames) await must(coord, "POST", "/dd/api/admin/teams/save", { name, project, entry_score: entry });
    await go(coord, "/demoday");
    await coord.evaluate(() => [...document.querySelectorAll(".dd-tab")].find((b) => b.textContent.includes("Meyar")).click());
    await sleep(300);
    await shot(coord, "setup-criteria");
    await coord.evaluate(() => [...document.querySelectorAll(".dd-tab")].find((b) => b.textContent.includes("Komanda")).click());
    await sleep(300);
    // team link through the UI
    await coord.evaluate(() => [...document.querySelectorAll(".dd-table button")].find((b) => b.textContent.includes("Link yarat")).click());
    await coord.waitForSelector(".dd-linkbox .dd-qr svg", { timeout: 10000 });
    const teamLink = await coord.$eval(".dd-linkbox .dd-mono", (e) => e.textContent.trim());
    await shot(coord, "setup-teams");
    // judges: one through the UI, two more by API
    await coord.evaluate(() => [...document.querySelectorAll(".dd-tab")].find((b) => b.textContent.includes("Münsif")).click());
    await sleep(300);
    await coord.click(".dd-inline-form button[type=submit]");
    await coord.waitForSelector(".dd-invite .dd-qr svg", { timeout: 10000 });
    const inv1 = await coord.$eval(".dd-invite .dd-mono", (e) => e.textContent.trim());
    const inv2 = (await must(coord, "POST", "/dd/api/admin/jurors/add", { name: "Rauf Məmmədov", ttl_h: 72 })).link;
    const inv3 = (await must(coord, "POST", "/dd/api/admin/jurors/add", { name: "Nigar Əliyeva" })).link;
    await shot(coord, "setup-jurors");

    // ---------- team: link sign-in, PDF upload ----------
    const teamCtx = await browser.createBrowserContext();
    const team = attach(await teamCtx.newPage(), "team");
    await team.setViewport({ width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
    await team.goto(teamLink.replace(/^https?:\/\/[^/]+/, BASE), { waitUntil: "networkidle0" });
    await team.waitForSelector(".dd-team .dd-jhead", { timeout: 15000 });
    const input = await team.waitForSelector("#dd-tup input[type=file]");
    await input.uploadFile(pdf);
    await team.waitForSelector(".dd-file a", { timeout: 20000 });
    await settle(team);
    await shot(team, "team-page");

    // ---------- judges ----------
    const judges = [];
    for (const [i, link] of [inv1, inv2, inv3].entries()) {
      const ctx = await browser.createBrowserContext();
      const p = attach(await ctx.newPage(), `judge${i + 1}`);
      await p.setViewport({ width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
      await p.goto(link.replace(/^https?:\/\/[^/]+/, BASE), { waitUntil: "networkidle0" });
      await p.waitForSelector("#dd-jname", { timeout: 15000 });
      if (i === 0) await shot(p, "judge-join");
      await p.$eval("#dd-jname", (e) => (e.value = ""));
      await p.type("#dd-jname", ["Aysel Quliyeva", "Rauf Məmmədov", "Nigar Əliyeva"][i]);
      await Promise.all([p.waitForNavigation({ waitUntil: "networkidle0" }), p.click("form button[type=submit]")]);
      await p.waitForSelector(".dd-score", { timeout: 15000 });
      judges.push(p);
    }
    // the QR works once
    {
      const ctx = await browser.createBrowserContext();
      const p = attach(await ctx.newPage(), "judge-reuse");
      expect4xx = true;
      await p.goto(inv1.replace(/^https?:\/\/[^/]+/, BASE), { waitUntil: "networkidle0" });
      await p.waitForSelector(".dd-card--warn", { timeout: 10000 }).catch(() => problems.push("[judge] used QR not refused"));
      expect4xx = false;
      await ctx.close();
    }

    // ---------- live panel: team 1 on stage, timer ----------
    const st1 = await must(coord, "GET", "/dd/api/admin/state");
    const teams = st1.teams;
    await go(coord, "/demoday/live");
    await coord.waitForSelector(".dd-order li button", { timeout: 15000 });
    await coord.click(".dd-order li:first-child button");
    await sleep(600);
    await coord.evaluate(() => [...document.querySelectorAll(".dd-tctl button")].find((b) => b.textContent.includes("Başlat")).click());
    await sleep(500);

    // ---------- judge 1 scores the team on stage through the UI ----------
    const j1 = judges[0];
    await j1.waitForFunction(() => document.querySelector(".dd-strip"), { timeout: 10000 }).catch(() => problems.push("[judge] stage strip missing"));
    const crit = st1.criteria;
    const pick = [4, 8, 9, 7, 8, 4];
    for (const [ci, c] of crit.entries()) {
      await j1.evaluate((ci, v) => {
        const fs = document.querySelectorAll(".dd-crit")[ci];
        [...fs.querySelectorAll(".dd-seg__b")].find((b) => b.textContent.trim() === String(v)).click();
      }, ci, Math.min(pick[ci], c.max_score));
      await sleep(60);
    }
    await shot(j1, "judge-scoring", { full: false });
    await j1.evaluate(() => [...document.querySelectorAll(".dd-score__foot button")].pop().click());
    await j1.waitForSelector(".dd-ok", { timeout: 10000 }).catch(() => problems.push("[judge] no confirmation after send"));
    await shot(j1, "judge-sent", { full: false });

    // offline: judge 1 scores team 2 without network; the outbox sends it later
    await j1.evaluate((name) => [...document.querySelectorAll(".dd-chip")].find((b) => b.textContent.includes(name)).click(), teams[1].name);
    await sleep(200);
    offlineWindow = true;
    await j1.setOfflineMode(true);
    for (const [ci, c] of crit.entries()) {
      await j1.evaluate((ci, v) => {
        const fs = document.querySelectorAll(".dd-crit")[ci];
        [...fs.querySelectorAll(".dd-seg__b")].find((b) => b.textContent.trim() === String(v)).click();
      }, ci, Math.min(3 + ci, c.max_score));
    }
    await j1.evaluate(() => [...document.querySelectorAll(".dd-score__foot button")].pop().click());
    await sleep(1500);
    if (!(await j1.$(".dd-banner--queue"))) problems.push("[outbox] no queued notice while offline");
    const queued = await j1.evaluate(() => JSON.parse(localStorage.getItem("dd.outbox.v1") || "[]").length);
    if (queued !== 1) problems.push(`[outbox] expected 1 queued op offline, got ${queued}`);
    await shot(j1, "judge-offline", { full: false });
    await j1.setOfflineMode(false);
    await j1.waitForFunction(() => JSON.parse(localStorage.getItem("dd.outbox.v1") || "[]").length === 0, { timeout: 20000 }).catch(() => problems.push("[outbox] not flushed after reconnect"));
    await sleep(1500);
    offlineWindow = false;
    notes.push(`outbox: 1 op queued offline, flushed after reconnect`);

    // judges 2 and 3 score everything by API (same op semantics; one op is sent twice)
    let sent = 0;
    for (const [ji, p] of judges.slice(1).entries()) {
      for (const [ti, t] of teams.entries()) {
        const values = Object.fromEntries(crit.map((c, ci) => [c.key, Math.max(1, Math.min(c.max_score, ((ji + 2) * 3 + ti * 2 + ci) % c.max_score + 1))]));
        const op = `e2e${ji}x${ti}x${Date.now().toString(36)}`;
        const r = await must(p, "POST", "/dd/api/juror/score", { team_id: t.id, values, note: "", tags: [], op_id: op });
        if (ti === 0) {
          const again = await must(p, "POST", "/dd/api/juror/score", { team_id: t.id, values, note: "", tags: [], op_id: op });
          if (!again.duplicate) problems.push("[ops] repeated op id was applied twice");
        }
        if (r) sent++;
      }
    }
    notes.push(`judges 2-3 sent ${sent} scores by API; a repeated op id was not applied twice`);
    // judge 1 changes the first score (history: old -> new)
    await j1.evaluate((name) => [...document.querySelectorAll(".dd-chip")].find((b) => b.textContent.includes(name)).click(), teams[0].name);
    await sleep(200);
    await j1.evaluate(() => {
      const fs = document.querySelectorAll(".dd-crit")[1];
      [...fs.querySelectorAll(".dd-seg__b")].find((b) => b.textContent.trim() === "10").click();
    });
    await j1.evaluate(() => [...document.querySelectorAll(".dd-score__foot button")].pop().click());
    await j1.waitForSelector(".dd-ok", { timeout: 10000 }).catch(() => problems.push("[judge] update not confirmed"));

    // ---------- projector screens ----------
    const scr = attach(await coordCtx.newPage(), "stage");
    await scr.setViewport({ width: 1920, height: 1080 });
    await go(scr, `/o/${slug}/stage`);
    await scr.waitForFunction(() => { const c = document.getElementById("dd-slide"); return c && c.width > 100 && c.style.visibility === "visible"; }, { timeout: 20000 }).catch(() => problems.push("[stage] slide not rendered"));
    await sleep(500);
    await noControls(scr, "stage");
    await shot(scr, "screen-stage", { full: false });
    // clicker: the coordinator's laptop turns the slide
    await scr.keyboard.press("ArrowRight");
    await sleep(800);
    const st2 = await must(coord, "GET", "/dd/api/admin/state");
    if (st2.stage.show.slide !== 2) problems.push(`[clicker] slide ${st2.stage.show.slide}, expected 2`);
    else notes.push("clicker ArrowRight on the stage screen -> slide 2 (synced through the server)");
    // last 5 seconds takeover
    await must(coord, "POST", "/dd/api/admin/timer/adjust", { set_remaining: 4.6 });
    await sleep(900);
    const take = await scr.evaluate(() => !!document.querySelector(".dd-takeover .dd-takeover__num"));
    if (!take) problems.push("[stage] last 5 seconds effect missing");
    await shot(scr, "screen-stage-last5", { full: false });
    // mouse move shows the two icons, they hide again
    await scr.mouse.move(900, 500);
    await sleep(200);
    const icons = await scr.evaluate(() => !document.querySelector(".dd-icons").hidden);
    if (!icons) problems.push("[stage] icons do not appear on mouse move");
    await sleep(2800);
    await noControls(scr, "stage after mouse idle");

    const tim = attach(await coordCtx.newPage(), "timer");
    await tim.setViewport({ width: 1920, height: 1080 });
    await must(coord, "POST", "/dd/api/admin/timer", { action: "qa" });
    await go(tim, `/o/${slug}/timer`);
    await sleep(1500);
    await noControls(tim, "timer");
    await shot(tim, "screen-timer-qa", { full: false });

    const spk = attach(await coordCtx.newPage(), "speaker");
    await spk.setViewport({ width: 1920, height: 1080 });
    await go(spk, `/o/${slug}/speaker`);
    await spk.waitForFunction(() => { const c = document.getElementById("dd-sp-cur"); return c && c.width > 100; }, { timeout: 20000 }).catch(() => problems.push("[speaker] slide not rendered"));
    await sleep(400);
    await noControls(spk, "speaker");
    await shot(spk, "screen-speaker", { full: false });

    // team sees that it is on stage; team 2 sees "you're next"
    await team.reload({ waitUntil: "networkidle0" });
    await team.waitForSelector(".dd-queue", { timeout: 10000 });
    await shot(team, "team-on-stage");

    // live panel
    await go(coord, "/demoday/live");
    await coord.waitForSelector(".dd-matrix", { timeout: 15000 });
    await sleep(500);
    await shot(coord, "live-panel");

    // phone remote
    const pult = attach(await coordCtx.newPage(), "pult");
    await pult.setViewport({ width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
    await go(pult, "/demoday/pult");
    await pult.waitForSelector(".dd-pult__clock", { timeout: 15000 });
    await shot(pult, "pult");

    // ---------- reveal ----------
    const rev = attach(await coordCtx.newPage(), "reveal");
    await rev.setViewport({ width: 1920, height: 1080 });
    await go(rev, `/o/${slug}/reveal`);
    await sleep(800);
    const before = await rev.evaluate(() => document.body.innerText);
    for (const t of teams) if (before.includes(t.name)) problems.push(`[reveal] ${t.name} visible before the coordinator allowed it`);
    await noControls(rev, "reveal");
    await shot(rev, "screen-reveal-wait", { full: false });
    await must(coord, "POST", "/dd/api/admin/reveal", { op: "enable" });
    const locked = await must(coord, "GET", "/dd/api/admin/state");
    if (!locked.locked) problems.push("[reveal] scoring not closed by the reveal");
    let steps = 0;
    for (;;) {
      const s = await must(coord, "GET", "/dd/api/admin/state");
      if (!s.reveal.next) break;
      await must(coord, "POST", "/dd/api/admin/reveal", { op: "next" });
      steps++;
      await sleep(1300);
      if (s.reveal.next.kind === "suspense" && s.reveal.next.rank === 1) await shot(rev, "screen-reveal-suspense", { full: false });
      if (steps > 30) break;
    }
    await sleep(1600);
    await shot(rev, "screen-reveal-done", { full: false });
    const finalState = await must(coord, "GET", "/dd/api/admin/state");
    const top = finalState.results.ranking.filter((r) => r.rank != null).map((r) => `${r.rank}. ${r.name} ${r.score}`);
    notes.push(`reveal: ${steps} steps; ranking ${top.join(", ")}`);
    const shown = await rev.evaluate(() => [...document.querySelectorAll(".dd-reveal__name")].map((e) => e.textContent));
    if (shown.length < Math.min(3, top.length)) problems.push(`[reveal] only ${shown.length} rows shown at the end`);

    // ---------- history, QR sheet, exports ----------
    for (const p of [scr, tim, spk, pult, rev]) await p.close();
    await coord.bringToFront();
    await go(coord, "/demoday/history");
    await coord.waitForSelector(".dd-history tbody tr", { timeout: 15000 });
    const changed = await coord.evaluate(() => document.querySelectorAll(".dd-hv.is-changed").length);
    if (!changed) problems.push("[history] no old -> new values shown");
    await shot(coord, "history");
    await go(coord, "/demoday/qr");
    await coord.waitForSelector(".dd-qrcard svg", { timeout: 15000 });
    await coord.emulateMediaType("print");
    await shot(coord, "qr-print");
    await coord.emulateMediaType("screen");
    for (const [url, type] of [["/dd/api/admin/results.xlsx", "spreadsheetml"], ["/dd/api/admin/history.xlsx", "spreadsheetml"], ["/dd/admin/results.html", "text/html"]]) {
      const r = await coord.evaluate(async (u) => { const x = await fetch(u); const b = await x.arrayBuffer(); return { s: x.status, t: x.headers.get("content-type"), n: b.byteLength }; }, url);
      if (r.s !== 200 || !(r.t || "").includes(type)) problems.push(`[export] ${url} -> ${r.s} ${r.t}`);
      else notes.push(`export ${url}: ${r.n} bytes`);
    }
    await go(coord, "/dd/admin/results.html");
    await shot(coord, "results-print");

    // Yekun sıra (final order): swap the first two in the UI, save, check the state, back to score order
    await go(coord, "/demoday/live");
    await coord.waitForSelector(".dd-matrix", { timeout: 15000 });
    const order0 = (await must(coord, "GET", "/dd/api/admin/state")).results.ranking.filter((t) => t.rank != null).map((t) => t.team_id);
    const clickBtn = async (text) => {
      const ok = await coord.evaluate((t) => {
        const b = [...document.querySelectorAll("button")].find((x) => x.textContent.trim() === t && !x.disabled);
        if (b) { b.scrollIntoView({ block: "center" }); b.click(); }
        return !!b;
      }, text);
      if (!ok) problems.push(`[final-order] button "${text}" not found`);
      await sleep(400);
    };
    await clickBtn("Sıranı dəyiş");
    await coord.evaluate(() => { const b = document.querySelectorAll(".dd-final--edit li")[1]?.querySelector("button"); b && b.click(); });
    await sleep(200);
    await shot(coord, "final-order-edit");
    await clickBtn("Sıranı yadda saxla");
    await sleep(800);
    const fo = (await must(coord, "GET", "/dd/api/admin/state")).final_order || [];
    if (fo[0] !== order0[1] || fo[1] !== order0[0]) problems.push(`[final-order] saved order ${JSON.stringify(fo)} from ${JSON.stringify(order0)}`);
    else notes.push(`final order: manual swap of places 1 and 2 saved, reveal follows it`);
    await clickBtn("Bal sırasına qaytar");
    await sleep(800);
    if ((await must(coord, "GET", "/dd/api/admin/state")).final_order) problems.push("[final-order] reset did not clear the order");

    // coordinator DemoDay pages in the app shell: tablet, phone, dark
    for (const [w, h] of [[1024, 900], [390, 844]]) {
      await coord.setViewport({ width: w, height: h });
      for (const [url, name, sel] of [["/demoday", "setup", ".dd-tabs"], ["/demoday/live", "live", ".dd-matrix"], ["/demoday/history", "history", ".dd-history"], ["/demoday/qr", "qr", ".dd-qrcard"]]) {
        await go(coord, url);
        await coord.waitForSelector(sel, { timeout: 15000 }).catch(() => problems.push(`[${name}] ${sel} missing @${w}`));
        await sleep(300);
        await shot(coord, `shell-${name}`);
      }
    }
    await coord.setViewport({ width: 1440, height: 900 });
    await coord.evaluate(() => (document.documentElement.dataset.theme = "dark"));
    await go(coord, "/demoday/live");
    await coord.evaluate(() => (document.documentElement.dataset.theme = "dark"));
    await coord.waitForSelector(".dd-matrix", { timeout: 15000 });
    await sleep(300);
    await shot(coord, "live-panel-dark");
    await coord.evaluate(() => delete document.documentElement.dataset.theme);

    // cross-org / role checks from the browser side
    expect4xx = true;
    const anon = attach(await (await browser.createBrowserContext()).newPage(), "anon");
    await go(anon, "/");
    const a1 = await api(anon, "GET", "/dd/api/admin/state");
    if (a1.status !== 401 && a1.status !== 403) problems.push(`[auth] anonymous admin state -> ${a1.status}`);
    const a2 = await api(judges[1], "GET", "/dd/api/admin/state");
    if (a2.status < 400) problems.push(`[auth] judge got the admin state`);
    const a3 = await api(anon, "GET", "/dd/api/o/no-such-org/state");
    if (a3.status !== 404) problems.push(`[auth] unknown org screen -> ${a3.status}`);
    expect4xx = false;
  } catch (e) {
    problems.push(`[fatal] ${e.stack || e}`);
  } finally {
    await browser.close();
  }
  console.log(notes.map((n) => `  ${n}`).join("\n"));
  console.log(`screenshots: ${shotNo} in ${SHOTS}`);
  if (problems.length) {
    console.log(`PROBLEMS (${problems.length}):\n${problems.join("\n")}`);
    process.exit(1);
  }
  console.log("e2e demoday: OK (0 console errors, 0 5xx)");
})();
