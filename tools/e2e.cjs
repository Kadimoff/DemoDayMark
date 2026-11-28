// munsif.im end-to-end walk (F2): public pages, participant, mentor,
// coordinator and root. Every screen is captured at 1440, 1024 and 390 px in
// light and dark theme; each capture checks horizontal overflow. A large
// font pass (150 %) checks overflow at 360 and 390 px. Fails on console
// errors, 5xx responses, forbidden separators or missing i18n keys.
//
// Usage (server running on BASE, DB freshly seeded):
//   DEMO_PASSWORD=... ROOT_PASSWORD=... node tools/e2e.cjs
// Env: BASE (default http://127.0.0.1:3200), SHOTS (default ../munsifim-ops/shots),
//      PUPPETEER_CORE, CHROME (paths), ONLY_SHOTS=1 (skip mutations),
//      QUICK=1 (1440 + 390 light only).
const path = require("path");
const fs = require("fs");
const puppeteer = require(process.env.PUPPETEER_CORE || "/home/hermes/.hermes/tools/shotkit/node_modules/puppeteer-core");
const CHROME = process.env.CHROME || "/home/hermes/.hermes/tools/chromium-1208/chrome-linux64/chrome";
const BASE = process.env.BASE || "http://127.0.0.1:3200";
const SHOTS = process.env.SHOTS || path.resolve(__dirname, "../../munsifim-ops/shots");
const DEMO = process.env.DEMO_PASSWORD;
const ROOTPW = process.env.ROOT_PASSWORD;
const ROOTUSER = process.env.ROOT_USERNAME || "root";
const QUICK = !!process.env.QUICK;
if (!DEMO || !ROOTPW) {
  console.error("DEMO_PASSWORD and ROOT_PASSWORD are required");
  process.exit(2);
}
fs.mkdirSync(SHOTS, { recursive: true });

const problems = [];
let expect4xx = false; // set around steps that provoke an intentional 4xx
let shotNo = 0;
const visited = [];
const WIDTHS = QUICK ? [1440, 390] : [1440, 1024, 390];
const THEMES = QUICK ? ["light"] : ["light", "dark"];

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

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function settle(page) {
  await page.waitForNetworkIdle({ idleTime: 300, timeout: 15000 }).catch(() => {});
  await page.waitForFunction(() => !document.querySelector(".loading"), { timeout: 15000 }).catch(() => {});
}

async function overflow(page) {
  return page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
}

async function setTheme(page, theme) {
  await page.evaluate((t) => {
    document.documentElement.dataset.theme = t;
  }, theme);
}

async function shot(page, name) {
  for (const theme of THEMES) {
    await setTheme(page, theme);
    for (const w of WIDTHS) {
      await page.setViewport({ width: w, height: w > 500 ? 900 : 844, deviceScaleFactor: 1 });
      await sleep(120);
      const o = await overflow(page);
      // capture with a viewport as tall as the page: fixed elements (skip link,
      // phone tab bar) then sit where a user sees them instead of mid-page
      await page.evaluate(() => window.scrollTo(0, 0));
      const tall = await page.evaluate(() => document.documentElement.scrollHeight);
      await page.setViewport({ width: w, height: Math.max(w > 500 ? 900 : 844, Math.min(tall, 12000)), deviceScaleFactor: 1 });
      await sleep(80);
      const file = path.join(SHOTS, `${String(++shotNo).padStart(3, "0")}-${name}-${w}-${theme}.png`);
      await page.screenshot({ path: file, fullPage: true });
      if (o > 1) problems.push(`[layout] ${name} @${w} ${theme}: horizontal overflow ${o}px`);
    }
  }
  // Android large font: 150 % root size at 360 and 390 px
  await setTheme(page, "light");
  await page.evaluate(() => (document.documentElement.style.fontSize = "150%"));
  for (const w of [360, 390]) {
    await page.setViewport({ width: w, height: 800 });
    await sleep(120);
    const o = await overflow(page);
    if (o > 1) {
      problems.push(`[font150] ${name} @${w}: horizontal overflow ${o}px`);
      await page.screenshot({ path: path.join(SHOTS, `x-font150-${name}-${w}.png`), fullPage: true });
    }
  }
  await page.evaluate(() => (document.documentElement.style.fontSize = ""));
  await page.evaluate(() => delete document.documentElement.dataset.theme);
  await page.setViewport({ width: 1440, height: 900 });
}

async function checkText(page, url) {
  const text = await page.evaluate(() => document.body.innerText);
  for (const bad of ["\u2014", "\u2013", " \u00b7 ", "\u201c", "\u201d", "__"]) {
    if (text.includes(bad)) problems.push(`[copy] ${url} contains ${JSON.stringify(bad)}`);
  }
  if (text.split("\n").some((l) => l.trim() === "?")) problems.push(`[i18n] missing key on ${url}`);
}

async function visit(page, url, name, { shoot = true, allowError = false } = {}) {
  const res = await page.goto(BASE + url, { waitUntil: "networkidle0", timeout: 30000 });
  await settle(page);
  const status = res ? res.status() : 0;
  visited.push(`${name} ${url} -> ${status} (${page.url().replace(BASE, "")})`);
  if (status >= 500) problems.push(`[${name}] ${url} status ${status}`);
  if (!allowError) {
    const err = await page.$(".notice-error");
    if (err) problems.push(`[${name}] error box on ${url}: ${await page.evaluate((e) => e.textContent, err)}`);
  }
  await checkText(page, url);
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
    page.click('.auth-form button[type="submit"]'),
  ]);
  await settle(page);
  if (!page.url().endsWith(expectPath)) problems.push(`[login] ${user} landed on ${page.url()} expected ${expectPath}`);
}

async function logout(page) {
  await page.setViewport({ width: 1440, height: 900 });
  await Promise.all([page.waitForNavigation({ waitUntil: "networkidle0" }), page.click(".sidebar form[action='/logout'] button")]);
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

async function waitIdle(page) {
  await page.waitForNetworkIdle({ idleTime: 400, timeout: 15000 }).catch(() => {});
  await settle(page);
}

(async () => {
  const browser = await puppeteer.launch({
    executablePath: CHROME,
    headless: true,
    args: ["--no-sandbox", "--disable-dev-shm-usage", "--lang=az"],
    protocolTimeout: 120000,
  });
  const mutate = !process.env.ONLY_SHOTS;
  let publicUrl = null;
  try {
    // ---------- public ----------
    let page = await browser.newPage();
    attach(page, "public");
    page.setDefaultTimeout(20000);
    await visit(page, "/", "landing");
    // screens tabs switch panels
    await page.click("#st-2");
    if (await page.$eval("#sp-2", (e) => e.hidden)) problems.push("[landing] screens tab did not switch");
    // landing invite form -> /join/<CODE>
    await page.type("#giris input[name=code]", "demo2026");
    await Promise.all([page.waitForNavigation({ waitUntil: "networkidle0" }), page.click("#giris form button[type=submit]")]);
    if (!page.url().endsWith("/join/DEMO2026")) problems.push(`[landing] invite form went to ${page.url()}`);
    await visit(page, "/en", "landing-en");
    const cta = await page.$eval(".hero__actions .btn--primary", (a) => a.getAttribute("href"));
    if (cta !== "/request") problems.push(`[landing] CTA goes to ${cta}`);
    await visit(page, "/login", "login");
    await visit(page, "/join/DEMO2026", "join");
    await visit(page, "/request", "request");
    if (mutate) {
      await page.type('input[name="name"]', "E2E Müraciət");
      await page.type('input[name="org_name"]', "E2E Universiteti");
      await page.type('input[name="email"]', "e2e@example.org");
      await page.type('textarea[name="message"]', "Payız kohortu, 40 iştirakçı.");
      await page.click('.auth-form button[type="submit"]');
      await page.waitForSelector(".empty", { timeout: 10000 }).catch(() => problems.push("[request] no confirmation"));
      await shot(page, "request-sent");
    }
    // wrong password shows an error, not a 5xx
    await page.goto(BASE + "/login", { waitUntil: "networkidle0" });
    await settle(page);
    await page.type('input[name="username"]', "aysel.m");
    await page.type('input[name="password"]', "wrong-password");
    expect4xx = true;
    await page.click('.auth-form button[type="submit"]');
    await page.waitForSelector(".form-error", { timeout: 10000 }).catch(() => problems.push("[login] no error for wrong password"));
    await page.waitForNetworkIdle({ idleTime: 300 }).catch(() => {});
    expect4xx = false;
    // unknown public board is a 404 page, not a 5xx
    expect4xx = true;
    const nf = await page.goto(BASE + "/o/nope/p/1/reytinq", { waitUntil: "networkidle0" });
    if (nf.status() !== 404) problems.push(`[public] unknown board status ${nf.status()}`);
    expect4xx = false;
    await page.close();

    // ---------- coordinator (first: turns the public board on) ----------
    page = await browser.newPage();
    attach(page, "coordinator");
    page.setDefaultTimeout(20000);
    await login(page, "koordinator", DEMO, "/panel");
    await visit(page, "/panel", "c-dashboard");
    await visit(page, "/panel/programs", "c-programs");
    if (mutate) {
      // edit the current programme: public leaderboard on
      const rows = await page.$$(".list__row");
      for (const r of rows) {
        if (await r.$(".badge--accent")) {
          const edit = await r.$("button.btn--ghost");
          await edit.click();
          break;
        }
      }
      await page.waitForSelector(".inline-edit input[name=public_leaderboard]");
      await shot(page, "c-program-edit");
      await page.click(".inline-edit input[name=public_leaderboard]");
      await page.click(".inline-edit button[type=submit]");
      await waitIdle(page);
      publicUrl = await page.evaluate(() => {
        const a = document.querySelector("a[href*='/reytinq']");
        return a ? a.getAttribute("href") : null;
      });
      if (!publicUrl) problems.push("[coord] public board link missing after enabling");
    }
    await visit(page, "/panel/map", "c-map-editor");
    // select a node, then drag it one column to the right and check it moved and persisted
    const node = await page.$(".ed-node");
    if (!node) problems.push("[editor] no nodes");
    else if (mutate) {
      const mid = await node.evaluate((e) => e.dataset.mid);
      const box = await node.boundingBox();
      const before = await node.evaluate((e) => e.style.left);
      await page.mouse.move(box.x + box.width / 2, box.y + 20);
      await page.mouse.down();
      for (let i = 1; i <= 8; i++) await page.mouse.move(box.x + box.width / 2 + i * 21, box.y + 20);
      await page.mouse.up();
      await waitIdle(page);
      await page.reload({ waitUntil: "networkidle0" });
      await settle(page);
      const after = await page.$eval(`.ed-node[data-mid="${mid}"]`, (e) => e.style.left);
      if (before === after) problems.push(`[editor] drag did not move node ${mid} (${before})`);
      // keyboard fallback: focus and press ArrowLeft moves it back
      await page.focus(`.ed-node[data-mid="${mid}"]`);
      await page.keyboard.press("ArrowLeft");
      await waitIdle(page);
      const back = await page.$eval(`.ed-node[data-mid="${mid}"]`, (e) => e.style.left);
      if (back !== before) problems.push(`[editor] arrow key did not move node back (${before} -> ${back})`);
      await page.click(`.ed-node[data-mid="${mid}"]`);
      await page.waitForSelector(".editor-panel .pos-pad");
      // open the quiz editor on a quiz item if there is one
      await shot(page, "c-map-editor-panel");
    }
    await visit(page, "/panel/tasks", "c-tasks");
    if (mutate) {
      await clickText(page, ".page-head button", "Tapşırıq");
      await page.waitForSelector('#h-newtask');
      await page.type('input[name="title"]', "E2E: Komanda retrospektivi");
      await page.type('textarea[name="description"]', "Həftənin nəticələri.");
      await shot(page, "c-task-new");
      await page.click("section.card form.settings button[type=submit]");
      await page.waitForFunction(() => document.body.innerText.includes("E2E: Komanda retrospektivi") && !document.querySelector("#h-newtask"), { timeout: 10000 }).catch(() => problems.push("[coord] task not created"));
      // edit it, then delete it (no hand-ins yet)
      const rows = await page.$$(".list__row");
      for (const r of rows) {
        if ((await r.evaluate((e) => e.textContent)).includes("E2E: Komanda retrospektivi")) {
          await (await r.$("button.btn--ghost")).click();
          await page.waitForSelector(".inline-edit input[name=title]");
          await page.$eval(".inline-edit input[name=title]", (e) => (e.value = ""));
          await page.type(".inline-edit input[name=title]", "E2E: Retrospektiv (düzəliş)");
          await page.click(".inline-edit button[type=submit]");
          await page.waitForFunction(() => document.body.innerText.includes("E2E: Retrospektiv (düzəliş)"), { timeout: 10000 }).catch(() => problems.push("[coord] task edit not saved"));
          break;
        }
      }
      for (const r of await page.$$(".list__row")) {
        if ((await r.evaluate((e) => e.textContent)).includes("E2E: Retrospektiv (düzəliş)")) {
          await (await r.$(".btn--quiet-danger")).click();
          await (await r.$(".btn--danger")).click();
          await page.waitForFunction(() => !document.body.innerText.includes("E2E: Retrospektiv (düzəliş)"), { timeout: 10000 }).catch(() => problems.push("[coord] task delete failed"));
          break;
        }
      }
      // rubric editor opens
      await clickText(page, "#h-rubrics ~ button, .card__head button", "Yeni rubrika");
      await page.waitForSelector(".rubric-editor").catch(() => problems.push("[coord] rubric editor did not open"));
      await shot(page, "c-rubric-editor");
    }
    await visit(page, "/panel/people", "c-people");
    if (mutate) {
      await page.click("#invites form button[type=submit]");
      await page.waitForFunction(() => document.querySelectorAll("#invites a[href^='/join/']").length > 0, { timeout: 10000 }).catch(() => problems.push("[coord] invite not created"));
    }
    await visit(page, "/teams/1", "c-team");
    if (mutate && (await clickText(page, ".gate-block button", "Qapını təsdiqlə"))) await waitIdle(page);
    await visit(page, "/review", "c-review", { shoot: false });
    await visit(page, "/ranking", "c-ranking", { shoot: false });
    await visit(page, "/notifications", "c-notifications", { shoot: false });
    const ex = await page.evaluate(async (b) => {
      const out = {};
      for (const f of ["ranking.csv", "ranking.xlsx", "tasks.csv", "tasks.xlsx"]) {
        const r = await fetch(b + "/export/" + f);
        const buf = new Uint8Array(await r.arrayBuffer());
        out[f] = { status: r.status, head: String.fromCharCode(buf[0], buf[1]), type: r.headers.get("content-type") };
      }
      return out;
    }, BASE);
    for (const [f, r] of Object.entries(ex)) {
      if (r.status !== 200) problems.push(`[export] ${f} status ${r.status}`);
      if (f.endsWith(".xlsx") && r.head !== "PK") problems.push(`[export] ${f} is not a zip`);
    }
    await logout(page);
    await page.close();

    // ---------- public board ----------
    if (publicUrl) {
      page = await browser.newPage();
      attach(page, "board");
      await visit(page, publicUrl, "public-board");
      const txt = await page.evaluate(() => document.body.innerText);
      if (/@|aysel\.m/.test(txt)) problems.push("[public] board shows usernames or emails");
      await page.close();
    }

    // ---------- participant ----------
    page = await browser.newPage();
    attach(page, "participant");
    page.setDefaultTimeout(20000);
    await login(page, "aysel.m", DEMO, "/home");
    await visit(page, "/home", "p-home");
    await visit(page, "/map", "p-map");
    const openHrefs = await page.evaluate(() =>
      [...document.querySelectorAll(".kmap a.kmap__node--open, .kmap a.kmap__node--current")].map((a) => a.getAttribute("href"))
    );
    if (!openHrefs.length) problems.push("[map] no clickable node");
    await page.click(".seg button:nth-child(2)");
    await shot(page, "p-map-list");
    await visit(page, openHrefs[0] || "/map", "p-module");
    if (mutate) {
      for (const href of openHrefs) {
        await page.goto(BASE + href, { waitUntil: "networkidle0" });
        await settle(page);
        const boxes = await page.$$(".items input[type=checkbox]:not(:checked):not([disabled])");
        for (const b of boxes) {
          await b.evaluate((e) => e.scrollIntoView({ block: "center" }));
          await b.click();
          await waitIdle(page);
        }
        const quiz = await page.$("form.quiz");
        if (quiz) {
          for (const fs_ of await page.$$("fieldset.q")) {
            const r = await fs_.$("input[type=radio]");
            if (r) await r.click();
          }
          await page.click("form.quiz button[type=submit]");
          await page.waitForSelector("form.quiz .notice, .form-error", { timeout: 10000 }).catch(() => problems.push(`[quiz] no result on ${href}`));
          await shot(page, "p-quiz-result");
          break;
        }
        const finish = await page.$("section .actions button.btn--primary[type=button]:not([disabled])");
        if (finish) {
          await finish.click();
          await waitIdle(page);
        }
      }
    }
    await visit(page, "/tasks", "p-tasks");
    const taskHref = await page.evaluate(() => {
      const rows = [...document.querySelectorAll(".tasklist a.list__row")];
      const open = rows.find((r) => r.querySelector(".status--assigned, .status--progress, .status--rework, .status--late"));
      return (open || rows[0]).getAttribute("href");
    });
    await visit(page, taskHref, "p-task", { shoot: false });
    if (mutate) {
      const link = await page.$('.submit-form input[name="link"]');
      const body = await page.$('.submit-form textarea[name="body"]');
      if (link || body) {
        if (link) await page.type('.submit-form input[name="link"]', "https://example.org/e2e-handin");
        if (body) await page.type('.submit-form textarea[name="body"]', "E2E test təhvili: qısa nəticə.");
        await page.click(".submit-form button.btn--primary[type=submit]");
        await page.waitForFunction(() => document.querySelectorAll(".timeline__item").length > 0, { timeout: 10000 }).catch(() => problems.push("[task] hand-in did not show"));
        await settle(page);
      } else {
        problems.push(`[task] no hand-in form on ${taskHref}`);
      }
    }
    await shot(page, "p-task");
    await visit(page, "/ranking", "p-ranking");
    await page.click(".seg button:nth-child(2)");
    await shot(page, "p-ranking-teams");
    await visit(page, "/profile", "p-profile");
    await visit(page, "/my-team", "p-team");
    await visit(page, "/notifications", "p-notifications");
    const unread = await page.$$eval(".notif--unread", (e) => e.length);
    if (unread === 0) problems.push("[notif] participant has no unread notifications (new task expected)");
    if (mutate && unread > 0) {
      await clickText(page, ".page-head button", "oxunmuş");
      await page.waitForFunction(() => !document.querySelector(".notif--unread"), { timeout: 10000 }).catch(() => problems.push("[notif] mark all read failed"));
    }
    await visit(page, "/settings", "p-settings");
    await page.setViewport({ width: 390, height: 844 });
    await visit(page, "/menu", "p-menu", { shoot: false });
    await shot(page, "p-menu");
    // participant cannot open coordinator pages
    await page.goto(BASE + "/panel/map", { waitUntil: "networkidle0" });
    await settle(page);
    if (page.url().endsWith("/panel/map") && !(await page.$(".notice-error"))) problems.push(`[guard] participant reached the map editor`);
    await page.goto(BASE + "/home", { waitUntil: "networkidle0" });
    expect4xx = true;
    const pex = await page.evaluate(async (b) => (await fetch(b + "/export/tasks.xlsx")).status, BASE);
    await sleep(300);
    expect4xx = false;
    if (pex === 200) problems.push("[guard] participant downloaded task results");
    await logout(page);
    await page.close();

    // ---------- mentor ----------
    page = await browser.newPage();
    attach(page, "mentor");
    page.setDefaultTimeout(20000);
    await login(page, "mentor.rauf", DEMO, "/review");
    await visit(page, "/review", "m-queue");
    const subHref = await page.evaluate(() => {
      const a = document.querySelector("a.queue-row[href^='/review/']");
      return a ? a.getAttribute("href") : null;
    });
    if (!subHref) problems.push("[mentor] queue is empty");
    else {
      await visit(page, subHref, "m-review", { shoot: !mutate });
      if (mutate) {
        for (const scale of await page.$$(".rubric__scale")) {
          const pips = await scale.$$("button");
          if (pips.length) await pips[pips.length - 2 >= 0 ? pips.length - 2 : 0].click();
        }
        await page.type("textarea.textarea", "E2E: yaxşı iş, rəqəmləri artırın.");
        await shot(page, "m-review");
        await clickText(page, ".actions button", "Qəbul");
        await page.waitForFunction(() => !document.querySelector(".rubric__scale"), { timeout: 10000 }).catch(() => problems.push("[mentor] review not saved"));
        await settle(page);
        await shot(page, "m-review-done");
      }
    }
    if (mutate) {
      await page.goto(BASE + "/review", { waitUntil: "networkidle0" });
      await settle(page);
      if (await clickText(page, ".practical-item button", "Təsdiqlə")) await waitIdle(page);
    }
    await visit(page, "/teams/1", "m-team", { shoot: false });
    await visit(page, "/ranking", "m-ranking", { shoot: false });
    await page.goto(BASE + "/teams/6", { waitUntil: "networkidle0" });
    await settle(page);
    if (!(await page.$(".notice-error"))) problems.push("[mentor] could open a foreign team");
    await logout(page);
    await page.close();

    // participant sees the review result notification
    if (mutate && subHref) {
      page = await browser.newPage();
      attach(page, "participant2");
      await login(page, "aysel.m", DEMO, "/home");
      const bell = await page.$eval(".bell", (e) => e.textContent.trim()).catch(() => "");
      visited.push(`bell after review: "${bell}"`);
      await logout(page);
      await page.close();
    }

    // ---------- root ----------
    page = await browser.newPage();
    attach(page, "root");
    page.setDefaultTimeout(20000);
    await login(page, ROOTUSER, ROOTPW, "/root");
    await visit(page, "/root", "r-root", { shoot: !mutate });
    if (mutate) {
      const txt = await page.evaluate(() => document.body.innerText);
      if (!txt.includes("E2E Müraciət")) problems.push("[root] contact request not visible");
      if (await clickText(page, ".request button", "Baxıldı")) await waitIdle(page);
      const slug = "e2e-" + Date.now().toString(36);
      await page.type('input[name="name"]', "E2E Test Təşkilatı");
      await page.type('input[name="slug"]', slug);
      await page.type('input[name="coord_name"]', "Test Koordinator");
      await page.type('input[name="coord_username"]', slug + "-coord");
      await page.type('input[name="coord_password"]', "e2e-" + Math.random().toString(36).slice(2, 12));
      await page.click("#h-neworg ~ form button[type=submit]");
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
  console.log("E2E OK: 0 console errors, 0 5xx, no overflow, copy rules ok");
})();
