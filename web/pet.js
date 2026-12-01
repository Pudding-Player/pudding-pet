import { P2LPlayer, BLINK, BREATH, LOOK } from "./vendor/p2l.js";
import { ConfigStore, hostRequest, nativeHost } from "./config.js";
import { Interactions } from "./interactions.js";

const canvas = document.getElementById("petCanvas");
const shadow = document.getElementById("groundShadow");
const menu = document.getElementById("petMenu");
const surface = document.getElementById("petSurface");
const status = document.getElementById("petStatus");
let player;
let store;
let interactions;
let dragging = null;
let clickTimer;
let frame;
let previous = 0;
let lastMask = 0;
let opaqueMask;
let renderedFrames = 0;
const maskCanvas = document.createElement("canvas");
const maskContext = maskCanvas.getContext("2d", { willReadFrequently: true });

function updateShadow() {
  if (!player || !store) return;
  const layout = player.layout();
  const feet = store.manifest.feet;
  shadow.style.left = `${layout.left + feet.x * player.width * layout.scale}px`;
  shadow.style.top = `${layout.top + feet.y * player.height * layout.scale}px`;
  shadow.style.width = `${player.width * layout.scale * store.config.shadowWidth}px`;
  shadow.style.height = `${Math.max(9, player.height * layout.scale * 0.022)}px`;
  shadow.style.filter = `blur(${store.config.shadowBlur / 2}px)`;
  shadow.style.background = `radial-gradient(ellipse,rgba(32,26,42,${store.config.shadowOpacity}),rgba(32,26,42,${store.config.shadowOpacity * 0.5}) 48%,transparent 76%)`;
}

function sampleMask() {
  const rect = canvas.getBoundingClientRect();
  maskCanvas.width = 64;
  maskCanvas.height = Math.max(1, Math.round((64 * rect.height) / rect.width));
  maskContext.clearRect(0, 0, maskCanvas.width, maskCanvas.height);
  maskContext.drawImage(canvas, 0, 0, maskCanvas.width, maskCanvas.height);
  const pixels = maskContext.getImageData(0, 0, maskCanvas.width, maskCanvas.height).data;
  opaqueMask = Uint8Array.from({ length: pixels.length / 4 }, (_, i) => pixels[i * 4 + 3]);
  if (nativeHost) {
    window.chrome.webview.postMessage({
      type: "hit-mask",
      width: maskCanvas.width,
      height: maskCanvas.height,
      data: btoa(String.fromCharCode(...opaqueMask)),
      shadow: shadow.getBoundingClientRect().toJSON(),
      canvasWidth: rect.width,
    });
  }
}

function visibleAt(event) {
  if (!opaqueMask) return false;
  const rect = canvas.getBoundingClientRect();
  const x = Math.floor(((event.clientX - rect.left) / rect.width) * maskCanvas.width);
  const y = Math.floor(((event.clientY - rect.top) / rect.height) * maskCanvas.height);
  return (
    x >= 0 &&
    x < maskCanvas.width &&
    y >= 0 &&
    y < maskCanvas.height &&
    opaqueMask[y * maskCanvas.width + x] > 20
  );
}

function render(now) {
  renderedFrames++;
  const delta = Math.min(Math.max((now - previous) / 1000, 0), 0.05);
  previous = now;
  interactions.update(now);
  player.update(delta);
  player.draw();
  updateShadow();
  if (now - lastMask > 160) {
    lastMask = now;
    sampleMask();
  }
  frame = requestAnimationFrame(render);
}

function hideMenu() {
  if (menu.hidden) return;
  const animation = menu.animate(
    [
      { opacity: 1, transform: "scale(1)" },
      { opacity: 0, transform: "scale(.97)" },
    ],
    { duration: 100 },
  );
  animation.onfinish = () => {
    menu.hidden = true;
  };
}

function openSettings() {
  if (nativeHost) hostRequest("open-settings").catch(showError);
  else window.open("./settings.html", "pudding-pet-settings", "width=460,height=700");
}

function showError(error) {
  status.textContent = error.message || String(error);
  status.hidden = false;
}

canvas.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || !visibleAt(event)) return;
  hideMenu();
  dragging = {
    id: event.pointerId,
    x: event.screenX,
    y: event.screenY,
    moved: false,
    region: interactions.region(event.clientX, event.clientY),
  };
  canvas.setPointerCapture(event.pointerId);
});
canvas.addEventListener("pointermove", (event) => {
  if (store?.config.follow) {
    const [x, y] = player.toRig(event.clientX, event.clientY);
    player.lookAt((x / player.width) * 2 - 1, 1 - (y / player.height) * 2);
  }
  if (!dragging || dragging.id !== event.pointerId) return;
  if (!dragging.moved && Math.hypot(event.screenX - dragging.x, event.screenY - dragging.y) > 5) {
    dragging.moved = true;
    if (!nativeHost) {
      const rect = surface.getBoundingClientRect();
      surface.style.left = `${rect.left}px`;
      surface.style.top = `${rect.top}px`;
      surface.style.bottom = "auto";
      surface.style.transform = "none";
    }
    document.body.classList.add("dragging");
    interactions.trigger("dragStart", dragging.region);
    if (nativeHost) window.chrome.webview.postMessage({ type: "drag-start" });
  }
  if (!dragging.moved) return;
  if (nativeHost) window.chrome.webview.postMessage({ type: "drag-move" });
  else {
    const dx = event.screenX - dragging.x;
    const dy = event.screenY - dragging.y;
    surface.style.left = `${Number.parseFloat(surface.style.left) + dx}px`;
    surface.style.top = `${Number.parseFloat(surface.style.top) + dy}px`;
    dragging.x = event.screenX;
    dragging.y = event.screenY;
  }
});
function finishPointer(event) {
  if (!dragging || dragging.id !== event.pointerId) return;
  const previousDrag = dragging;
  dragging = null;
  document.body.classList.remove("dragging");
  if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
  if (previousDrag.moved) {
    interactions.trigger("dragEnd", previousDrag.region);
    if (nativeHost) window.chrome.webview.postMessage({ type: "drag-end" });
    else {
      const rect = surface.getBoundingClientRect();
      surface.style.left = `${Math.max(16, Math.min(innerWidth - rect.width - 16, rect.left))}px`;
      surface.style.top = `${Math.max(76, Math.min(innerHeight - rect.height - 16, rect.top))}px`;
    }
  } else if (event.type === "pointerup") {
    clearTimeout(clickTimer);
    if (event.detail === 2) interactions.trigger("doubleClick", previousDrag.region);
    else clickTimer = setTimeout(() => interactions.trigger("click", previousDrag.region), 220);
  }
}
canvas.addEventListener("pointerup", finishPointer);
canvas.addEventListener("pointercancel", finishPointer);
canvas.addEventListener("lostpointercapture", (event) => {
  if (dragging?.id === event.pointerId) finishPointer(event);
});
canvas.addEventListener("dblclick", (event) => {
  if (!visibleAt(event)) return;
  clearTimeout(clickTimer);
  interactions.trigger("doubleClick", interactions.region(event.clientX, event.clientY));
});
canvas.addEventListener("contextmenu", (event) => {
  event.preventDefault();
  if (!visibleAt(event)) return;
  if (nativeHost) {
    hostRequest("context-menu").catch(showError);
    return;
  }
  menu.hidden = false;
  menu.style.left = `${Math.min(event.clientX, innerWidth - 206)}px`;
  menu.style.top = `${Math.min(event.clientY, innerHeight - 210)}px`;
  menu.querySelector("button").focus();
});
menu.addEventListener("click", ({ target }) => {
  const action = target.closest("[data-action]")?.dataset.action;
  hideMenu();
  if (action === "greet") interactions.trigger("click", "body");
  if (action === "settings") openSettings();
  if (action === "reset") {
    surface.removeAttribute("style");
  }
  if (action === "close") window.location.href = "./";
});
document
  .getElementById("resetPlacement")
  .addEventListener("click", () => surface.removeAttribute("style"));
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") hideMenu();
  if (event.key === "Enter" || event.key === " ") {
    if (document.activeElement === canvas) {
      event.preventDefault();
      interactions.trigger("click", "body");
    }
  }
});

window.__petReady = (async () => {
  try {
    if (!nativeHost) {
      document.body.classList.add("preview");
      document.getElementById("previewToolbar").hidden = false;
    }
    store = await ConfigStore.open();
    player = await P2LPlayer.create(canvas, store.manifest.wasm, store.manifest.runtime);
    player.stop();
    const apply = () => {
      document.documentElement.style.setProperty("--pet-scale", store.config.scale / 100);
      player.behaviors(BLINK | BREATH | (store.config.follow ? LOOK : 0));
      if (!store.config.follow) player.lookAt(0, 0);
    };
    apply();
    store.addEventListener("change", apply);
    interactions = new Interactions(player, store);
    player.update(0);
    player.draw();
    sampleMask();
    status.hidden = true;
    document.body.classList.add("ready");
    previous = performance.now();
    frame = requestAnimationFrame(render);
    if (nativeHost)
      window.chrome.webview.postMessage({ type: "ready", meshes: player.meshes.length });
    window.__pet = {
      player,
      store,
      interactions,
      snapshot: () => ({
        motion: interactions.current,
        config: store.config,
        plugins: store.plugins.map(({ id }) => id),
        native: nativeHost,
        renderedFrames,
        shadow: shadow.getBoundingClientRect().toJSON(),
      }),
    };
    return { meshes: player.meshes.length, plugins: store.plugins.length };
  } catch (error) {
    showError(error);
    window.__petError = String(error);
    if (nativeHost) window.chrome.webview.postMessage({ type: "failed", error: String(error) });
    return null;
  }
})();
window.addEventListener("pagehide", () => {
  cancelAnimationFrame(frame);
  clearTimeout(clickTimer);
  player?.dispose();
});
