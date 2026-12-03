import { validatePlugin } from "./interactions.js";

export const nativeHost = Boolean(window.ipc || window.chrome?.webview);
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
    const message = { type, id, ...payload };
    if (window.ipc) window.ipc.postMessage(JSON.stringify(message));
    else window.chrome.webview.postMessage(message);
  });
}

if (nativeHost) {
  window.__petHostReceive = (data) => {
    if (data.type === "response" && requests.has(data.id)) {
      const request = requests.get(data.id);
      clearTimeout(request.timeout);
      requests.delete(data.id);
      if (data.ok) request.resolve(data.data);
      else request.reject(new Error(data.error || "操作未完成。"));
    } else {
      window.dispatchEvent(new CustomEvent("pet:host", { detail: data }));
    }
  };
  if (!window.ipc)
    window.chrome.webview.addEventListener("message", ({ data }) => window.__petHostReceive(data));
}

export class ConfigStore extends EventTarget {
  static async open() {
    const [manifest, metadata] = await Promise.all(
      ["pet", "metadata"].map((name) =>
        fetch(`./assets/${name}.json`, { cache: "no-store" }).then((response) => {
          if (!response.ok) throw new Error("无法读取桌宠设置。");
          return response.json();
        }),
      ),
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
    return new ConfigStore(manifest, metadata, bundled, saved, imported);
  }

  constructor(manifest, metadata, bundled, config, imported) {
    super();
    this.manifest = manifest;
    this.motionDefinitions = new Map(metadata.motions.map((motion) => [motion.id, motion]));
    this.bundled = bundled;
    this.imported = imported
      .map(validatePlugin)
      .filter((plugin) => !bundled.some((item) => item.id === plugin.id));
    this.config = this.normalize(config);
    this.pendingConfig = false;
    this.saving = null;
    window.addEventListener("pet:host", ({ detail }) => {
      if (detail.type !== "config-changed") return;
      if (!this.saving) this.config = this.normalize(detail.config);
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
    this.config = config;
    this.dispatchEvent(new Event("change"));
    if (nativeHost) {
      this.pendingConfig = true;
      // Keep the newest drag value while one native write is in flight.
      this.saving ??= this.flushNative();
      return this.saving;
    } else {
      localStorage.setItem(storageKey, JSON.stringify(config));
    }
  }

  async flushNative() {
    try {
      while (this.pendingConfig) {
        await new Promise(requestAnimationFrame);
        this.pendingConfig = false;
        const response = await hostRequest("save-config", { config: this.config });
        if (!this.pendingConfig) this.config = this.normalize(response.config);
      }
      this.dispatchEvent(new Event("change"));
    } finally {
      this.saving = null;
    }
  }

  async importPlugin(value) {
    const plugin = validatePlugin(value);
    if (plugin.id.startsWith("pudding.")) throw new Error("请为自定义插件使用独立的标识。");
    if (nativeHost) {
      await this.saving;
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
