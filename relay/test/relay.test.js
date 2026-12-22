import assert from "node:assert/strict";
import { once } from "node:events";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { randomBytes } from "node:crypto";
import { Miniflare } from "miniflare";
import WebSocket from "ws";

let runtime;
let origin;
const deadline = { timeout: 10_000 };

before(async () => {
  const config = JSON.parse(await readFile(new URL("../wrangler.jsonc", import.meta.url), "utf8"));
  runtime = new Miniflare({
    modules: true,
    scriptPath: new URL("../src/index.js", import.meta.url).pathname,
    compatibilityDate: config.compatibility_date,
    durableObjects: { ROOMS: { className: "RelayRoom", useSQLite: true } },
  });
  origin = (await runtime.ready).origin;
});

after(async () => runtime?.dispose());

function socket(t, room, role) {
  const ws = new WebSocket(`${origin}/room/${room}/${role}`);
  // Rejected upgrades remain in CONNECTING until explicitly disposed.
  ws.on("error", () => {});
  t.after(() => ws.terminate());
  return ws;
}

function message(ws) {
  return once(ws, "message", { signal: AbortSignal.timeout(4000) });
}

async function reject(t, room, role, status) {
  const ws = socket(t, room, role);
  const [, response] = await once(ws, "unexpected-response", { signal: AbortSignal.timeout(4000) });
  response.resume();
  assert.equal(response.statusCode, status);
}

test("relays bytes in both directions across a room and closes the peer", deadline, async (t) => {
  const room = randomBytes(16).toString("hex");
  await reject(t, room, "viewer", 404);
  const host = socket(t, room, "host");
  assert.equal((await message(host))[0].toString(), "waiting");
  await reject(t, room, "host", 409);

  const paired = message(host);
  const viewer = socket(t, room, "viewer");
  assert.equal((await message(viewer))[0].toString(), "paired");
  assert.equal((await paired)[0].toString(), "paired");
  await reject(t, room, "viewer", 409);

  for (const [sender, receiver, size] of [[viewer, host, 64], [host, viewer, 256 * 1024]]) {
    const payload = randomBytes(size);
    const pending = message(receiver);
    sender.send(payload);
    const [received, binary] = await pending;
    assert.equal(binary, true);
    assert.deepEqual(received, payload);
  }

  const closed = once(viewer, "close", { signal: AbortSignal.timeout(4000) });
  host.close();
  assert.equal((await closed)[0], 1000);
  await reject(t, room, "viewer", 404);
});

test("rejects viewer packets that exceed the input budget", deadline, async (t) => {
  const room = randomBytes(16).toString("hex");
  const host = socket(t, room, "host");
  await message(host);
  const viewer = socket(t, room, "viewer");
  await message(viewer);
  const ended = message(host);
  const closed = once(viewer, "close", { signal: AbortSignal.timeout(4000) });
  viewer.send(Buffer.alloc(2049));
  const [notice, binary] = await ended;
  assert.equal(binary, false);
  assert.equal(notice.toString(), "ended");
  assert.equal((await closed)[0], 1008);
});
