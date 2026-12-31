// Saves GitHub numbers into public/stats.json: the fallback for /api/stats and the
// long-term traffic history, which GitHub itself drops after 14 days.
// Needs `gh` logged in with push access.
//   node scripts/stats.mjs
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { REPO, publicStats, mergeDays } from "../public/stats-lib.js";

const FILE = new URL("../public/stats.json", import.meta.url);
const gh = (path) => JSON.parse(execFileSync("gh", ["api", `repos/${REPO}${path}`], { encoding: "utf8" }));

let previous = { days: [] };
try { previous = JSON.parse(readFileSync(FILE, "utf8")); } catch {}

const repo = gh("");
const days = mergeDays(previous.days, gh("/traffic/views").views, gh("/traffic/clones").clones, repo.created_at);
const stats = {
  updated: new Date().toISOString().slice(0, 10),
  ...publicStats(repo, gh("/releases?per_page=100")),
  days,
};
writeFileSync(FILE, JSON.stringify(stats, null, 1) + "\n");
console.log(`Wrote ${days.length} days, ${stats.downloads.reduce((n, d) => n + d.count, 0)} downloads.`);
