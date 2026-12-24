// GET /api/version → {"version":"0.2.0","url":"https://github.com/…"}
// Asks GitHub at most once per edge location every ten minutes, so visitors
// never run into GitHub's per-IP API rate limit.

const REPO = "Dqrshan/viredesk";
const TTL = 600;

export async function onRequestGet({ request, waitUntil }) {
  const cache = caches.default;
  const key = new Request(new URL("/api/version", request.url), { method: "GET" });
  const cached = await cache.match(key);
  if (cached) return cached;

  const release = (await fromRedirect()) || (await fromApi());
  if (!release) {
    return json({ error: "GitHub unavailable" }, 502, 60);
  }
  const response = json(release, 200, TTL);
  waitUntil(cache.put(key, response.clone()));
  return response;
}

// github.com/…/releases/latest redirects to …/releases/tag/vX.Y.Z and is not rate limited.
async function fromRedirect() {
  try {
    const response = await fetch(`https://github.com/${REPO}/releases/latest`, {
      method: "HEAD",
      redirect: "manual",
      headers: { "User-Agent": "viredesk-website" },
    });
    const location = response.headers.get("Location") || "";
    const match = location.match(/\/releases\/tag\/v?(\d+\.\d+\.\d+)$/);
    return match ? { version: match[1], url: location } : null;
  } catch {
    return null;
  }
}

async function fromApi() {
  try {
    const response = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json", "User-Agent": "viredesk-website" },
    });
    if (!response.ok) return null;
    const release = await response.json();
    const version = String(release.tag_name || "").replace(/^v/, "");
    return /^\d+\.\d+\.\d+$/.test(version) ? { version, url: release.html_url } : null;
  } catch {
    return null;
  }
}

function json(body, status, maxAge) {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": `public, max-age=${maxAge}`,
    },
  });
}
