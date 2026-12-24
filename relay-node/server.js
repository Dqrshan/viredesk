import { createHmac, randomBytes } from "node:crypto";
import http from "node:http";
import { WebSocket, WebSocketServer } from "ws";
import { readFileSync } from "node:fs";

// Read without JSON import attributes so older Node versions still start.
const { version } = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));

const maxPacket = 2 * 1024 * 1024 + 2048;
const maxBuffered = maxPacket * 2;
const roomPath = /^\/room\/([a-f0-9]{32})\/(host|viewer)$/;

// One JSON object per line on stdout. Rooms are shown as a salted hash that
// changes on every restart, and no IP addresses are recorded.
function defaultLog(event) {
  console.log(JSON.stringify({ time: new Date().toISOString(), ...event }));
}

export function createRelay({ log = process.env.RELAY_LOG === "0" ? () => {} : defaultLog } = {}) {
  const salt = randomBytes(16);
  const tag = (id) => createHmac("sha256", salt).update(id).digest("hex").slice(0, 8);
  const rooms = new Map();
  const server = http.createServer((request, response) => {
    if (request.method === "GET" && request.url === "/health") {
      response.writeHead(200, { "content-type": "application/json" });
      response.end(JSON.stringify({ service: "viredesk-relay", protocol: 1, version, logging: true }));
    } else {
      response.writeHead(404).end();
    }
  });
  const websocket = new WebSocketServer({ noServer: true, maxPayload: maxPacket });
  const heartbeat = setInterval(() => {
    for (const client of websocket.clients) {
      if (!client.alive) {
        client.endedBy = "relay";
        client.endReason = "no heartbeat reply in 30 s";
        client.terminate();
      } else {
        client.alive = false;
        client.ping();
      }
    }
  }, 30_000);
  heartbeat.unref();
  server.on("close", () => clearInterval(heartbeat));

  server.on("upgrade", (request, socket, head) => {
    const match = roomPath.exec(request.url ?? "");
    if (!match || request.method !== "GET") {
      socket.end("HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
      return;
    }
    const [, id, role] = match;
    const other = role === "host" ? "viewer" : "host";
    const room = rooms.get(id);
    const ray = request.headers["cf-ray"];
    const reject = (status, text, reason) => {
      log({ event: "rejected", room: tag(id), role, status, reason, ray });
      socket.end(`HTTP/1.1 ${status} ${text}\r\nConnection: close\r\n\r\n`);
    };
    if (!room && rooms.size >= 128) {
      reject(503, "Service Unavailable", "relay full");
      return;
    }
    if (room?.[role] || (role === "host" && room?.viewer)) {
      reject(409, "Conflict", "seat taken");
      return;
    }
    if (role === "viewer" && !room?.host) {
      reject(404, "Not Found", "no host");
      return;
    }
    websocket.handleUpgrade(request, socket, head, (client) => {
      const active = room ?? {};
      rooms.set(id, active);
      active[role] = client;
      client.alive = true;
      client.on("pong", () => { client.alive = true; });
      const opened = Date.now();
      const stats = { packetsIn: 0, bytesIn: 0 };
      const peer = active[other];
      log({ event: "open", room: tag(id), role, paired: !!peer, ray });
      if (peer) {
        peer.send("paired");
        client.send("paired");
      } else {
        client.send("waiting");
      }
      const relayClose = (code, reason) => {
        client.endedBy = "relay";
        client.endReason = reason;
        client.close(code, "Invalid relay packet");
      };

      client.on("message", (data, binary) => {
        const recipient = active[other];
        stats.packetsIn += 1;
        stats.bytesIn += data.length;
        if (!binary) return relayClose(1008, "text message");
        if (!recipient || recipient.readyState !== WebSocket.OPEN) return relayClose(1008, "no peer");
        if (data.length === 0 || data.length > (role === "viewer" ? 2048 : maxPacket)) {
          return relayClose(1008, `packet size ${data.length}`);
        }
        if (recipient.bufferedAmount > maxBuffered) {
          return relayClose(1008, `peer backlog ${recipient.bufferedAmount} bytes`);
        }
        recipient.send(data, { binary: true }, (error) => {
          if (error) {
            client.endedBy = "relay";
            client.endReason = `forwarding failed: ${error.message}`;
            client.terminate();
          }
        });
      });
      client.on("error", (error) => {
        client.endedBy ??= "network";
        client.endReason ??= error.message;
        client.terminate();
      });
      client.on("close", (code, reason) => {
        log({
          event: "close",
          room: tag(id),
          role,
          code,
          reason: reason.toString() || undefined,
          endedBy: client.endedBy ?? (code === 1006 ? "network" : "client"),
          detail: client.endReason,
          seconds: Math.round((Date.now() - opened) / 100) / 10,
          packetsIn: stats.packetsIn,
          bytesIn: stats.bytesIn,
          ray,
        });
        if (active[role] !== client) return;
        delete active[role];
        const recipient = active[other];
        if (recipient?.readyState === WebSocket.OPEN) {
          recipient.endedBy = "peer";
          recipient.endReason = `${role} left`;
          recipient.send("ended", () => recipient.close(1000, "Peer left"));
        }
        if (!active.host && !active.viewer) rooms.delete(id);
      });
    });
  });
  return server;
}

if (process.argv[1] && import.meta.url === new URL(process.argv[1], "file:").href) {
  const port = Number(process.env.PORT || 8788);
  createRelay().listen(port, process.env.HOST || "0.0.0.0", () => {
    defaultLog({ event: "listening", port });
  });
}
