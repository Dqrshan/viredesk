import http from "node:http";
import { WebSocket, WebSocketServer } from "ws";

const maxPacket = 2 * 1024 * 1024 + 2048;
const maxBuffered = maxPacket * 2;
const roomPath = /^\/room\/([a-f0-9]{32})\/(host|viewer)$/;

export function createRelay() {
  const rooms = new Map();
  const server = http.createServer((request, response) => {
    if (request.method === "GET" && request.url === "/health") {
      response.writeHead(200, { "content-type": "application/json" });
      response.end(JSON.stringify({ service: "viredesk-relay", protocol: 1 }));
    } else {
      response.writeHead(404).end();
    }
  });
  const websocket = new WebSocketServer({ noServer: true, maxPayload: maxPacket });
  const heartbeat = setInterval(() => {
    for (const client of websocket.clients) {
      if (!client.alive) {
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
    if (!room && rooms.size >= 128) {
      socket.end("HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n");
      return;
    }
    if (room?.[role] || (role === "host" && room?.viewer)) {
      socket.end("HTTP/1.1 409 Conflict\r\nConnection: close\r\n\r\n");
      return;
    }
    if (role === "viewer" && !room?.host) {
      socket.end("HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
      return;
    }
    websocket.handleUpgrade(request, socket, head, (client) => {
      const active = room ?? {};
      rooms.set(id, active);
      active[role] = client;
      client.alive = true;
      client.on("pong", () => { client.alive = true; });
      const peer = active[other];
      if (peer) {
        peer.send("paired");
        client.send("paired");
      } else {
        client.send("waiting");
      }

      client.on("message", (data, binary) => {
        const recipient = active[other];
        if (!binary || !recipient || recipient.readyState !== WebSocket.OPEN ||
            data.length === 0 || data.length > (role === "viewer" ? 2048 : maxPacket) ||
            recipient.bufferedAmount > maxBuffered) {
          client.close(1008, "Invalid relay packet");
          return;
        }
        recipient.send(data, { binary: true }, (error) => {
          if (error) client.terminate();
        });
      });
      client.on("error", () => client.terminate());
      client.on("close", () => {
        if (active[role] !== client) return;
        delete active[role];
        const recipient = active[other];
        if (recipient?.readyState === WebSocket.OPEN) {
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
    console.log(`VireDesk relay listening on port ${port}`);
  });
}
