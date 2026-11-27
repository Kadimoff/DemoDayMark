// munsif.im end-to-end walk: logs in as participant, mentor, coordinator and
// root, visits every F1 screen, performs the main actions and takes
// screenshots at 1440 and 390 px. Fails on console errors or 5xx responses.
//
// Usage (server running on BASE, DB freshly seeded):
//   DEMO_PASSWORD=... ROOT_PASSWORD=... node tools/e2e.cjs
// Env: BASE (default http://127.0.0.1:3200), SHOTS (default ../munsifim-ops/shots),
//      PUPPETEER_CORE, CHROME (paths), ONLY_SHOTS=1 (skip mutations).
const path = require("path");
const fs = require("fs");
const puppeteer = require(process.env.PUPPETEER_CORE || "/home/hermes/.hermes/tools/shotkit/node_modules/puppeteer-core");
const CHROME = process.env.CHROME || "/home/hermes/.hermes/tools/chromium-1208/chrome-linux64/chrome";
const BASE = process.env.BASE || "http://127.0.0.1:3200";
const SHOTS = process.env.SHOTS || path.resolve(__dirname, "../../munsifim-ops/shots");
const DEMO = process.env.DEMO_PASSWORD;
const ROOTPW = process.env.ROOT_PASSWORD;
const ROOTUSER = process.env.ROOT_USERNAME || "root";
if (!DEMO || !ROOTPW) {
  console.error("DEMO_PASSWORD and ROOT_PASSWORD are required");
  process.exit(2);
}
fs.mkdirSync(SHOTS, { recursive: true });

const problems = [];
let expect4xx = false; // set around steps that provoke an intentional 4xx
let shotNo = 0;
const visited = [];

function attach(page, label) {
  page.on("console", (m) => {
    if (m.type() === "error" && expect4xx && /status of 4\d\d/.test(m.text())) return;
    if (m.type() === "error") problems.push(`[${label}] console: ${m.text()} @ ${page.url()}`);
  });
  page.on("pageerror", (e) => problems.push(`[${label}] pageerror: ${e.message} @ ${page.url()}`));
  page.on("response", (r) => {
    if (r.status() >= 500) problems.push(`[${label}] HTTP ${r.status()} ${r.url()}`);
  });
}

async function settle(page) {
  await page.waitForNetworkIdle({ idleTime: 300, timeout: 15000 }).catch(() => {});
  // wait until hydration finished (leptos removes nothing visible, so wait for wasm)
  await page.waitForFunction(() => !document.querySelector(".loading"), { timeout: 15000 }).catch(() => {});
}

async function shot(page, name) {
  for (const [w, h] of [[1440, 900], [390, 844]]) {
    await page.setViewport({ width: w, height: h, deviceScaleFactor: 1 });
    await new Promise((r) => setTimeout(r, 150));
    const file = path.join(SHOTS, `${String(++shotNo).padStart(2, "0")}-${name}-${w}.png`);
    await page.screenshot({ path: file, fullPage: true });
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    if (overflow > 1) problems.push(`[layout] ${name} @${w}: horizontal overflow ${overflow}px`);
  }
  await page.setViewport({ width: 1440, height: 900 });
}

async function visit(page, url, name, { shoot = true } = {}) {
  const res = await page.goto(BASE + url, { waitUntil: "networkidle0", timeout: 30000 });
  await settle(page);
  const status = res ? res.status() : 0;
  visited.push(`${name} ${url} -> ${status} (${page.url().replace(BASE, "")})`);
  if (status >= 500) problems.push(`[${name}] ${url} status ${status}`);
  const err = await page.$(".notice-error");
  if (err) problems.push(`[${name}] error box on ${url}: ${await page.evaluate((e) => e.textContent, err)}`);
  const text = await page.evaluate(() => document.body.innerText);
  for (const bad of ["\u2014", "\u2013", " \u00b7 ", "\u201c", "\u201d"]) {
    if (text.includes(bad)) problems.push(`[copy] ${url} contains ${JSON.stringify(bad)}`);
  }
  if (text.split("\n").some((l) => l.trim() === "?")) problems.push(`[i18n] missing key on ${url}`);
  if (shoot) await shot(page, name);
  return page;
}

async function login(page, user, pass, expectPath) {
  await page.goto(BASE + "/login", { waitUntil: "networkidle0" });
  await settle(page);
  await page.type('input[name="username"]', user);
  await page.type('input[name="password"]', pass);
  await Promise.all([
    page.waitForNavigation({ waitUntil: "networkidle0", timeout: 20000 }),
    page.click('button[type="submit"].btn-primary'),
  ]);
  await settle(page);
  if (!page.url().endsWith(expectPath)) problems.push(`[login] ${user} landed on ${page.url()} expected ${expectPath}`);
}

async function logout(page) {
  await Promise.all([page.waitForNavigation({ waitUntil: "networkidle0" }), page.click("form[action='/logout'] button")]);
}

async function clickText(page, selector, text) {
  const els = await page.$$(selector);
  for (const el of els) {
    const t = await page.evaluate((e) => e.textContent.trim(), el);
    if (t.includes(text)) {
      await el.evaluate((e) => e.scrollIntoView({ block: "center" }));
      await el.click();
      return true;
    }
  }
  return false;
}

(async () => {
  const browser = await puppeteer.launch({
    executablePath: CHROME,
    headless: true,
    args: ["--no-sandbox", "--disable-dev-shm-usage", "--lang=az"],
    protocolTimeout: 60000,
  });
  const mutate = !process.env.ONLY_SHOTS;
  try {
    // ---------- public ----------
    let page = await browser.newPage();
    attach(page, "public");
    page.setDefaultTimeout(20000);
    await visit(page, "/", "landing");
    // landing invite form -> /join/<CODE>
    await page.type("#giris input[name=code]", "demo2026");
    await Promise.all([page.waitForNavigation({ waitUntil: "networkidle0" }), page.click("#giris form button[type=submit]")]);
    if (!page.url().endsWith("/join/DEMO2026")) problems.push(`[landing] invite form went to ${page.url()}`);
    await visit(page, "/en", "landing-en", { shoot: false });
    await visit(page, "/login", "login");
    await visit(page, "/join/DEMO2026", "join", { shoot: true });
    // wrong password shows an error, not a 5xx
    await page.goto(BASE + "/login", { waitUntil: "networkidle0" });
    await settle(page);
    await page.type('input[name="username"]', "aysel.m");
    await page.type('input[name="password"]', "wrong-password");
    expect4xx = true;
    await page.click('button[type="submit"].btn-primary');
    await page.waitForSelector(".form-error", { timeout: 10000 }).catch(() => problems.push("[login] no error for wrong password"));
    await page.waitForNetworkIdle({ idleTime: 300 }).catch(() => {});
    expect4xx = false;
    await page.close();

    // ---------- participant ----------
    page = await browser.newPage();
    attach(page, "participant");
    page.setDefaultTimeout(20000);
    await login(page, "aysel.m", DEMO, "/home");
    await visit(page, "/home", "p-home");
    await visit(page, "/map", "p-map");
    // click the first unlocked node on the SVG map
    const nodeHref = await page.evaluate(() => {
      const a = document.querySelector(".kmap a.node.st-open, .kmap a.node.st-in_progress, .kmap a.node");
      return a ? a.getAttribute("href") : null;
    });
    if (!nodeHref) problems.push("[map] no clickable node");
    // find modules with open state for actions
    const openHrefs = await page.evaluate(() =>
      [...document.querySelectorAll(".kmap a.node.st-open, .kmap a.node.st-in_progress")].map((a) => a.getAttribute("href"))
    );
    await visit(page, nodeHref || "/map", "p-module");
    if (mutate) {
      for (const href of openHrefs) {
        await page.goto(BASE + href, { waitUntil: "networkidle0" });
        await settle(page);
        // mark every unmarked item
        const boxes = await page.$$(".items input[type=checkbox]:not(:checked):not([disabled])");
        for (const b of boxes) {
          await b.evaluate((e) => e.scrollIntoView({ block: "center" }));
          await b.click();
          await page.waitForNetworkIdle({ idleTime: 300 }).catch(() => {});
          await settle(page);
        }
        const quiz = await page.$("form.quiz");
        if (quiz) {
          const sets = await page.$$("fieldset.q");
          for (const fs_ of sets) {
            const r = await fs_.$("input[type=radio]");
            if (r) await r.click();
          }
          await page.click("form.quiz button[type=submit]");
          await page.waitForSelector("form.quiz .notice, .form-error", { timeout: 10000 }).catch(() => problems.push(`[quiz] no result on ${href}`));
          await shot(page, "p-quiz-result");
          break;
        }
        const finish = await page.$("button.btn-primary[type=button]:not([disabled])");
        if (finish) {
          await finish.click();
          await page.waitForNetworkIdle({ idleTime: 400 }).catch(() => {});
          await settle(page);
        }
      }
    }
    await visit(page, "/tasks", "p-tasks");
    const taskHref = await page.evaluate(() => {
      const rows = [...document.querySelectorAll(".tasklist .row")];
      const open = rows.find((r) => r.querySelector(".st-assigned, .st-in_progress, .st-revise"));
      return (open || rows[0]).querySelector("a").getAttribute("href");
    });
    await visit(page, taskHref, "p-task", { shoot: false });
    if (mutate) {
      const link = await page.$('input[name="link"]');
      const body = await page.$('textarea[name="body"]');
      if (link || body) {
        if (link) await page.type('input[name="link"]', "https://example.org/e2e-handin");
        if (body) await page.type('textarea[name="body"]', "E2E test təhvili: qısa nəticə.");
        await page.click("form.form button.btn-primary[type=submit]");
        await page.waitForFunction(() => document.querySelectorAll(".sub").length > 0 && !document.querySelector(".loading"), { timeout: 10000 }).catch(() => problems.push("[task] hand-in did not show"));
        await settle(page);
      } else {
        problems.push(`[task] no hand-in form on ${taskHref}`);
      }
    }
    await shot(page, "p-task");
    await visit(page, "/ranking", "p-ranking");
    await page.click('.tabs button:nth-child(2)');
    await shot(page, "p-ranking-teams");
    await visit(page, "/profile", "p-profile");
    await visit(page, "/team", "p-team");
    await visit(page, "/settings", "p-settings");
    // participant cannot open coordinator or review pages
    await page.goto(BASE + "/admin", { waitUntil: "networkidle0" });
    if (!page.url().endsWith("/home")) problems.push(`[guard] participant reached ${page.url()}`);
    await logout(page);
    await page.close();

    // ---------- mentor ----------
    page = await browser.newPage();
    attach(page, "mentor");
    page.setDefaultTimeout(20000);
    await login(page, "mentor.rauf", DEMO, "/review");
    await visit(page, "/review", "m-queue");
    const subHref = await page.evaluate(() => {
      const a = document.querySelector(".card .list a.row-main[href^='/review/']");
      return a ? a.getAttribute("href") : null;
    });
    if (!subHref) problems.push("[mentor] queue is empty");
    else {
      await visit(page, subHref, "m-review", { shoot: !mutate });
      if (mutate) {
        const selects = await page.$$("form select[id^=crit-]");
        for (const s of selects) {
          const max = await s.evaluate((e) => e.options[e.options.length - 1].value);
          await s.select(String(Math.max(0, Number(max) - 1)));
        }
        await page.type("form textarea", "E2E: yaxşı iş, rəqəmləri artırın.");
        await shot(page, "m-review");
        await clickText(page, "form .btnrow button", "Qəbul");
        await page.waitForFunction(() => document.body.innerText.includes("artıq yoxlanıb") || document.querySelector(".rv-accepted"), { timeout: 10000 }).catch(() => problems.push("[mentor] review not saved"));
        await settle(page);
        await shot(page, "m-review-done");
      }
    }
    if (mutate) {
      await page.goto(BASE + "/review", { waitUntil: "networkidle0" });
      await settle(page);
      if (await clickText(page, ".practical-item button", "Təsdiqlə")) {
        await page.waitForNetworkIdle({ idleTime: 400 }).catch(() => {});
      }
    }
    await visit(page, "/teams/1", "m-team", { shoot: false });
    await visit(page, "/ranking", "m-ranking", { shoot: false });
    // mentor must not see a team they are not assigned to (team 6)
    await page.goto(BASE + "/teams/6", { waitUntil: "networkidle0" });
    await settle(page);
    if (!(await page.$(".notice-error"))) problems.push("[mentor] could open a foreign team");
    await logout(page);
    await page.close();

    // ---------- coordinator ----------
    page = await browser.newPage();
    attach(page, "coordinator");
    page.setDefaultTimeout(20000);
    await login(page, "koordinator", DEMO, "/admin");
    await visit(page, "/admin", "c-dashboard");
    await visit(page, "/admin/map", "c-map-editor", { shoot: false });
    await page.evaluate(() => document.querySelector("details.moditem") && (document.querySelector("details.moditem").open = true));
    await shot(page, "c-map-editor");
    await visit(page, "/admin/tasks", "c-tasks");
    if (mutate) {
      await page.type('input[name="title"]', "E2E: Komanda retrospektivi");
      await page.type('textarea[name="description"]', "Həftənin nəticələri.");
      await page.click("form.form button.btn-primary[type=submit]");
      await page.waitForFunction(() => document.body.innerText.includes("E2E: Komanda retrospektivi"), { timeout: 10000 }).catch(() => problems.push("[coord] task not created"));
    }
    await visit(page, "/admin/people", "c-people");
    if (mutate) {
      await page.click("form.form button.btn-primary[type=submit]");
      await page.waitForSelector(".notice-ok code", { timeout: 10000 }).catch(() => problems.push("[coord] invite not created"));
    }
    await visit(page, "/admin/programs", "c-programs");
    await visit(page, "/teams/1", "c-team");
    if (mutate) {
      if (await clickText(page, ".gate button", "Qapını təsdiqlə")) {
        await page.waitForNetworkIdle({ idleTime: 400 }).catch(() => {});
      }
    }
    await visit(page, "/review", "c-review", { shoot: false });
    await visit(page, "/ranking", "c-ranking", { shoot: false });
    const csv = await page.evaluate(async (b) => {
      const r = await fetch(b + "/export/ranking.csv");
      return { status: r.status, text: await r.text() };
    }, BASE);
    if (csv.status !== 200 || !csv.text.includes("type,place,name")) problems.push(`[coord] csv export failed ${csv.status}`);
    await logout(page);
    await page.close();

    // ---------- root ----------
    page = await browser.newPage();
    attach(page, "root");
    page.setDefaultTimeout(20000);
    await login(page, ROOTUSER, ROOTPW, "/root");
    await visit(page, "/root", "r-root", { shoot: !mutate });
    if (mutate) {
      const slug = "e2e-" + Date.now().toString(36);
      await page.type('input[name="name"]', "E2E Test Təşkilatı");
      await page.type('input[name="slug"]', slug);
      await page.type('input[name="coord_name"]', "Test Koordinator");
      await page.type('input[name="coord_username"]', slug + "-coord");
      await page.type('input[name="coord_password"]', "e2e-" + Math.random().toString(36).slice(2, 12));
      await page.click("form.form button.btn-primary[type=submit]");
      await page.waitForFunction((s) => document.body.innerText.includes(s), { timeout: 10000 }, slug).catch(() => problems.push("[root] org not created"));
      await shot(page, "r-root");
    }
    await logout(page);
    await page.close();

    // ---------- invite registration ----------
    if (mutate) {
      page = await browser.newPage();
      attach(page, "join");
      await page.goto(BASE + "/join/DEMO2026", { waitUntil: "networkidle0" });
      await settle(page);
      const u = "e2e" + Date.now().toString(36);
      await page.type('input[name="full_name"]', "Test İştirakçı");
      await page.type('input[name="username"]', u);
      await page.type('input[name="password"]', "e2e-pass-" + u);
      await Promise.all([page.waitForNavigation({ waitUntil: "networkidle0", timeout: 20000 }), page.click("form button[type=submit]")]);
      if (!page.url().endsWith("/home")) problems.push(`[join] landed on ${page.url()}`);
      await page.close();
    }
  } catch (e) {
    problems.push("[fatal] " + (e && e.stack ? e.stack : e));
  } finally {
    await browser.close();
  }
  console.log("visited:\n  " + visited.join("\n  "));
  console.log(`screenshots: ${shotNo} in ${SHOTS}`);
  if (problems.length) {
    console.log("PROBLEMS:\n  " + problems.join("\n  "));
    process.exit(1);
  }
  console.log("E2E OK: 0 console errors, 0 5xx");
})();
