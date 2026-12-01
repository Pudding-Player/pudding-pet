import { chromium } from "playwright";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const work = path.join(root, "target/.tmp/preview");
await fs.mkdir(work, { recursive: true });
for (const key of ["TEMP", "TMP", "TMPDIR"]) process.env[key] = path.join(root, "target/tmp");
const browser = await chromium.launch({
  executablePath:
    process.env.CHROME_PATH ?? "C:/Program Files/Google/Chrome/Application/chrome.exe",
  headless: true,
  args: ["--disable-crash-reporter", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const failures = [];
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(process.argv[2] ?? "http://127.0.0.1:4173/");
  await page.waitForFunction(() => window.__viewerReady !== undefined);
  const loaded = await page.evaluate(() => window.__viewerReady);
  if (!loaded || loaded.meshes !== 22) {
    throw new Error(await page.evaluate(() => window.__viewerError ?? "Model did not load"));
  }
  await page.screenshot({ path: path.join(work, "wide-light.png"), fullPage: true });
  await page.locator('#backgrounds input[value="dark"]').check();
  await page.screenshot({ path: path.join(work, "wide-dark.png"), fullPage: true });
  await page.setViewportSize({ width: 480, height: 900 });
  await page.screenshot({ path: path.join(work, "narrow-dark.png"), fullPage: true });
  await page.locator('#backgrounds input[value="light"]').check();
  await page.screenshot({ path: path.join(work, "narrow-light.png"), fullPage: true });
  await fs.writeFile(path.join(work, "review.json"), JSON.stringify({ loaded, failures }, null, 2));
  if (failures.length) throw new Error(failures.join("\n"));
  console.log(JSON.stringify({ loaded, failures }));
} finally {
  await browser.close();
}
