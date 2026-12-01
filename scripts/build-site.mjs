import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const output = path.join(root, "target/site");
await fs.mkdir(path.join(output, "assets"), { recursive: true });
await fs.mkdir(path.join(output, "vendor"), { recursive: true });
const read = (name) => fs.readFile(path.join(root, name), "utf8");
let template = await read("web/index.html");
template = template
  .replace("{{STYLES}}", await read("web/viewer.css"))
  .replace("{{METADATA}}", await read("assets/models/sandrone/metadata.json"))
  .replace("{{AVATAR}}", "./assets/avatar.png");
if (template.includes("{{")) throw new Error("Unresolved viewer template token");
await fs.writeFile(path.join(output, "index.html"), template);
for (const [source, destination] of [
  ["web/viewer.js", "viewer.js"],
  ["web/vendor/p2l.js", "vendor/p2l.js"],
  ["assets/models/sandrone/avatar.p2lrt", "assets/avatar.p2lrt"],
  ["assets/runtime/p2l_runtime.wasm", "assets/p2l_runtime.wasm"],
  ["assets/ui/avatar.png", "assets/avatar.png"],
]) {
  await fs.copyFile(path.join(root, source), path.join(output, destination));
}
await fs.writeFile(path.join(output, ".nojekyll"), "");
console.log(`Built ${output}`);
