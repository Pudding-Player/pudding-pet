// A prop motion has its own time-driven sleeve, grip and object tracks.
// Cross-fading their numeric values independently rewinds the sleeve while
// the hand stays put. Travel along the authored path to a free-hand pose.
export class MotionPlayback {
  constructor(player, definitions) {
    this.player = player;
    this.definitions = definitions;
    this.current = null;
    this.returning = null;
  }

  play(id) {
    if (this.returning) {
      this.returning.next = id;
      return;
    }
    const clip = this.definitions.get(this.current);
    const { rt, rig } = this.player;
    if (clip?.returnViaEndpoint && !rt.p2l_clip_finished(rig)) {
      const start = rt.p2l_clip_time(rig);
      const end = start < clip.duration / 2 ? 0 : clip.duration;
      const distance = Math.abs(end - start);
      if (distance > 0.03) {
        this.returning = {
          start,
          end,
          next: id,
          elapsed: 0,
          duration: Math.min(distance, 0.18 + distance * 0.17),
        };
        return;
      }
    }
    this.start(id);
  }

  start(id) {
    this.returning = null;
    this.current = id;
    this.player.play(id);
  }

  update(dt) {
    const r = this.returning;
    if (!r) {
      this.player.update(dt);
      return dt;
    }
    r.elapsed += dt;
    if (r.elapsed >= r.duration) {
      const remaining = r.elapsed - r.duration;
      this.start(r.next);
      this.player.update(remaining);
      return remaining;
    }
    const u = r.elapsed / r.duration;
    const t = r.start + (r.end - r.start) * u * u * (3 - 2 * u);
    const { rt, rig } = this.player;
    rt.p2l_clip_seek(rig, t);
    this.player.update(0);
    return 0;
  }
}
