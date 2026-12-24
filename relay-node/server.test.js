import { test } from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { createRelay } from "./server.js";
import { WebSocket } from "ws";

test("pairs a host and viewer, forwards binary packets, and ends both peers", async (t) => {
  const server = createRelay({ log() {} });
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
  const server = createRelay({ log() {} });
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

test("logs why each connection closed without recording rooms or addresses", async (t) => {
  const events = [];
  const server = createRelay({ log: (event) => events.push(event) });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const room = "c".repeat(32);
  const url = `ws://127.0.0.1:${server.address().port}/room/${room}`;
  const host = new WebSocket(`${url}/host`);
  t.after(() => host.terminate());
  await once(host, "message");
  const paired = once(host, "message");
  const viewer = new WebSocket(`${url}/viewer`);
  t.after(() => viewer.terminate());
  await once(viewer, "message");
  await paired;
  const closed = once(viewer, "close");
  viewer.send(Buffer.alloc(4096));
  await closed;
  await once(host, "close");
  await new Promise((resolve) => setTimeout(resolve, 20));

  const viewerClose = events.find((e) => e.event === "close" && e.role === "viewer");
  assert.equal(viewerClose.code, 1008);
  assert.equal(viewerClose.endedBy, "relay");
  assert.equal(viewerClose.detail, "packet size 4096");
  assert.equal(viewerClose.bytesIn, 4096);
  const hostClose = events.find((e) => e.event === "close" && e.role === "host");
  assert.equal(hostClose.endedBy, "peer");
  assert.ok(events.filter((e) => e.event === "open").length === 2);
  const text = JSON.stringify(events);
  assert.ok(!text.includes(room) && !text.includes("127.0.0.1"));
});
