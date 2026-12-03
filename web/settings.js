import { ConfigStore, nativeHost, hostRequest } from "./config.js";

const status = document.getElementById("settingsStatus");
let store;
const ranges = {
  scale: { factor: 1, suffix: "%" },
  shadowOpacity: { factor: 100, suffix: "%" },
  shadowWidth: { factor: 100, suffix: "%" },
  shadowBlur: { factor: 1, suffix: "" },
  idleSeconds: { factor: 1, suffix: " 秒" },
};

function showError(error) {
  status.classList.add("error");
  status.textContent = error.message || String(error);
}

async function save(patch) {
  try {
    await store.save(patch);
    status.classList.remove("error");
    status.textContent = "已保存";
  } catch (error) {
    showError(error);
  }
}

function renderPlugins() {
  const container = document.getElementById("plugins");
  const existing = new Map([...container.children].map((element) => [element.dataset.id, element]));
  for (const plugin of store.plugins) {
    let row = existing.get(plugin.id);
    if (!row) {
      row = document.createElement("div");
      row.className = "plugin-row";
      row.dataset.id = plugin.id;
      const label = document.createElement("label");
      label.className = "toggle-row";
      const name = document.createElement("span");
      name.textContent = plugin.name;
      const toggle = document.createElement("span");
      toggle.className = "switch";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.addEventListener("change", () =>
        save({ plugins: { ...store.config.plugins, [plugin.id]: input.checked } }),
      );
      const track = document.createElement("span");
      track.className = "switch-track";
      track.ariaHidden = "true";
      toggle.append(input, track);
      label.append(name, toggle);
      const description = document.createElement("p");
      description.textContent = plugin.description;
      row.append(label, description);
      container.append(row);
    }
    row.querySelector("input").checked = store.config.plugins[plugin.id] !== false;
    existing.delete(plugin.id);
  }
  for (const row of existing.values()) row.remove();
}

function render() {
  for (const [id, { factor, suffix }] of Object.entries(ranges)) {
    const value = Math.round(store.config[id] * factor);
    document.getElementById(id).value = value;
    document.getElementById(id + "Value").textContent = value + suffix;
  }
  for (const id of ["topmost", "snap", "clickThrough", "follow"]) {
    document.getElementById(id).checked = store.config[id];
  }
  renderPlugins();
}

const closePet = document.getElementById("closePet");
if (!nativeHost) closePet.textContent = "返回桌宠";
closePet.addEventListener("click", async () => {
  if (nativeHost) {
    try {
      await store.saving;
      await hostRequest("close-pet");
    } catch (error) {
      showError(error);
    }
  } else {
    window.location.href = "./pet.html";
  }
});
document
  .getElementById("importPlugin")
  .addEventListener("click", () => document.getElementById("pluginFile").click());
document.getElementById("pluginFile").addEventListener("change", async ({ target }) => {
  try {
    const file = target.files[0];
    if (!file) return;
    if (file.size > 262144) throw new Error("插件文件不能超过 256 KB。");
    await store.importPlugin(JSON.parse(await file.text()));
    status.textContent = "插件已导入并启用";
    status.classList.remove("error");
    render();
  } catch (error) {
    showError(error);
  } finally {
    target.value = "";
  }
});

window.__settingsReady = (async () => {
  try {
    store = await ConfigStore.open();
    document.getElementById("nativeSettings").hidden = !nativeHost;
    store.addEventListener("change", render);
    for (const [id, { factor, suffix }] of Object.entries(ranges)) {
      const input = document.getElementById(id);
      input.addEventListener("input", () => {
        document.getElementById(id + "Value").textContent = input.value + suffix;
        save({ [id]: Number(input.value) / factor });
      });
    }
    for (const id of ["topmost", "snap", "clickThrough", "follow"]) {
      document
        .getElementById(id)
        .addEventListener("change", ({ target }) => save({ [id]: target.checked }));
    }
    render();
    window.__petSettings = store;
    if (nativeHost) {
      const container = document.getElementById("motionList");
      for (const motion of store.motionDefinitions.values()) {
        if (motion.preview === false) continue;
        const button = document.createElement("button");
        button.className = "button";
        button.textContent = motion.name || motion.id;
        button.addEventListener("click", () =>
          hostRequest("play-motion", { motion: motion.id }).catch(showError),
        );
        container.append(button);
      }
      document.getElementById("motionSection").hidden = false;
      if (location.hash === "#motions")
        document
          .getElementById("motionSection")
          .scrollIntoView({ behavior: "smooth", block: "start" });
    }
    return true;
  } catch (error) {
    showError(error);
    return false;
  }
})();
