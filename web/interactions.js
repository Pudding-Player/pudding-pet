import { MotionPlayback } from "./motion.js";

const events = new Set(["click", "doubleClick", "idle", "dragStart", "dragEnd"]);
const motions = new Set([
  "PetIdle",
  "Greeting",
  "Curious",
  "Cheer",
  "Bow",
  "Doze",
  "Nod",
  "ShakeHead",
  "Think",
  "Listen",
  "Surprised",
  "Stretch",
  "Dragged",
  "Land",
  "SipTea",
  "ReadBook",
]);
const expressions = new Set(["smile", "sad", "angry", "surprised"]);

export function validatePlugin(value) {
  if (!value || value.schemaVersion !== 1 || !/^[a-z0-9][a-z0-9.-]{0,63}$/.test(value.id)) {
    throw new Error("插件标识或配置版本无效。");
  }
  if (typeof value.name !== "string" || !value.name.trim() || value.name.length > 80) {
    throw new Error("插件名称不能为空或超过 80 个字符。");
  }
  if (!Array.isArray(value.rules) || value.rules.length > 64) throw new Error("插件规则无效。");
  const rules = value.rules.map((rule) => {
    if (!events.has(rule.event)) throw new Error("插件包含不支持的事件。");
    if (rule.region && !["head", "body", "feet"].includes(rule.region)) {
      throw new Error("插件包含未知的触碰部位。");
    }
    if (rule.motion && !motions.has(rule.motion)) throw new Error("插件包含未知动作。");
    if (
      rule.motions &&
      (!Array.isArray(rule.motions) ||
        !rule.motions.length ||
        rule.motions.some((id) => !motions.has(id)))
    ) {
      throw new Error("插件随机动作列表无效。");
    }
    if (rule.expression && !expressions.has(rule.expression)) throw new Error("插件包含未知表情。");
    return {
      event: rule.event,
      region: rule.region,
      motion: rule.motion,
      motions: rule.motions,
      expression: rule.expression,
      seconds:
        rule.seconds == null ? undefined : Math.max(0.5, Math.min(15, Number(rule.seconds) || 3.2)),
    };
  });
  return {
    schemaVersion: 1,
    id: value.id,
    name: value.name,
    description: String(value.description ?? "").slice(0, 240),
    version: String(value.version ?? "1.0.0").slice(0, 32),
    rules,
  };
}

export class Interactions extends EventTarget {
  constructor(player, store) {
    super();
    this.player = player;
    this.store = store;
    this.lastInput = performance.now();
    this.remaining = null;
    this.current = store.manifest.idleMotion;
    this.playback = new MotionPlayback(player, store.motionDefinitions);
    this.playback.play(this.current);
  }

  region(clientX, clientY) {
    const [x, y] = this.player.toRig(clientX, clientY);
    return this.store.manifest.regions.find(
      ({ rect }) =>
        x / this.player.width >= rect[0] &&
        y / this.player.height >= rect[1] &&
        x / this.player.width <= rect[2] &&
        y / this.player.height <= rect[3],
    )?.id;
  }

  trigger(event, region) {
    if (event === "dragStart") this.dragging = true;
    if (event === "dragEnd") this.dragging = false;
    if (event !== "idle") this.lastInput = performance.now();
    for (const plugin of [...this.store.plugins].reverse()) {
      if (this.store.config.plugins[plugin.id] === false) continue;
      const rule = plugin.rules.find(
        (item) => item.event === event && (!item.region || item.region === region),
      );
      if (!rule) continue;
      const options = [...new Set(rule.motions ?? [])];
      const eligible =
        event === "idle" && options.length > 1
          ? options.filter((id) => id !== this.lastIdleMotion)
          : options;
      const motion = rule.motion ?? eligible[Math.floor(Math.random() * eligible.length)];
      if (motion) {
        if (event === "idle") this.lastIdleMotion = motion;
        this.current = motion;
        this.playback.play(motion);
      }
      this.player.expression(rule.expression ?? null);
      const clip = this.store.motionDefinitions.get(motion);
      const requested = rule.seconds ?? clip?.duration ?? 3.2;
      const duration = clip && !clip.loop ? Math.min(clip.duration, requested) : requested;
      this.remaining = duration;
      this.dispatchEvent(
        new CustomEvent("action", { detail: { plugin: plugin.id, event, region, motion } }),
      );
      return true;
    }
    return false;
  }

  update(now, delta) {
    const advanced = this.playback.update(delta);
    if (this.remaining !== null && !this.dragging) this.remaining -= advanced;
    if (this.remaining !== null && this.remaining <= 0 && !this.dragging) {
      this.remaining = null;
      this.current = this.store.manifest.idleMotion;
      this.playback.play(this.current);
      this.player.expression(null);
    }
    if (
      this.remaining === null &&
      !this.playback.returning &&
      !this.dragging &&
      now - this.lastInput >= this.store.config.idleSeconds * 1000
    ) {
      this.lastInput = now;
      this.trigger("idle");
    }
  }
}
