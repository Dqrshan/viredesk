import { DurableObject } from "cloudflare:workers";

const route = /^\/room\/([a-f0-9]{32})\/(host|viewer)$/;
const maxPacket = 2 * 1024 * 1024 + 2048;
const viewerPacket = 2048;

export default {
  fetch(request, env) {
    const { pathname } = new URL(request.url);
    if (request.method === "GET" && pathname === "/health") {
      return Response.json({ service: "viredesk-relay", protocol: 1 });
    }

    const match = route.exec(pathname);
    if (!match) return new Response("Room not found", { status: 404 });
    if (request.method !== "GET" || request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("WebSocket required", { status: 426 });
    }

    return env.ROOMS.getByName(match[1]).fetch(request);
  },
};

export class RelayRoom extends DurableObject {
  traffic = new WeakMap();

  fetch(request) {
    const role = route.exec(new URL(request.url).pathname)[2];
    const other = role === "host" ? "viewer" : "host";
    if (this.ctx.getWebSockets(role).length)
      return new Response("Seat already occupied", { status: 409 });
    const [peer] = this.ctx.getWebSockets(other);
    if (role === "viewer" && !peer)
      return new Response("Invite missing or expired", { status: 404 });
    if (role === "host" && peer)
      return new Response("Previous session is closing", { status: 409 });

    const { 0: client, 1: server } = new WebSocketPair();
    server.binaryType = "arraybuffer";
    this.ctx.acceptWebSocket(server, [role]);
    server.serializeAttachment({ role, paired: !!peer });
    if (peer) {
      peer.serializeAttachment({ role: other, paired: true });
      peer.send("paired");
      server.send("paired");
    } else {
      server.send("waiting");
    }
    return new Response(null, { status: 101, webSocket: client });
  }

  webSocketMessage(socket, packet) {
    const { role, paired, closed } = socket.deserializeAttachment();
    if (closed) return;
    const [peer] = this.ctx.getWebSockets(role === "host" ? "viewer" : "host");
    if (!(packet instanceof ArrayBuffer) || packet.byteLength === 0
        || packet.byteLength > (role === "host" ? maxPacket : viewerPacket) || !paired || !peer) {
      this.end(socket, 1008, "Invalid relay packet");
      return;
    }
    if (!this.allow(socket, role, packet.byteLength)) {
      this.end(socket, 1008, "Relay traffic limit");
      return;
    }
    try {
      peer.send(packet);
    } catch {
      this.end(socket, 1011, "Forwarding failed");
    }
  }

  allow(socket, role, size) {
    const now = Date.now();
    let window = this.traffic.get(socket);
    if (!window || now - window.start >= 1000) {
      window = { start: now, count: 0, bytes: 0 };
      this.traffic.set(socket, window);
    }
    window.count += 1;
    window.bytes += size;
    return window.count <= (role === "host" ? 24 : 400)
      && window.bytes <= (role === "host" ? 16 * maxPacket : 400 * viewerPacket);
  }

  webSocketClose(socket) {
    this.end(socket, 1000, "Peer left");
    // Acknowledge the close even if this room already initiated it.
    if (socket.readyState === WebSocket.CLOSING) socket.close();
  }

  webSocketError(socket) {
    this.end(socket, 1011, "Connection failed");
  }

  end(socket, code, reason) {
    const seat = socket.deserializeAttachment();
    if (!seat || seat.closed) return;
    const peers = seat.paired ? this.ctx.getWebSockets(seat.role === "host" ? "viewer" : "host") : [];
    const endpoints = [...peers, socket];
    // Mark both ends before closing so a delayed event cannot affect a new pair.
    for (const endpoint of endpoints) {
      endpoint.serializeAttachment({ ...endpoint.deserializeAttachment(), closed: true });
    }
    for (const peer of peers) {
      if (peer.readyState === WebSocket.OPEN) {
        peer.send("ended");
        peer.close(code, reason);
      }
    }
    if (socket.readyState === WebSocket.OPEN) socket.close(code, reason);
  }
}
