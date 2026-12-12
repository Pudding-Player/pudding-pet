import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const output = path.join(root, "target/site");
await fs.mkdir(path.join(output, "assets"), { recursive: true });
await fs.mkdir(path.join(output, "vendor"), { recursive: true });
await fs.mkdir(path.join(output, "plugins"), { recursive: true });
const read = (name) => fs.readFile(path.join(root, name), "utf8");
const hash = createHash("sha256");
for (const directory of ["web", "plugins"]) {
  const files = (await fs.readdir(path.join(root, directory), { recursive: true })).sort();
  for (const file of files) {
    const source = path.join(root, directory, file);
    if ((await fs.stat(source)).isFile()) hash.update(await fs.readFile(source));
  }
}
for (const input of [
  "assets/models/sandrone/avatar.p2lrt",
  "assets/models/sandrone/pet.json",
  "assets/models/sandrone/metadata.json",
  "assets/runtime/p2l_runtime.wasm",
  "assets/ui/avatar.png",
]) {
  hash.update(await fs.readFile(path.join(root, input)));
}
const revision = hash.digest("hex").slice(0, 12);
const versioned = (url) => `${url}?v=${revision}`;
const versionHtml = (text) => text.replace(/((?:src|href)="\.\/[^"?#]+)(")/g, `$1?v=${revision}$2`);
const metadata = JSON.parse(await read("assets/models/sandrone/metadata.json"));
const manifest = JSON.parse(await read("assets/models/sandrone/pet.json"));
metadata.displayOffsetY = manifest.displayOffsetY;
metadata.runtime = versioned("./assets/avatar.p2lrt");
metadata.wasm = versioned("./assets/p2l_runtime.wasm");
let template = await read("web/index.html");
template = template
  .replace("{{STYLES}}", await read("web/viewer.css"))
  .replace("{{METADATA}}", JSON.stringify(metadata))
  .replace("{{AVATAR}}", "./assets/avatar.png");
if (template.includes("{{")) throw new Error("Unresolved viewer template token");
await fs.writeFile(path.join(output, "index.html"), versionHtml(template));
for (const [source, destination] of [
  ["web/viewer.js", "viewer.js"],
  ["web/motion.js", "motion.js"],
  ["web/vendor/p2l.js", "vendor/p2l.js"],
  ["assets/models/sandrone/avatar.p2lrt", "assets/avatar.p2lrt"],
  ["assets/runtime/p2l_runtime.wasm", "assets/p2l_runtime.wasm"],
  ["assets/ui/avatar.png", "assets/avatar.png"],
  ["assets/models/sandrone/pet.json", "assets/pet.json"],
  ["assets/models/sandrone/metadata.json", "assets/metadata.json"],
  ["web/pet.html", "pet.html"],
  ["web/pet.js", "pet.js"],
  ["web/pet.css", "pet.css"],
  ["web/config.js", "config.js"],
  ["web/interactions.js", "interactions.js"],
  ["web/settings.html", "settings.html"],
  ["web/settings.js", "settings.js"],
  ["web/settings.css", "settings.css"],
  ["web/viewer.css", "viewer.css"],
  ["plugins/interactions.json", "plugins/interactions.json"],
  ["plugins/idle.json", "plugins/idle.json"],
  ["THIRD_PARTY_NOTICES.txt", "THIRD_PARTY_NOTICES.txt"],
  ["LICENSE", "LICENSE.txt"],
]) {
  const target = path.join(output, destination);
  if (source.endsWith(".js")) {
    const text = (await read(source)).replace(/(from\s+"\.\/[^"?]+\.js)(")/g, `$1?v=${revision}$2`);
    await fs.writeFile(target, text);
  } else if (source.endsWith(".html")) {
    await fs.writeFile(target, versionHtml(await read(source)));
  } else if (destination === "assets/pet.json") {
    await fs.writeFile(target, JSON.stringify({
      ...manifest,
      runtime: metadata.runtime,
      wasm: metadata.wasm,
    }));
  } else {
    await fs.copyFile(path.join(root, source), target);
  }
}
await fs.writeFile(path.join(output, ".nojekyll"), "");
console.log(`Built ${output}`);
