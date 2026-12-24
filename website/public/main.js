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
      code.textContent = CODE;
      clock.textContent = "03:17";
      if (pinned === "verify") later(0, () => pointAt('[data-target="match"]'));
      if (pinned === "allow") later(0, () => pointAt('[data-target="view"]'));
      return;
    }
    if (reduced.matches) {
      clear();
      show("code");
      code.textContent = CODE;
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

/* ---------------------------------------------------------------- boot */

applyPlatform(detectPlatform());
latestVersion().then(applyVersion).catch(() => {
  // Links already point at the latest release page; keep the generic label.
});
const device = document.querySelector(".device");
if (device) runDemo(device);
