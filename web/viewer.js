import { P2LPlayer, BLINK, BREATH, LOOK } from "./vendor/p2l.js";
import { MotionPlayback } from "./motion.js";

// The standalone viewer owns camera and playback state; the native player owns model evaluation.
const modelMetadata = JSON.parse(document.getElementById("modelMetadata").textContent);
const motionDefinitions = new Map(modelMetadata.motions.map((motion) => [motion.id, motion]));
const viewerState = {
  phase: "loading",
  playing: true,
  clip: "PetIdle",
  elapsed: 0,
  background: "light",
  follow: false,
  panelOpen: innerWidth > 720,
  zoom: 1,
  panX: 0,
  panY: 0,
};
const viewerUi = {
  canvas: document.getElementById("canvas"),
  stage: document.getElementById("stage"),
  workspace: document.getElementById("workspace"),
  inspector: document.getElementById("inspector"),
  panelToggle: document.getElementById("panelToggle"),
  play: document.getElementById("play"),
  playLabel: document.getElementById("playLabel"),
  playIcon: document.getElementById("playIcon"),
  replay: document.getElementById("replay"),
  timeline: document.getElementById("timeline"),
  seek: document.getElementById("seek"),
  clipName: document.getElementById("clipName"),
  clipTime: document.getElementById("clipTime"),
  clipDuration: document.getElementById("clipDuration"),
  zoom: document.getElementById("zoom"),
  zoomValue: document.getElementById("zoomValue"),
  follow: document.getElementById("follow"),
  status: document.getElementById("status"),
  statusText: document.getElementById("statusText"),
  retry: document.getElementById("retry"),
};
let modelPlayer;
let playback;
let motionChoices;
let frameRequest = 0;
let lastFrameTime = 0;
let pointerDrag = null;
let disposed = false;
let panelAnimation = null;
let longestFade = 0;
let blending = false;

// All bounded option sets use the same styled, keyboard-operable native radio semantics.
function createChoices(container, options, name, onChange, disabled = false) {
  const inputs = options.map((option) => {
    const label = document.createElement("label");
    label.className = "choice";
    const input = document.createElement("input");
    input.type = "radio";
    input.name = name;
    input.value = option.value;
    input.disabled = disabled;
    const face = document.createElement("span");
    face.className = "choice-face";
    face.textContent = option.label;
    label.append(input, face);
    container.append(label);
    input.addEventListener("change", () => {
      if (input.checked) onChange(input.value);
    });
    return input;
  });
  container.addEventListener("keydown", (event) => {
    const enabled = inputs.filter((input) => !input.disabled);
    const current = enabled.indexOf(event.target);
    if (current < 0) return;
    const columns = Number(container.dataset.columns || 1);
    const movement = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -columns,
      ArrowDown: columns,
      Home: -current,
      End: enabled.length - 1 - current,
    }[event.key];
    if (movement === undefined) return;
    event.preventDefault();
    const next = enabled[(current + movement + enabled.length) % enabled.length];
    next.checked = true;
    next.focus();
    onChange(next.value);
  });
  return {
    select(value) {
      for (const input of inputs) input.checked = input.value === value;
    },
    setDisabled(disabledValue) {
      for (const input of inputs) input.disabled = disabledValue;
    },
  };
}

function updatePlaybackControls() {
  const label = viewerState.playing ? "暂停" : "播放";
  viewerUi.playLabel.textContent = label;
  viewerUi.play.setAttribute("aria-label", `${label}动画`);
  viewerUi.play.title = `${label}动画`;
  viewerUi.playIcon.setAttribute("href", viewerState.playing ? "#icon-pause" : "#icon-play");
}

function drawCurrentFrame() {
  if (modelPlayer && viewerState.phase === "ready") modelPlayer.draw();
}

function readClipTiming() {
  const { rt, rig, clips } = modelPlayer;
  const ptr = rt.p2l_alloc(16);
  try {
    clips.forEach((id, index) => {
      // The rig supplies the original frame rate and transition lengths in seconds.
      rt.p2l_clip_info(rig, index, ptr, ptr + 4, 0, ptr + 8, ptr + 12);
      const [duration, fps, fadeIn, fadeOut] = new Float32Array(rt.memory.buffer, ptr, 4);
      Object.assign(motionDefinitions.get(id), { duration: Number(duration.toFixed(3)), fps });
      longestFade = Math.max(longestFade, fadeIn, fadeOut);
    });
  } finally {
    rt.p2l_dealloc(ptr, 16);
  }
}

function syncTimeline(time) {
  const { duration } = motionDefinitions.get(viewerState.clip);
  viewerState.elapsed = time;
  viewerUi.seek.value = String(time);
  viewerUi.seek.style.setProperty("--progress", `${(time / duration) * 100}%`);
  viewerUi.clipTime.textContent = time.toFixed(2);
  viewerUi.seek.setAttribute(
    "aria-valuetext",
    `${time.toFixed(2)} 秒，共 ${duration.toFixed(2)} 秒`,
  );
}

function seekMotion(time) {
  if (viewerState.phase !== "ready") return;
  if (viewerState.playing) setPlaying(false);
  const { rt, rig } = modelPlayer;
  const { duration } = motionDefinitions.get(viewerState.clip);
  const target = Math.max(0, Math.min(time, duration));
  if (playback.returning) playback.start(viewerState.clip);
  if (blending) {
    // seek moves clip time but leaves cross-fade age unchanged. Settle just the
    // clip layer once so a paused pose never inherits the preceding action.
    const STAGE_CLIPS = 1;
    rt.p2l_update_stages(rig, longestFade, STAGE_CLIPS);
    blending = false;
  }
  rt.p2l_clip_seek(rig, target);
  modelPlayer.update(0);
  syncTimeline(target);
  drawCurrentFrame();
}

function stepFrame(direction) {
  const { fps } = motionDefinitions.get(viewerState.clip);
  const position = viewerState.elapsed * fps;
  const frame = direction < 0 ? Math.ceil(position - 1e-4) - 1 : Math.floor(position + 1e-4) + 1;
  seekMotion(frame / fps);
}

// Use the player's local clock, including loop wrap and seeks.
function advanceFrame(now) {
  frameRequest = 0;
  if (!viewerState.playing || viewerState.phase !== "ready" || disposed) return;
  const delta = Math.min(Math.max((now - lastFrameTime) / 1000, 0), 0.1);
  lastFrameTime = now;
  playback.update(delta);
  const { rt, rig } = modelPlayer;
  if (playback.returning) {
    syncTimeline(0);
  } else if (rt.p2l_clip_finished(rig) && modelPlayer.clips.includes("PetIdle")) {
    chooseMotion("PetIdle", false);
  } else {
    syncTimeline(rt.p2l_clip_time(rig));
    if (viewerState.elapsed >= longestFade) blending = false;
  }
  modelPlayer.draw();
  frameRequest = requestAnimationFrame(advanceFrame);
}

function setPlaying(playing) {
  if (viewerState.phase !== "ready") return;
  viewerState.playing = playing;
  updatePlaybackControls();
  if (!playing) {
    cancelAnimationFrame(frameRequest);
    frameRequest = 0;
  } else if (!frameRequest) {
    if (modelPlayer.rt.p2l_clip_finished(modelPlayer.rig)) {
      modelPlayer.rt.p2l_clip_seek(modelPlayer.rig, 0);
    }
    lastFrameTime = performance.now();
    frameRequest = requestAnimationFrame(advanceFrame);
  }
}

function chooseMotion(id, explicit = true) {
  if (!modelPlayer || !modelPlayer.clips.includes(id)) return;
  viewerState.clip = id;
  playback.play(id);
  blending = true;
  const { name, duration } = motionDefinitions.get(id);
  viewerUi.clipName.textContent = name || id;
  viewerUi.clipDuration.textContent = duration.toFixed(2);
  viewerUi.seek.max = String(duration);
  viewerUi.seek.setAttribute("aria-label", `${name || id}进度`);
  syncTimeline(0);
  motionChoices.select(id);
  if (explicit) setPlaying(true);
}

function setPanelOpen(open, animate = true) {
  const wasHidden = viewerUi.inspector.hidden;
  const current = getComputedStyle(viewerUi.inspector);
  const presented = { opacity: current.opacity, transform: current.transform };
  panelAnimation?.cancel();
  viewerState.panelOpen = open;
  if (!open && viewerUi.inspector.contains(document.activeElement)) viewerUi.panelToggle.focus();
  viewerUi.inspector.inert = !open;
  viewerUi.workspace.classList.toggle("panel-closed", !open);
  viewerUi.panelToggle.setAttribute("aria-expanded", String(open));
  if (!animate) {
    viewerUi.inspector.hidden = !open;
    return;
  }
  viewerUi.inspector.hidden = false;
  const offset = innerWidth <= 720 ? "translateY(12px)" : "translateX(14px)";
  const animation = viewerUi.inspector.animate(
    [
      wasHidden ? { opacity: 0, transform: offset } : presented,
      { opacity: open ? 1 : 0, transform: open ? "translate(0, 0)" : offset },
    ],
    { duration: 180, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" },
  );
  panelAnimation = animation;
  animation.onfinish = () => {
    if (panelAnimation !== animation) return;
    viewerUi.inspector.hidden = !viewerState.panelOpen;
    panelAnimation = null;
  };
}

function applyCamera() {
  viewerUi.zoom.value = String(Math.round(viewerState.zoom * 100));
  viewerUi.zoomValue.value = `${Math.round(viewerState.zoom * 100)}%`;
  if (!modelPlayer) return;
  const scale =
    Math.min(
      viewerUi.canvas.clientWidth / modelPlayer.width,
      viewerUi.canvas.clientHeight / modelPlayer.height,
    ) * viewerState.zoom;
  Object.assign(modelPlayer.view, {
    zoom: viewerState.zoom,
    x: viewerState.panX,
    y: viewerState.panY + (modelMetadata.displayOffsetY ?? 0) * modelPlayer.height * scale,
  });
  if (!viewerState.playing) drawCurrentFrame();
}

// Preserve the rig point beneath the pointer while zooming; drag deltas stay in CSS pixels.
function setZoom(percent, anchorX = 0, anchorY = 0) {
  const nextZoom = Math.max(55, Math.min(200, Math.round(percent))) / 100;
  const ratio = nextZoom / viewerState.zoom;
  viewerState.panX = anchorX - (anchorX - viewerState.panX) * ratio;
  viewerState.panY = anchorY - (anchorY - viewerState.panY) * ratio;
  viewerState.zoom = nextZoom;
  applyCamera();
  if (pointerDrag) {
    pointerDrag.originX = pointerDrag.lastX;
    pointerDrag.originY = pointerDrag.lastY;
    pointerDrag.panX = viewerState.panX;
    pointerDrag.panY = viewerState.panY;
  }
}

function resetView() {
  viewerState.zoom = 1;
  viewerState.panX = 0;
  viewerState.panY = 0;
  modelPlayer?.lookAt(0, 0);
  applyCamera();
}

function releaseDrag() {
  if (pointerDrag && viewerUi.canvas.hasPointerCapture(pointerDrag.pointerId)) {
    viewerUi.canvas.releasePointerCapture(pointerDrag.pointerId);
  }
  pointerDrag = null;
  viewerUi.canvas.classList.remove("dragging");
}

function applyFollowing() {
  if (!modelPlayer) return;
  modelPlayer.rt.p2l_behaviors(modelPlayer.rig, BLINK | BREATH | (viewerState.follow ? LOOK : 0));
  if (!viewerState.follow) modelPlayer.lookAt(0, 0);
}

motionChoices = createChoices(
  document.getElementById("motions"),
  modelMetadata.motions
    .filter((motion) => motion.preview !== false)
    .map((motion) => ({
      value: motion.id,
      label: motion.name || motion.id,
    })),
  "motion",
  chooseMotion,
  true,
);
motionChoices.select(viewerState.clip);

createChoices(
  document.getElementById("backgrounds"),
  [
    { value: "light", label: "浅色" },
    { value: "dark", label: "深色" },
    { value: "checker", label: "棋盘" },
  ],
  "background",
  (value) => {
    viewerState.background = value;
    viewerUi.stage.dataset.background = value;
  },
).select(viewerState.background);

setPanelOpen(viewerState.panelOpen, false);
updatePlaybackControls();
viewerUi.panelToggle.addEventListener("click", () => setPanelOpen(!viewerState.panelOpen));
viewerUi.inspector.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    setPanelOpen(false);
  }
});
viewerUi.play.addEventListener("click", () => setPlaying(!viewerState.playing));
viewerUi.replay.addEventListener("click", () => chooseMotion(viewerState.clip));
viewerUi.seek.addEventListener("pointerdown", () => setPlaying(false));
viewerUi.seek.addEventListener("input", () => seekMotion(viewerUi.seek.valueAsNumber));
viewerUi.seek.addEventListener("keydown", (event) => {
  if (event.code === "Space") {
    event.preventDefault();
    if (!event.repeat) setPlaying(!viewerState.playing);
  } else if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
    event.preventDefault();
    stepFrame(event.key === "ArrowLeft" ? -1 : 1);
  }
});
document.getElementById("previousFrame").addEventListener("click", () => stepFrame(-1));
document.getElementById("nextFrame").addEventListener("click", () => stepFrame(1));
viewerUi.zoom.addEventListener("input", () => setZoom(Number(viewerUi.zoom.value)));
document.getElementById("reset").addEventListener("click", resetView);
viewerUi.follow.addEventListener("change", () => {
  viewerState.follow = viewerUi.follow.checked;
  applyFollowing();
});
viewerUi.retry.addEventListener("click", () => location.reload());

viewerUi.canvas.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || viewerState.phase !== "ready" || pointerDrag) return;
  viewerUi.canvas.focus({ preventScroll: true });
  pointerDrag = {
    pointerId: event.pointerId,
    originX: event.clientX,
    originY: event.clientY,
    lastX: event.clientX,
    lastY: event.clientY,
    panX: viewerState.panX,
    panY: viewerState.panY,
  };
  viewerUi.canvas.setPointerCapture(event.pointerId);
  viewerUi.canvas.classList.add("dragging");
});
viewerUi.canvas.addEventListener("pointermove", (event) => {
  if (!modelPlayer || viewerState.phase !== "ready") return;
  if (pointerDrag) {
    if (event.pointerId !== pointerDrag.pointerId) return;
    pointerDrag.lastX = event.clientX;
    pointerDrag.lastY = event.clientY;
    viewerState.panX = pointerDrag.panX + event.clientX - pointerDrag.originX;
    viewerState.panY = pointerDrag.panY + event.clientY - pointerDrag.originY;
    applyCamera();
  } else if (viewerState.follow) {
    const [rigX, rigY] = modelPlayer.toRig(event.clientX, event.clientY);
    modelPlayer.lookAt((rigX / modelPlayer.width) * 2 - 1, 1 - (rigY / modelPlayer.height) * 2);
  }
});
for (const type of ["pointerup", "pointercancel", "lostpointercapture"]) {
  viewerUi.canvas.addEventListener(type, releaseDrag);
}
viewerUi.canvas.addEventListener("pointerleave", () => {
  if (!pointerDrag) modelPlayer?.lookAt(0, 0);
});
viewerUi.canvas.addEventListener(
  "wheel",
  (event) => {
    if (viewerState.phase !== "ready") return;
    event.preventDefault();
    const bounds = viewerUi.canvas.getBoundingClientRect();
    setZoom(
      viewerState.zoom * 100 * Math.exp(-event.deltaY * 0.001),
      event.clientX - bounds.left - bounds.width / 2,
      event.clientY - bounds.top - bounds.height / 2,
    );
  },
  { passive: false },
);
viewerUi.canvas.addEventListener("keydown", (event) => {
  if (viewerState.phase !== "ready") return;
  const distance = event.shiftKey ? 40 : 12;
  const pan = {
    ArrowLeft: [-distance, 0],
    ArrowRight: [distance, 0],
    ArrowUp: [0, -distance],
    ArrowDown: [0, distance],
  }[event.key];
  if (pan) {
    event.preventDefault();
    viewerState.panX += pan[0];
    viewerState.panY += pan[1];
    applyCamera();
  } else if (["+", "=", "-"].includes(event.key)) {
    event.preventDefault();
    setZoom(viewerState.zoom * 100 + (event.key === "-" ? -10 : 10));
  } else if (event.key === "0") {
    event.preventDefault();
    resetView();
  } else if (event.code === "Space") {
    event.preventDefault();
    setPlaying(!viewerState.playing);
  }
});
new ResizeObserver(applyCamera).observe(viewerUi.canvas);

window.__viewerReady = (async () => {
  try {
    modelPlayer = await P2LPlayer.create(
      viewerUi.canvas,
      modelMetadata.wasm,
      modelMetadata.runtime,
    );
    modelPlayer.stop();
    playback = new MotionPlayback(modelPlayer, motionDefinitions);
    if (disposed) return null;
    window.__puddingPlayer = modelPlayer;
    if (
      modelPlayer.clips.length !== modelMetadata.motions.length ||
      modelMetadata.motions.some((motion) => !modelPlayer.clips.includes(motion.id))
    ) {
      throw new Error("Motion metadata does not match the embedded rig.");
    }
    readClipTiming();
    viewerUi.timeline.hidden = false;
    motionChoices.setDisabled(false);
    viewerState.phase = "ready";
    if (!modelPlayer.clips.includes(viewerState.clip)) viewerState.clip = modelPlayer.clips[0];
    chooseMotion(viewerState.clip, false);
    applyFollowing();
    applyCamera();
    modelPlayer.update(0);
    modelPlayer.draw();
    viewerUi.status.hidden = true;
    viewerUi.play.disabled = false;
    viewerUi.replay.disabled = false;
    if (modelPlayer.expressions.length) {
      document.getElementById("expressionSection").hidden = false;
      createChoices(
        document.getElementById("expressions"),
        [
          { value: "", label: "默认" },
          ...modelPlayer.expressions.map((id, index) => ({
            value: id,
            label:
              { smile: "微笑", sad: "低落", angry: "生气", surprised: "惊讶" }[id] ||
              `表情 ${index + 1}`,
          })),
        ],
        "expression",
        (value) => {
          modelPlayer.expression(value || null);
          setPlaying(true);
        },
      ).select("");
    }
    setPlaying(viewerState.playing);
    return {
      meshes: modelPlayer.meshes.length,
      parameters: modelPlayer.parameters.length,
      clips: modelPlayer.clips,
      expressions: modelPlayer.expressions,
    };
  } catch (error) {
    viewerState.phase = "error";
    viewerState.playing = false;
    motionChoices.setDisabled(true);
    viewerUi.play.disabled = true;
    viewerUi.replay.disabled = true;
    viewerUi.timeline.hidden = true;
    cancelAnimationFrame(frameRequest);
    modelPlayer?.stop();
    console.error("Model preview initialization failed.", error);
    viewerUi.status.classList.add("error");
    viewerUi.status.setAttribute("role", "alert");
    viewerUi.statusText.textContent = /WebGL/i.test(String(error))
      ? "浏览器的图形功能不可用，请检查硬件加速设置后重试。"
      : "模型未能打开。请重试，或重新复制完整文件后打开。";
    viewerUi.retry.hidden = false;
    updatePlaybackControls();
    window.__viewerError = String(error);
    return null;
  }
})();
// Read-only evidence hook: verification observes the same clock and camera as the controls.
window.__puddingViewer = {
  snapshot: () => ({ ...viewerState }),
};
window.addEventListener("pagehide", () => {
  disposed = true;
  panelAnimation?.cancel();
  cancelAnimationFrame(frameRequest);
  modelPlayer?.stop();
});
