// munsif.im DemoDay: pdf.js bridge for the stage and speaker screens.
// window.ddPdf.show(canvasId, url, page) renders `page` of the PDF at `url`
// to fit the canvas' parent box and resolves with the page count (0 if the
// document cannot be opened). Pages outside 1..n clear the canvas.
// Documents and rendered pages are cached; neighbours are pre-rendered.
import * as pdfjs from "/dd/pdfjs/pdf.min.mjs";

pdfjs.GlobalWorkerOptions.workerSrc = "/dd/pdfjs/pdf.worker.min.mjs";

const docs = new Map(); // url -> Promise<PDFDocumentProxy|null>
const pages = new Map(); // url|page|w|h -> Promise<{c,w,h}>
const STALL_MS = 30000;

function open(url) {
  if (!docs.has(url)) {
    const task = pdfjs.getDocument({
      url,
      withCredentials: true,
      standardFontDataUrl: "/dd/pdfjs/standard_fonts/",
      wasmUrl: "/dd/pdfjs/wasm/",
    });
    let t = 0;
    const arm = () => {
      clearTimeout(t);
      t = setTimeout(() => task.destroy(), STALL_MS);
    };
    task.onProgress = arm;
    arm();
    const p = task.promise
      .then((d) => (clearTimeout(t), d))
      .catch(() => {
        clearTimeout(t);
        docs.delete(url); // the next show() tries again
        return null;
      });
    docs.set(url, p);
  }
  return docs.get(url);
}

function render(doc, url, n, w, h) {
  const key = `${url}|${n}|${w}|${h}`;
  if (!pages.has(key)) {
    pages.set(
      key,
      (async () => {
        const page = await doc.getPage(n);
        const v1 = page.getViewport({ scale: 1 });
        const s = Math.min(w / v1.width, h / v1.height);
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const vp = page.getViewport({ scale: s * dpr });
        const c = document.createElement("canvas");
        c.width = Math.max(1, Math.round(vp.width));
        c.height = Math.max(1, Math.round(vp.height));
        await page.render({ canvas: c, canvasContext: c.getContext("2d", { alpha: false }), viewport: vp }).promise;
        return { c, w: v1.width * s, h: v1.height * s };
      })().catch((e) => {
        pages.delete(key);
        throw e;
      }),
    );
    if (pages.size > 40) pages.delete(pages.keys().next().value);
  }
  return pages.get(key);
}

const tokens = new Map();

async function show(id, url, n) {
  const canvas = document.getElementById(id);
  if (!canvas) return 0;
  const tok = (tokens.get(id) || 0) + 1;
  tokens.set(id, tok);
  const doc = await open(url);
  if (!doc) return 0;
  const box = canvas.parentElement.getBoundingClientRect();
  const w = Math.max(1, Math.floor(box.width));
  const h = Math.max(1, Math.floor(box.height));
  if (n < 1 || n > doc.numPages) {
    canvas.width = 1;
    canvas.height = 1;
    canvas.style.visibility = "hidden";
    return doc.numPages;
  }
  try {
    const r = await render(doc, url, n, w, h);
    if (tokens.get(id) !== tok) return doc.numPages; // a newer slide was asked for meanwhile
    canvas.width = r.c.width;
    canvas.height = r.c.height;
    canvas.style.width = `${r.w}px`;
    canvas.style.height = `${r.h}px`;
    canvas.style.visibility = "visible";
    canvas.getContext("2d", { alpha: false }).drawImage(r.c, 0, 0);
  } catch (e) {
    console.warn("slide", n, e && e.message);
  }
  // pre-render the neighbours while idle
  const idle = window.requestIdleCallback || ((f) => setTimeout(f, 200));
  idle(() => {
    for (const m of [n + 1, n - 1]) if (m >= 1 && m <= doc.numPages) render(doc, url, m, w, h).catch(() => {});
  });
  return doc.numPages;
}

let resizeT = 0;
addEventListener("resize", () => {
  clearTimeout(resizeT);
  resizeT = setTimeout(() => pages.clear(), 150);
});

window.ddPdf = { show };
