// GET /api/stats → the committed stats.json, refreshed from GitHub where possible.
// Downloads, stars and forks are public. Views and clones need the GITHUB_TOKEN
// secret (fine-grained, this repository only, "Administration: read").
// Anything GitHub does not answer keeps its value from the snapshot.
// Daily traffic is kept in the STATS KV namespace, because GitHub drops it after 14 days.

import { REPO, publicStats, mergeDays } from "../../public/stats-lib.js";

const HISTORY = "traffic";
const TTL = 3600;
const RETRY = 600;

export async function onRequestGet({ request, env, waitUntil }) {
  const cache = caches.default;
  const key = new Request(new URL("/api/stats", request.url), { method: "GET" });
  const cached = await cache.match(key);
  if (cached) return cached;

  const asset = await env.ASSETS.fetch(new URL("/stats.json", request.url));
  if (!asset.ok) return new Response("No snapshot", { status: 502 });
  const stats = await asset.json();

  const get = async (path) => {
    const headers = { Accept: "application/vnd.github+json", "User-Agent": "viredesk-website" };
    if (env.GITHUB_TOKEN) headers.Authorization = `Bearer ${env.GITHUB_TOKEN}`;
    const response = await fetch(`https://api.github.com/repos/${REPO}${path}`, { headers });
    if (!response.ok) throw new Error(`GitHub ${response.status} for ${path || "/"}`);
    return response.json();
  };

  // A failed read must not look like an empty history, or the write below would erase it.
  let history = null;
  let historyRead = false;
  try {
    history = await env.STATS.get(HISTORY, "json");
    historyRead = true;
  } catch (error) {
    console.error(`KV read: ${error.message}`);
  }
  const known = new Map([...stats.days, ...(history?.days ?? [])].map((d) => [d.date, d]));

  const today = new Date().toISOString().slice(0, 10);
  const result = {
    ...stats,
    days: [...known.values()].sort((a, b) => a.date.localeCompare(b.date)),
    trafficUpdated: history && history.updated > stats.updated ? history.updated : stats.updated,
    publicLive: false,
    trafficLive: false,
  };
  const repo = get("");

  const tasks = [
    Promise.all([repo, get("/releases?per_page=100")]).then(([r, releases]) => {
      Object.assign(result, publicStats(r, releases), { updated: today, publicLive: true });
    }),
  ];
  if (env.GITHUB_TOKEN) {
    tasks.push(Promise.all([repo, get("/traffic/views"), get("/traffic/clones")]).then(([r, v, c]) => {
      result.days = mergeDays(result.days, v.views, c.clones, r.created_at);
      Object.assign(result, { trafficUpdated: today, trafficLive: true });
    }));
  }
  const settled = await Promise.allSettled(tasks);
  for (const task of settled) if (task.status === "rejected") console.error(task.reason.message);

  if (historyRead && result.trafficLive) {
    const next = { updated: today, days: result.days };
    if (JSON.stringify(next) !== JSON.stringify(history)) {
      waitUntil(env.STATS.put(HISTORY, JSON.stringify(next)).catch((e) => console.error(`KV write: ${e.message}`)));
    }
  }

  const complete = result.publicLive && result.trafficLive;
  const response = new Response(JSON.stringify(result), {
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": `public, max-age=${complete ? TTL : RETRY}`,
    },
  });
  waitUntil(cache.put(key, response.clone()));
  return response;
}
