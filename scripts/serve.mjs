import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../target/site");
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".wasm": "application/wasm",
  ".png": "image/png",
};
const server = http.createServer(async (request, response) => {
  try {
    const url = new URL(request.url, "http://localhost");
    const target = path.resolve(root, "." + decodeURIComponent(url.pathname));
    if (target !== root && !target.startsWith(root + path.sep)) throw new Error("Outside site");
    const file = url.pathname.endsWith("/") ? path.join(target, "index.html") : target;
    response.setHeader("Content-Type", types[path.extname(file)] ?? "application/octet-stream");
    response.end(await fs.readFile(file));
  } catch {
    response.writeHead(404).end("Not found");
  }
});
server.listen(Number(process.argv[2] ?? 4173), "127.0.0.1", () => {
  console.log(`Preview PID ${process.pid}, http://127.0.0.1:${server.address().port}`);
});
