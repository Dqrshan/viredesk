"use strict";

const REPO = "Dqrshan/viredesk";
const RELEASES = `https://github.com/${REPO}/releases/latest`;

/* ------------------------------------------------------------ platform */

function detectPlatform() {
  const hint = navigator.userAgentData?.platform || "";
  const ua = navigator.userAgent || "";
  const source = `${hint} ${ua}`.toLowerCase();
  if (/android|iphone|ipad|ipod/.test(source) || (/mac/.test(source) && navigator.maxTouchPoints > 1)) return "mobile";
  if (/win/.test(source)) return "windows";
  if (/cros/.test(source)) return "chromeos";
  if (/mac/.test(source)) return "mac";
  if (/linux|x11|bsd/.test(source)) return "linux";
  return "unknown";
}

function applyPlatform(platform) {
  const label = document.getElementById("download-label");
  const alt = document.getElementById("download-alt");
  const copy = {
    windows: ["Download for Windows", 'Also for Linux · <a href="#download">All downloads</a>'],
    linux: ["Download for Linux", 'Also for Windows · <a href="#download">All downloads</a>'],
    chromeos: ["Download for Linux", 'Needs Linux apps enabled · <a href="#download">All downloads</a>'],
    mac: ["See downloads", 'Not on macOS yet · Windows &amp; Linux'],
    mobile: ["See downloads", 'Desktop app for Windows &amp; Linux'],
    unknown: ["Download VireDesk", 'Windows &amp; Linux · <a href="#download">All downloads</a>'],
  }[platform];
  label.textContent = copy[0];
  alt.innerHTML = copy[1];
  const os = platform === "chromeos" ? "linux" : platform;
  document.querySelector(`.dl[data-os="${os}"]`)?.classList.add("mine");
}

/* ------------------------------------------------------------- version */

async function latestVersion() {
  const cached = sessionStorage.getItem("viredesk-version");
  if (cached) return cached;
  const valid = (v) => /^\d+\.\d+\.\d+$/.test(v);
  let version = "";
  try {
    // Our own endpoint caches GitHub's answer at the edge.
    const response = await fetch("/api/version");
    if (response.ok) version = (await response.json()).version || "";
  } catch {}
  if (!valid(version)) {
    const response = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) throw new Error(`GitHub responded ${response.status}`);
    version = String((await response.json()).tag_name || "").replace(/^v/, "");
  }
  if (!valid(version)) throw new Error("No version");
  sessionStorage.setItem("viredesk-version", version);
  return version;
}

function applyVersion(version) {
  document.getElementById("version").textContent = `Version ${version}`;
  document.getElementById("download-version").textContent = `Version ${version}`;
  for (const link of document.querySelectorAll("[data-asset]")) {
    link.href = `https://github.com/${REPO}/releases/download/v${version}/${link.dataset.asset.replaceAll("{v}", version)}`;
  }
}

/* ---------------------------------------------------------------- demo */

const SCENES = ["code", "verify", "allow", "live"];
const CODE = "4821-0937";

function runDemo(device) {
  const steps = [...device.querySelectorAll(".steps li")];
  const stage = device.querySelector(".stage");
  const pointer = device.querySelector(".pointer");
  const code = device.querySelector("#code");
  const echo = device.querySelector("#code2"); // the helper's field
  const clock = device.querySelector("#clock");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let timers = [];
  let seconds = 0;

  const later = (ms, fn) => timers.push(setTimeout(fn, ms));
  const clear = () => { timers.forEach(clearTimeout); timers = []; };

  function show(scene) {
    device.dataset.scene = scene;
    const index = SCENES.indexOf(scene);
    steps.forEach((li, i) => {
      li.classList.toggle("done", i < index);
      li.classList.toggle("now", i === index);
    });
    device.querySelectorAll(".pressed").forEach((el) => el.classList.remove("pressed"));
  }

  function pointAt(selector) {
    const target = device.querySelector(selector);
    if (!target) return;
    const box = stage.getBoundingClientRect();
    const r = target.getBoundingClientRect();
    pointer.style.setProperty("--px", `${r.left - box.left + r.width * 0.62}px`);
    pointer.style.setProperty("--py", `${r.top - box.top + r.height * 0.55}px`);
    pointer.classList.add("on");
  }

  function typeCode() {
    code.textContent = "";
    echo.textContent = "\u00a0";
    [...CODE].forEach((_, i) => later(1700 + i * 130, () => { echo.textContent = CODE.slice(0, i + 1); }));
    const caret = document.createElement("span");
    caret.className = "caret";
    [...CODE].forEach((ch, i) => later(260 + i * 110, () => {
      code.textContent = CODE.slice(0, i + 1);
      if (i < CODE.length - 1) code.append(caret);
    }));
  }

  function cycle() {
    clear();
    pointer.classList.remove("on");
    pointer.style.setProperty("--px", "78%");
    pointer.style.setProperty("--py", "110%");
    show("code");
    typeCode();

    later(3400, () => show("verify"));
    later(4300, () => pointAt('[data-target="match"]'));
    later(5500, () => device.querySelector('[data-target="match"]').classList.add("pressed"));

    later(6100, () => show("allow"));
    later(6700, () => pointAt('[data-target="view"]'));
    later(7900, () => device.querySelector('[data-target="view"]').classList.add("pressed"));

    later(8600, () => {
      pointer.classList.remove("on");
      seconds = 0;
      clock.textContent = "00:00";
      show("live");
    });
    for (let s = 1; s <= 4; s++) {
      later(8600 + s * 1000, () => {
        seconds = s;
        clock.textContent = `00:${String(seconds).padStart(2, "0")}`;
      });
    }
    later(13200, cycle);
  }

  function start() {
    // ?scene=verify pins one scene, for design review.
    const pinned = new URLSearchParams(location.search).get("scene");
    if (SCENES.includes(pinned)) {
      clear();
      show(pinned);
      code.textContent = echo.textContent = CODE;
      clock.textContent = "03:17";
      if (pinned === "verify") later(0, () => pointAt('[data-target="match"]'));
      if (pinned === "allow") later(0, () => pointAt('[data-target="view"]'));
      return;
    }
    if (reduced.matches) {
      clear();
      show("code");
      code.textContent = echo.textContent = CODE;
      return;
    }
    cycle();
  }

  // Run only while visible, so it never burns CPU off-screen.
  const observer = new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting && !document.hidden) start();
    else clear();
  }, { threshold: 0.25 });
  observer.observe(device);
  document.addEventListener("visibilitychange", () => (document.hidden ? clear() : start()));
  reduced.addEventListener?.("change", start);
}

/* --------------------------------------------------------------- motion */

const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");

// Calls fn once, the first time each element scrolls into view.
function onceVisible(elements, fn, threshold = 0.15) {
  const io = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      io.unobserve(entry.target);
      fn(entry.target);
    }
  }, { threshold });
  elements.forEach((el) => io.observe(el));
}

function setupReveals() {
  document.documentElement.classList.add("js");
  onceVisible(document.querySelectorAll("[data-reveal]"), (el) => el.classList.add("in"), 0.12);
}

function setupNav() {
  const wrap = document.querySelector(".bar-wrap");
  const sentinel = document.querySelector(".top-sentinel");
  if (!wrap || !sentinel) return;
  new IntersectionObserver(([e]) => wrap.classList.toggle("stuck", !e.isIntersecting)).observe(sentinel);

  const links = [...document.querySelectorAll('nav a[href^="#"]')];
  const spy = new IntersectionObserver((entries) => {
    for (const e of entries) {
      const link = links.find((a) => a.hash === `#${e.target.id}`);
      link?.setAttribute("aria-current", String(e.isIntersecting));
    }
  }, { rootMargin: "-45% 0px -50% 0px" });
  links.forEach((a) => { const s = document.querySelector(a.hash); if (s) spy.observe(s); });
}

// The demo autoplays and loops. With reduced motion it waits for a click.
function setupVideo() {
  const frame = document.getElementById("demo-video");
  if (frame && !reducedMotion.matches) frame.src += "&autoplay=1";
}

// Screenshots advance by themselves until the visitor picks a step.
function setupTour() {
  const tour = document.querySelector(".tour");
  if (!tour) return;
  const buttons = [...tour.querySelectorAll("button[data-shot]")];
  const shots = [...tour.querySelectorAll(".shots img")];
  const show = (i) => {
    buttons.forEach((b, n) => b.setAttribute("aria-pressed", String(n === i)));
    shots.forEach((s, n) => s.classList.toggle("on", n === i));
  };
  let picked = reducedMotion.matches;
  buttons.forEach((b, i) => b.addEventListener("click", () => {
    picked = true;
    tour.classList.remove("auto");
    show(i);
  }));
  tour.addEventListener("animationend", (e) => {
    if (e.animationName !== "fill") return;
    show((buttons.findIndex((b) => b.getAttribute("aria-pressed") === "true") + 1) % buttons.length);
  });
  new IntersectionObserver(([e]) => tour.classList.toggle("auto", e.isIntersecting && !picked), { threshold: 0.35 }).observe(tour);
}

function setupCells() {
  for (const cell of document.querySelectorAll(".cell")) {
    cell.addEventListener("pointermove", (e) => {
      const r = cell.getBoundingClientRect();
      cell.style.setProperty("--mx", `${e.clientX - r.left}px`);
      cell.style.setProperty("--my", `${e.clientY - r.top}px`);
    });
  }
  const toggle = document.querySelector(".switch");
  toggle?.addEventListener("click", () => toggle.setAttribute("aria-checked", String(toggle.getAttribute("aria-checked") !== "true")));

  // The "relay sees" line scrambles into place when its card appears.
  const cipher = document.getElementById("cipher");
  if (!cipher || reducedMotion.matches) return;
  const final = cipher.textContent;
  const scramble = () => {
    let frame = 0;
    const timer = setInterval(() => {
      frame += 1;
      cipher.textContent = [...final].map((ch, i) =>
        ch === " " || i < frame ? ch : "0123456789abcdef"[Math.floor(Math.random() * 16)]).join("");
      if (frame >= final.length) clearInterval(timer);
    }, 40);
  };
  onceVisible([cipher], scramble, 1);
  cipher.closest(".cell").addEventListener("pointerenter", scramble);
}

/* ---------------------------------------------------------------- stats */

const MIN_STARS = 10; // fewer than this and the header shows only the GitHub mark

const day = (iso) => new Date(`${iso}T00:00:00Z`).toLocaleDateString("en", { month: "short", day: "numeric", timeZone: "UTC" });

function countUp(el, value) {
  if (reducedMotion.matches) { el.textContent = value; return; }
  const start = performance.now();
  const step = (now) => {
    const t = Math.min(1, (now - start) / 1100);
    el.textContent = Math.round(value * (1 - (1 - t) ** 3));
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

function svg(tag, attrs) {
  const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  return el;
}

function drawChart(days, metric) {
  const chart = document.getElementById("chart");
  const readout = document.getElementById("readout");
  const unique = metric === "views" ? "viewers" : "cloners";
  const max = Math.max(1, ...days.map((d) => d[metric]));
  const x = (i) => (days.length < 2 ? 0 : (i / (days.length - 1)) * 600);
  const y = (v) => 196 - (v / max) * 188;
  const line = days.map((d, i) => `${i ? "L" : "M"}${x(i)},${y(d[metric])}`).join("");

  const root = svg("svg", { viewBox: "0 0 600 200", preserveAspectRatio: "none", "aria-hidden": "true" });
  for (const v of [0, max / 2, max]) root.append(svg("line", { class: "grid-line", x1: 0, x2: 600, y1: y(v), y2: y(v) }));
  const cursor = svg("line", { class: "cursor", x1: x(days.length - 1), x2: x(days.length - 1), y1: 0, y2: 196 });
  root.append(svg("path", { class: "area", d: `${line}L600,196L0,196Z` }), svg("path", { class: "line", d: line }), cursor);
  chart.replaceChildren(root);

  const peak = days.reduce((a, b) => (b[metric] > a[metric] ? b : a));
  chart.setAttribute("aria-label", `Daily ${metric}, ${day(days[0].date)} to ${day(days.at(-1).date)}. Peak ${peak[metric]} on ${day(peak.date)}. Use arrow keys to read each day.`);

  let index = days.indexOf(peak);
  const select = (i) => {
    index = Math.max(0, Math.min(days.length - 1, i));
    const d = days[index];
    cursor.setAttribute("x1", x(index));
    cursor.setAttribute("x2", x(index));
    readout.textContent = `${day(d.date)}: ${d[metric]} ${metric}, ${d[unique]} unique`;
  };
  select(index);
  chart.onpointermove = chart.onpointerdown = (e) => {
    const r = chart.getBoundingClientRect();
    select(Math.round(((e.clientX - r.left) / r.width) * (days.length - 1)));
  };
  chart.onkeydown = (e) => {
    const move = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (move) { e.preventDefault(); select(index + move); }
  };
}

async function loadStats() {
  let stats = null;
  try {
    const response = await fetch("/api/stats");
    if (response.ok) stats = await response.json();
  } catch {}
  if (!stats) {
    const response = await fetch("/stats.json");
    if (!response.ok) throw new Error(`stats ${response.status}`);
    stats = await response.json();
  }
  if (stats.publicLive) return stats;

  // GitHub often rate-limits Cloudflare's shared addresses, so ask from here.
  try {
    const { publicStats } = await import("/stats-lib.js");
    const get = async (path) => {
      const response = await fetch(`https://api.github.com/repos/${REPO}${path}`);
      if (!response.ok) throw new Error(`GitHub ${response.status}`);
      return response.json();
    };
    const [repo, releases] = await Promise.all([get(""), get("/releases?per_page=100")]);
    Object.assign(stats, publicStats(repo, releases), { publicLive: true });
  } catch {} // The snapshot's numbers stay.
  return stats;
}

async function setupStats() {
  const box = document.getElementById("stats");
  if (!box) return;
  const stats = await loadStats();

  const sum = (key) => stats.days.reduce((n, d) => n + d[key], 0);
  const totals = {
    views: sum("views"),
    clones: sum("clones"),
    downloads: stats.downloads.reduce((n, d) => n + d.count, 0),
    stars: stats.stars,
    forks: stats.forks,
  };

  box.hidden = false;
  document.getElementById("stats-fallback").hidden = true;
  const asOf = stats.trafficUpdated || stats.updated;
  const dated = `${day(asOf)}, ${asOf.slice(0, 4)}`;
  document.getElementById("stats-updated").textContent =
    stats.trafficLive ? `Updated ${dated}.` : `Traffic as of ${dated}.`;
  document.getElementById("axis-from").textContent = day(stats.days[0].date);
  document.getElementById("axis-to").textContent = day(stats.days.at(-1).date);

  const stars = document.getElementById("nav-stars");
  stars.querySelector("span").textContent = stats.stars;
  stars.hidden = stats.stars < MIN_STARS;
  if (!stars.hidden) stars.closest("a").setAttribute("aria-label", `VireDesk on GitHub, ${stats.stars} stars`);

  onceVisible([box.querySelector(".totals")], (list) => {
    list.querySelectorAll("[data-total]").forEach((el) => countUp(el, totals[el.dataset.total]));
  }, 0.4);

  const most = Math.max(1, ...stats.downloads.map((d) => d.count));
  document.getElementById("bars").replaceChildren(...[...stats.downloads].sort((a, b) => b.count - a.count).map((d) => {
    const li = document.createElement("li");
    const label = document.createElement("span");
    const bar = document.createElement("i");
    const count = document.createElement("b");
    label.textContent = d.label;
    bar.style.width = `${(d.count / most) * 100}%`;
    count.textContent = d.count;
    li.append(label, bar, count);
    return li;
  }));

  const buttons = [...box.querySelectorAll("[data-metric]")];
  buttons.forEach((b) => b.addEventListener("click", () => {
    buttons.forEach((other) => other.setAttribute("aria-pressed", String(other === b)));
    drawChart(stats.days, b.dataset.metric);
  }));
  drawChart(stats.days, "clones");
}

/* ---------------------------------------------------------------- boot */

setupReveals();
setupNav();
setupVideo();
setupTour();
setupCells();
setupStats().catch(() => {
  // The section keeps its link to GitHub.
});

applyPlatform(detectPlatform());
latestVersion().then(applyVersion).catch(() => {
  // Links already point at the latest release page; keep the generic label.
});
const device = document.querySelector(".device");
if (device) runDemo(device);
