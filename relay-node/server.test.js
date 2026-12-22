import { test } from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { createRelay } from "./server.js";
import { WebSocket } from "ws";

test("pairs a host and viewer, forwards binary packets, and ends both peers", async (t) => {
  const server = createRelay();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const url = `ws://127.0.0.1:${server.address().port}/room/${"a".repeat(32)}`;
  const host = new WebSocket(`${url}/host`);
  t.after(() => host.terminate());
  assert.equal((await once(host, "message"))[0].toString(), "waiting");
  const hostPaired = once(host, "message");
  const viewer = new WebSocket(`${url}/viewer`);
  t.after(() => viewer.terminate());
  assert.equal((await once(viewer, "message"))[0].toString(), "paired");
  assert.equal((await hostPaired)[0].toString(), "paired");
  const forwarded = once(viewer, "message");
  host.send(Buffer.from([1, 2, 3]));
  const [packet, binary] = await forwarded;
  assert.equal(binary, true);
  assert.deepEqual(packet, Buffer.from([1, 2, 3]));
  const ended = once(viewer, "message");
  host.close();
  assert.equal((await ended)[0].toString(), "ended");
});

test("rejects missing hosts, duplicate seats and text messages", async (t) => {
  const server = createRelay();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const url = `ws://127.0.0.1:${server.address().port}/room/${"b".repeat(32)}`;
  async function rejected(role, status) {
    const socket = new WebSocket(`${url}/${role}`);
    socket.on("error", () => {});
    const [, response] = await once(socket, "unexpected-response");
    assert.equal(response.statusCode, status);
    response.resume();
    socket.terminate();
  }
  await rejected("viewer", 404);
  const host = new WebSocket(`${url}/host`);
  t.after(() => host.terminate());
  await once(host, "message");
  await rejected("host", 409);
  const paired = once(host, "message");
  const viewer = new WebSocket(`${url}/viewer`);
  t.after(() => viewer.terminate());
  await once(viewer, "message");
  await paired;
  await rejected("viewer", 409);
  const closed = once(viewer, "close");
  viewer.send("untrusted text");
  assert.equal((await closed)[0], 1008);
});
