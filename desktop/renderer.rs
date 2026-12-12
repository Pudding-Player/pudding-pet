use crate::{
    config::{Config, Result},
    content,
};
use p2l_runtime::ffi::*;
use std::{collections::HashMap, ffi::CStr, slice};

struct Level {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}
struct Mesh {
    uv: Vec<[f32; 2]>,
    positions: Vec<[f32; 2]>,
    indices: Vec<u32>,
    texture: usize,
    levels: Vec<Level>,
    outline: Vec<[bool; 3]>,
    masks: Vec<u32>,
    inverted: bool,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Placement {
    feet: Feet,
    #[serde(default)]
    display_offset_y: f32,
}
#[derive(serde::Deserialize)]
struct Feet {
    x: f32,
    y: f32,
}
// A cup or book cannot fade independently of the hand gripping it.
// Finish the nearer half of its pose track before starting the next clip.
struct ReturnMotion {
    start: f32,
    end: f32,
    duration: f32,
    elapsed: f32,
    next: usize,
}
pub struct Renderer {
    returning: Option<ReturnMotion>,
    rig: *mut Handle,
    meshes: Vec<Mesh>,
    mask_pixels: Vec<u8>,
    layer_pixels: Vec<u8>,
    pub width: f32,
    pub height: f32,
    ground: [f32; 2],
    display_offset_y: f32,
    pub motion: String,
    clips: Vec<String>,
    expressions: Vec<String>,
    scale: f32,
    left: f32,
    top: f32,
    lift: f32,
    drag_body: i32,
    drag_hair: i32,
    hop_parameter: i32,
}

impl Renderer {
    pub fn new() -> Result<Self> {
        let placement: Placement = serde_json::from_str(content::MANIFEST)?;
        unsafe {
            let mut error = [0i8; 512];
            let rig = p2l_rig_load(
                content::MODEL.as_ptr(),
                content::MODEL.len(),
                error.as_mut_ptr(),
                error.len(),
            );
            if rig.is_null() {
                return Err(CStr::from_ptr(error.as_ptr())
                    .to_string_lossy()
                    .into_owned()
                    .into());
            }
            let (mut width, mut height) = (0., 0.);
            p2l_canvas(rig, &mut width, &mut height);
            let clips = (0..p2l_clip_count(rig))
                .map(|i| {
                    CStr::from_ptr(p2l_clip_id(rig, i))
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            let expressions = (0..p2l_expression_count(rig))
                .map(|i| {
                    CStr::from_ptr(p2l_expression_id(rig, i))
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            let mut meshes = Vec::new();
            for i in 0..p2l_mesh_count(rig) {
                if p2l_mesh_blend(rig, i, std::ptr::null_mut()) != 0 {
                    return Err("Unsupported model blend mode".into());
                }
                let count = p2l_mesh_vertex_count(rig, i) as usize;
                let uv = slice::from_raw_parts(p2l_mesh_uvs(rig, i), count * 2)
                    .chunks_exact(2)
                    .map(|p| [p[0], p[1]])
                    .collect();
                let mut n = 0;
                let indices =
                    slice::from_raw_parts(p2l_mesh_indices(rig, i, &mut n), n as usize).to_vec();
                let mut inverted = false;
                let n = p2l_mesh_masks(rig, i, std::ptr::null_mut(), 0, &mut inverted);
                let mut masks = vec![0; n as usize];
                p2l_mesh_masks(rig, i, masks.as_mut_ptr(), n, &mut inverted);
                meshes.push(Mesh {
                    uv,
                    positions: vec![[0.; 2]; count],
                    outline: outline_edges(&indices),
                    indices,
                    texture: p2l_mesh_texture(rig, i) as usize,
                    levels: Vec::new(),
                    masks,
                    inverted,
                });
            }
            // Keep one decoded page at a time. Padded tiles prevent neighbouring
            // artwork leaking into the smaller mip levels of a moving mesh.
            for i in 0..p2l_texture_count(rig) {
                if !meshes.iter().any(|m| m.texture == i as usize) {
                    continue;
                }
                let (mut len, mut w, mut h) = (0, 0, 0);
                let png = p2l_texture_png(rig, i, &mut len, &mut w, &mut h);
                let page = image::load_from_memory(slice::from_raw_parts(png, len))?.into_rgba8();
                for mesh in meshes.iter_mut().filter(|m| m.texture == i as usize) {
                    mesh.levels = tile_levels(&page, &mut mesh.uv);
                }
            }
            let mut renderer = Self {
                returning: None,
                rig,
                meshes,
                mask_pixels: Vec::new(),
                layer_pixels: Vec::new(),
                width,
                height,
                ground: [placement.feet.x, placement.feet.y],
                display_offset_y: placement.display_offset_y,
                motion: String::new(),
                clips,
                expressions,
                scale: 1.,
                left: 0.,
                top: 0.,
                lift: 0.,
                drag_body: p2l_parameter_index(rig, c"ParamBodyAngleZ".as_ptr()),
                drag_hair: p2l_parameter_index(rig, c"ParamCurlSwing".as_ptr()),
                hop_parameter: p2l_parameter_index(rig, c"ParamSkelHop".as_ptr()),
            };
            renderer.behaviors(false);
            renderer.play("PetIdle");
            Ok(renderer)
        }
    }
    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }
    pub fn play(&mut self, id: &str) {
        let Some(next) = self.clips.iter().position(|v| v == id) else {
            return;
        };
        if let Some(r) = self.returning.as_mut() {
            r.next = next;
            return;
        }
        if let Some(clip) =
            crate::config::motion_definition(&self.motion).filter(|c| c.return_via_endpoint)
        {
            let start = unsafe { p2l_clip_time(self.rig) };
            let end = if start < clip.duration as f32 / 2. {
                0.
            } else {
                clip.duration as f32
            };
            let distance = (start - end).abs();
            if distance > 0.03 {
                self.returning = Some(ReturnMotion {
                    start,
                    end,
                    next,
                    elapsed: 0.,
                    duration: distance.min(0.18 + 0.17 * distance),
                });
                return;
            }
        }
        self.start(next);
    }
    fn start(&mut self, index: usize) {
        unsafe { p2l_play(self.rig, index as i32) };
        self.motion.clone_from(&self.clips[index]);
    }
    fn advance(&mut self, dt: f32) -> f32 {
        let mut advanced = dt;
        if let Some(r) = self.returning.as_mut() {
            r.elapsed += dt;
            if r.elapsed < r.duration {
                let u = r.elapsed / r.duration;
                let time = r.start + (r.end - r.start) * u * u * (3. - 2. * u);
                unsafe {
                    p2l_clip_seek(self.rig, time);
                    p2l_update(self.rig, 0.);
                }
                return 0.;
            }
            advanced = r.elapsed - r.duration;
            let next = r.next;
            self.returning = None;
            self.start(next);
        }
        unsafe { p2l_update(self.rig, advanced) };
        advanced
    }
    pub fn expression(&mut self, id: Option<&str>) {
        unsafe {
            p2l_expression(
                self.rig,
                id.and_then(|id| self.expressions.iter().position(|v| v == id))
                    .map_or(-1, |i| i as i32),
            );
        }
    }
    pub fn behaviors(&mut self, follow: bool) {
        unsafe {
            p2l_behaviors(self.rig, if follow { 7 } else { 3 });
            if !follow {
                p2l_look_at(self.rig, 0., 0.);
            }
        }
    }
    pub fn look(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        unsafe {
            p2l_look_at(
                self.rig,
                (p.0 / self.width * 2. - 1.).clamp(-1., 1.),
                (1. - p.1 / self.height * 2.).clamp(-1., 1.),
            );
        }
    }
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.left) / self.scale,
            (y - self.top - self.lift) / self.scale,
        )
    }
    pub fn ground_height(&self) -> f32 {
        self.ground[1] + self.display_offset_y
    }
    pub fn drag_sway(&mut self, roll: f32) {
        let weight = (roll.abs() / 0.8).min(1.);
        unsafe {
            if self.drag_body >= 0 {
                p2l_set_parameter_override(self.rig, self.drag_body as u32, roll, weight);
            }
            if self.drag_hair >= 0 {
                p2l_set_parameter_override(self.rig, self.drag_hair as u32, roll * 0.17, weight);
            }
        }
    }
    pub fn render(
        &mut self,
        pixels: &mut [u8],
        w: usize,
        h: usize,
        dt: f32,
        config: &Config,
        dragging: bool,
    ) -> f32 {
        let advanced = self.advance(dt.clamp(0., 0.1));
        unsafe {
            let hop = if self.hop_parameter >= 0 {
                (*p2l_parameter_current(self.rig).add(self.hop_parameter as usize)).clamp(0., 1.)
            } else {
                0.
            };
            self.scale = (w as f32 / self.width).min(h as f32 / self.height);
            self.left = (w as f32 - self.width * self.scale) / 2.;
            self.top = (h as f32 - self.height * self.scale) / 2.;
            self.top += self.display_offset_y * self.height * self.scale;
            self.lift += ((if dragging { -7. } else { 0. }) - self.lift) * (dt * 16.).min(1.);
            pixels.fill(0);
            shadow(
                pixels,
                w,
                h,
                self.left + self.width * self.scale * self.ground[0],
                self.top + self.height * self.scale * self.ground[1],
                self.width * self.scale * config.shadow_width as f32,
                config,
                dragging,
                hop,
            );
            for (i, mesh) in self.meshes.iter_mut().enumerate() {
                let coords = slice::from_raw_parts(
                    p2l_mesh_vertices(self.rig, i as u32),
                    mesh.positions.len() * 2,
                );
                for (p, xy) in mesh.positions.iter_mut().zip(coords.chunks_exact(2)) {
                    *p = [
                        self.left + xy[0] * self.scale,
                        self.top + self.lift + xy[1] * self.scale,
                    ];
                }
            }
            let mut commands = vec![0; self.meshes.len() * 4 + 128];
            let count = p2l_render_commands(self.rig, commands.as_mut_ptr(), commands.len() as u32)
                as usize;
            let mut mask = std::mem::take(&mut self.mask_pixels);
            let mut layer = std::mem::take(&mut self.layer_pixels);
            mask.resize(w * h * 4, 0);
            layer.resize(w * h * 4, 0);
            for &index in &commands[..count] {
                if index < 0 {
                    continue;
                }
                let opacity = p2l_mesh_opacity(self.rig, index as u32);
                if opacity < 0.001 {
                    continue;
                }
                let mesh = &self.meshes[index as usize];
                if mesh.masks.is_empty() {
                    self.draw(index as usize, pixels, w, h, opacity);
                } else {
                    // Eyes and fingers cover only a small fraction of the window.
                    // Include the extra half pixel used by the outline rasterizer.
                    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
                    for &[x, y] in &mesh.positions {
                        x0 = x0.min((x - 0.5).floor() as usize);
                        y0 = y0.min((y - 0.5).floor() as usize);
                        x1 = x1.max((x + 0.5).ceil() as usize).min(w);
                        y1 = y1.max((y + 0.5).ceil() as usize).min(h);
                    }
                    if x0 >= x1 || y0 >= y1 {
                        continue;
                    }
                    let row = |y: usize| (y * w + x0) * 4..(y * w + x1) * 4;
                    for y in y0..y1 {
                        mask[row(y)].fill(0);
                        layer[row(y)].fill(0);
                    }
                    for &m in &mesh.masks {
                        self.draw(m as usize, &mut mask, w, h, 1.);
                    }
                    self.draw(index as usize, &mut layer, w, h, opacity);
                    for y in y0..y1 {
                        for ((dst, src), m) in pixels[row(y)]
                            .chunks_exact_mut(4)
                            .zip(layer[row(y)].chunks_exact(4))
                            .zip(mask[row(y)].chunks_exact(4))
                        {
                            let alpha = if mesh.inverted { 255 - m[3] } else { m[3] } as u32;
                            let s = src.map_array(|v| ((v as u32 * alpha + 127) / 255) as u8);
                            over(dst, s);
                        }
                    }
                }
            }
            self.mask_pixels = mask;
            self.layer_pixels = layer;
        }
        advanced
    }
    fn draw(&self, index: usize, out: &mut [u8], w: usize, h: usize, opacity: f32) {
        unsafe {
            let mesh = &self.meshes[index];
            let chain = &mesh.levels;
            if chain.is_empty() {
                return;
            }
            let mut mul = [1.; 3];
            let mut screen = [0.; 3];
            p2l_mesh_colors(
                self.rig,
                index as u32,
                mul.as_mut_ptr(),
                screen.as_mut_ptr(),
            );
            for (tri, &edges_on_outline) in mesh.indices.chunks_exact(3).zip(&mesh.outline) {
                let mut outline = edges_on_outline;
                let mut p = [
                    mesh.positions[tri[0] as usize],
                    mesh.positions[tri[1] as usize],
                    mesh.positions[tri[2] as usize],
                ];
                let mut uv = [
                    mesh.uv[tri[0] as usize],
                    mesh.uv[tri[1] as usize],
                    mesh.uv[tri[2] as usize],
                ];
                let mut area = edge(p[0], p[1], p[2]);
                if area.abs() < 0.0001 {
                    continue;
                }
                if area < 0. {
                    p.swap(1, 2);
                    uv.swap(1, 2);
                    outline.swap(1, 2);
                    area = -area;
                }
                // UV gradients measure the local texel footprint even when a limb
                // rotates or folds. The axis-aligned mesh bounds change with angle.
                let gradient = |axis: usize| {
                    let dx = p[1][axis] - p[0][axis];
                    let dy = p[2][axis] - p[0][axis];
                    let delta = |i: usize, size: usize| {
                        ((uv[1][i] - uv[0][i]) * dy - (uv[2][i] - uv[0][i]) * dx)
                            * (size as f32 / area)
                    };
                    let du = delta(0, chain[0].width);
                    let dv = delta(1, chain[0].height);
                    du * du + dv * dv
                };
                let lod = (0.5 * gradient(0).max(gradient(1)).max(1.).log2())
                    .min((chain.len() - 1) as f32);
                let level = lod as usize;
                // Only the silhouette gets a coverage ramp. Shared triangle
                // edges retain single ownership so adjacent faces have no seams.
                let edges = [(p[1], p[2]), (p[2], p[0]), (p[0], p[1])];
                let inv_span: [f32; 3] = std::array::from_fn(|i| {
                    let (a, b) = edges[i];
                    if outline[i] {
                        1. / ((b[0] - a[0]).abs() + (b[1] - a[1]).abs())
                    } else {
                        0.
                    }
                });
                let pad = if outline.contains(&true) { 0.5 } else { 0. };
                let bounds = |axis: usize, limit: usize| {
                    let min = p[0][axis].min(p[1][axis]).min(p[2][axis]);
                    let max = p[0][axis].max(p[1][axis]).max(p[2][axis]);
                    (
                        (min - pad).floor().max(0.) as usize,
                        (max + pad).ceil().clamp(0., limit as f32) as usize,
                    )
                };
                let (x0, x1) = bounds(0, w);
                let (y0, y1) = bounds(1, h);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let pos = [x as f32 + 0.5, y as f32 + 0.5];
                        let mut e = [
                            edge(p[1], p[2], pos),
                            edge(p[2], p[0], pos),
                            edge(p[0], p[1], pos),
                        ];
                        let mut coverage = 1_f32;
                        for i in 0..3 {
                            if outline[i] {
                                coverage = coverage.min(0.5 + e[i] * inv_span[i]);
                            } else if !inside(e[i], edges[i].0, edges[i].1) {
                                coverage = 0.;
                                break;
                            }
                        }
                        if coverage <= 0. {
                            continue;
                        }
                        let opacity = opacity * coverage;
                        let norm = if coverage < 0.5 {
                            e = e.map(|v| v.max(0.));
                            e[0] + e[1] + e[2]
                        } else {
                            area
                        };
                        let tx = (uv[0][0] * e[0] + uv[1][0] * e[1] + uv[2][0] * e[2]) / norm;
                        let ty = (uv[0][1] * e[0] + uv[1][1] * e[1] + uv[2][1] * e[2]) / norm;
                        let mut color = sample(&chain[level], tx, ty);
                        if lod > level as f32 && level + 1 < chain.len() {
                            let high = sample(&chain[level + 1], tx, ty);
                            for c in 0..4 {
                                color[c] += (high[c] - color[c]) * (lod - level as f32);
                            }
                        }
                        let mut src = [0; 4];
                        for c in 0..3 {
                            src[c] = ((color[c] * mul[c] * (1. - screen[c]) + color[3] * screen[c])
                                * opacity)
                                .clamp(0., 255.)
                                .round() as u8;
                        }
                        src[3] = (color[3] * opacity).clamp(0., 255.).round() as u8;
                        over(&mut out[(y * w + x) * 4..][..4], src);
                    }
                }
            }
        }
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe { p2l_rig_free(self.rig) }
    }
}

fn outline_edges(indices: &[u32]) -> Vec<[bool; 3]> {
    let edges =
        |t: &[u32]| [(t[1], t[2]), (t[2], t[0]), (t[0], t[1])].map(|(a, b)| (a.min(b), a.max(b)));
    let mut counts = HashMap::new();
    for t in indices.chunks_exact(3) {
        for key in edges(t) {
            *counts.entry(key).or_insert(0u32) += 1;
        }
    }
    indices
        .chunks_exact(3)
        .map(|t| edges(t).map(|key| counts[&key] == 1))
        .collect()
}

fn tile_levels(page: &image::RgbaImage, uv: &mut [[f32; 2]]) -> Vec<Level> {
    if uv.is_empty() {
        return Vec::new();
    }
    const BORDER: usize = 8;
    let (pw, ph) = (page.width() as usize, page.height() as usize);
    let bounds = |axis: usize, size: usize| {
        let mut min = size as f32;
        let mut max = 0_f32;
        for pair in uv.iter() {
            let pixel = pair[axis] * size as f32;
            min = min.min(pixel);
            max = max.max(pixel);
        }
        (
            (min.floor() - 1.).max(0.) as usize,
            (max.ceil() + 1.).min(size as f32) as usize,
        )
    };
    let (x0, x1) = bounds(0, pw);
    let (y0, y1) = bounds(1, ph);
    // Align the transparent padding, never the artwork. All five box-filter
    // reductions then use exact 2x2 footprints even on odd-sized source pages.
    let width = (x1 - x0 + 2 * BORDER).next_multiple_of(32);
    let height = (y1 - y0 + 2 * BORDER).next_multiple_of(32);
    for pair in uv {
        pair[0] = (pair[0] * pw as f32 - x0 as f32 + BORDER as f32) / width as f32;
        pair[1] = (pair[1] * ph as f32 - y0 as f32 + BORDER as f32) / height as f32;
    }
    let mut pixels = vec![0; width * height * 4];
    for y in y0..y1 {
        let start = ((y - y0 + BORDER) * width + BORDER) * 4;
        let src = &page.as_raw()[(y * pw + x0) * 4..(y * pw + x1) * 4];
        let row = &mut pixels[start..start + src.len()];
        row.copy_from_slice(src);
        for p in row.chunks_exact_mut(4) {
            for c in 0..3 {
                p[c] = ((p[c] as u16 * p[3] as u16 + 127) / 255) as u8;
            }
        }
    }
    let mut chain = vec![Level {
        width,
        height,
        pixels,
    }];
    for _ in 0..5 {
        let last = chain.last().unwrap();
        let (width, height) = (last.width / 2, last.height / 2);
        let mut pixels = vec![0; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                for c in 0..4 {
                    let i = (y * 2 * last.width + x * 2) * 4 + c;
                    pixels[(y * width + x) * 4 + c] = ((last.pixels[i] as u16
                        + last.pixels[i + 4] as u16
                        + last.pixels[i + last.width * 4] as u16
                        + last.pixels[i + last.width * 4 + 4] as u16
                        + 2)
                        / 4) as u8;
                }
            }
        }
        chain.push(Level {
            width,
            height,
            pixels,
        });
    }
    chain
}

trait PixelArray {
    fn map_array(&self, f: impl Fn(u8) -> u8) -> [u8; 4];
}
impl PixelArray for [u8] {
    fn map_array(&self, f: impl Fn(u8) -> u8) -> [u8; 4] {
        [f(self[0]), f(self[1]), f(self[2]), f(self[3])]
    }
}
fn edge(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}
fn inside(e: f32, a: [f32; 2], b: [f32; 2]) -> bool {
    e > 0. || (e == 0. && (a[1] < b[1] || (a[1] == b[1] && a[0] > b[0])))
}
fn sample(level: &Level, u: f32, v: f32) -> [f32; 4] {
    let x = (u * level.width as f32 - 0.5).clamp(0., (level.width - 1) as f32);
    let y = (v * level.height as f32 - 0.5).clamp(0., (level.height - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = (
        (x0 + 1).min(level.width - 1),
        (y0 + 1).min(level.height - 1),
    );
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let mut out = [0.; 4];
    for (c, val) in out.iter_mut().enumerate() {
        let a = level.pixels[(y0 * level.width + x0) * 4 + c] as f32;
        let b = level.pixels[(y0 * level.width + x1) * 4 + c] as f32;
        let d = level.pixels[(y1 * level.width + x0) * 4 + c] as f32;
        let e = level.pixels[(y1 * level.width + x1) * 4 + c] as f32;
        *val = (a + (b - a) * fx) * (1. - fy) + (d + (e - d) * fx) * fy;
    }
    out
}
fn over(dst: &mut [u8], src: [u8; 4]) {
    let inv = 255 - src[3] as u32;
    for c in 0..4 {
        dst[c] = (src[c] as u32 + (dst[c] as u32 * inv + 127) / 255).min(255) as u8;
    }
}
fn shadow(
    out: &mut [u8],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    width: f32,
    config: &Config,
    drag: bool,
    hop: f32,
) {
    let rx = width * (1. - 0.28 * hop) * if drag { 0.4 } else { 0.5 };
    let ry = 3.;
    let sigma = config.shadow_blur as f32 / 2.;
    let opacity = config.shadow_opacity as f32 * (1. - 0.68 * hop) * if drag { 0.45 } else { 1. };
    let x0 = (cx - rx - sigma * 3.).max(0.) as usize;
    let x1 = (cx + rx + sigma * 3.).min(w as f32) as usize;
    let y0 = (cy - ry - sigma * 3.).max(0.) as usize;
    let y1 = (cy + ry + sigma * 3.).min(h as f32) as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = (x as f32 - cx) / (rx * 0.65 + sigma);
            let dy = (y as f32 - cy) / (ry + sigma);
            let a = ((-2. * (dx * dx + dy * dy)).exp() * opacity * 255.) as u8;
            let i = (y * w + x) * 4;
            out[i] = (32 * a as u32 / 255) as u8;
            out[i + 1] = (26 * a as u32 / 255) as u8;
            out[i + 2] = (42 * a as u32 / 255) as u8;
            out[i + 3] = a;
        }
    }
}
