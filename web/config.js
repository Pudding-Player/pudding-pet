import { validatePlugin } from "./interactions.js";

export const nativeHost = Boolean(window.chrome?.webview);
const storageKey = "pudding-pet.config.v1";
const pluginKey = "pudding-pet.plugins.v1";
const requests = new Map();

export function hostRequest(type, payload = {}) {
  if (!nativeHost) return Promise.resolve(null);
  const id = crypto.randomUUID();
  return new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      requests.delete(id);
      reject(new Error("桌面窗口未响应，请重新打开设置。"));
    }, 8000);
    requests.set(id, { resolve, reject, timeout });
    window.chrome.webview.postMessage({ type, id, ...payload });
  });
}

if (nativeHost) {
  window.chrome.webview.addEventListener("message", ({ data }) => {
    if (data.type === "response" && requests.has(data.id)) {
      const request = requests.get(data.id);
      clearTimeout(request.timeout);
      requests.delete(data.id);
      if (data.ok) request.resolve(data.data);
      else request.reject(new Error(data.error || "操作未完成。"));
    } else {
      window.dispatchEvent(new CustomEvent("pet:host", { detail: data }));
    }
  });
}

export class ConfigStore extends EventTarget {
  static async open() {
    const manifest = await fetch("./assets/pet.json", { cache: "no-store" }).then((response) =>
      response.json(),
    );
    const bundled = await Promise.all(
      manifest.plugins.map(async (url) =>
        validatePlugin(await fetch(url).then((response) => response.json())),
      ),
    );
    let saved = {};
    let imported = [];
    if (nativeHost) {
      const response = await hostRequest("get-config");
      saved = response.config;
      imported = response.plugins;
    } else {
      try {
        saved = JSON.parse(localStorage.getItem(storageKey) || "{}");
        imported = JSON.parse(localStorage.getItem(pluginKey) || "[]");
      } catch {
        saved = {};
      }
    }
    return new ConfigStore(manifest, bundled, saved, imported);
  }

  constructor(manifest, bundled, config, imported) {
    super();
    this.manifest = manifest;
    this.bundled = bundled;
    this.imported = imported
      .map(validatePlugin)
      .filter((plugin) => !bundled.some((item) => item.id === plugin.id));
    this.config = this.normalize(config);
    window.addEventListener("pet:host", ({ detail }) => {
      if (detail.type !== "config-changed") return;
      this.config = this.normalize(detail.config);
      if (detail.plugins) this.imported = detail.plugins.map(validatePlugin);
      this.dispatchEvent(new Event("change"));
    });
    window.addEventListener("storage", ({ key }) => {
      if (nativeHost || ![storageKey, pluginKey].includes(key)) return;
      try {
        this.config = this.normalize(JSON.parse(localStorage.getItem(storageKey) || "{}"));
        this.imported = JSON.parse(localStorage.getItem(pluginKey) || "[]").map(validatePlugin);
        this.dispatchEvent(new Event("change"));
      } catch {
        // An incomplete external write does not replace the active scene.
      }
    });
  }

  get plugins() {
    return [...this.bundled, ...this.imported];
  }

  normalize(config) {
    const defaults = this.manifest.defaults;
    const result = { ...defaults, ...config, plugins: { ...defaults.plugins, ...config?.plugins } };
    for (const [key, min, max] of [
      ["scale", 60, 160],
      ["shadowOpacity", 0, 0.5],
      ["shadowWidth", 0.12, 0.5],
      ["shadowBlur", 2, 24],
      ["idleSeconds", 15, 120],
    ]) {
      const value = Number(result[key]);
      result[key] = Math.min(max, Math.max(min, Number.isFinite(value) ? value : defaults[key]));
    }
    return result;
  }

  async save(patch) {
    const config = this.normalize({ ...this.config, ...patch });
    if (nativeHost) {
      const response = await hostRequest("save-config", { config });
      this.config = this.normalize(response.config);
    } else {
      localStorage.setItem(storageKey, JSON.stringify(config));
      this.config = config;
    }
    this.dispatchEvent(new Event("change"));
  }

  async importPlugin(value) {
    const plugin = validatePlugin(value);
    if (plugin.id.startsWith("pudding.")) throw new Error("请为自定义插件使用独立的标识。");
    if (nativeHost) {
      const response = await hostRequest("import-plugin", { plugin });
      this.config = this.normalize(response.config);
      this.imported = response.plugins.map(validatePlugin);
      this.dispatchEvent(new Event("change"));
      return;
    }
    this.imported = [...this.imported.filter((item) => item.id !== plugin.id), plugin];
    if (!nativeHost) localStorage.setItem(pluginKey, JSON.stringify(this.imported));
    await this.save({ plugins: { ...this.config.plugins, [plugin.id]: true } });
  }
}
