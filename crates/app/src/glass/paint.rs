use super::{lerp, Color, Corner, Material};
use eframe::egui::*;
use eframe::egui_glow::{CallbackFn, Painter as Canvas};
use eframe::glow::{self, HasContext};
use std::cell::RefCell;
use std::sync::Arc;

const LEVELS: i32 = 6;
const CLEAR: f32 = (0.35 - 0.22) / 0.35;
const VERTEX: &str = "#version 330 core
uniform vec4 V[15];
uniform vec2 window;
out vec2 at;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    at = mix(V[0].xy, V[0].zw, corner);
    vec2 q = at / window * 2.0 - 1.0;
    gl_Position = vec4(q.x, -q.y, 0.0, 1.0);
}";
const COVER: &str = "#version 330 core
out vec2 uv;
void main() {
    uv = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}";
const BLUR: &str = "#version 330 core
uniform sampler2D source;
uniform vec2 used;
in vec2 uv;
out vec4 color;
vec4 read(vec2 p, vec2 px) {
    return textureLod(source, clamp(p, 0.5 * px, max(used - 0.5 * px, 0.5 * px)), 0.0);
}
void main() {
    vec2 px = 1.0 / vec2(textureSize(source, 0));
    color = (read(uv, px) * 4.0 + read(uv - px, px) + read(uv + px, px) + read(uv + px * vec2(1.0, -1.0), px) + read(uv + px * vec2(-1.0, 1.0), px)) / 8.0;
}";

#[derive(Clone, Copy)]
pub struct Glass {
    pub rect: Rect,
    pub corner: Corner,
    pub material: Material,
    pub presence: f32,
    pub darkness: f32,
    pub brightness: f32,
    pub light_bend: f32,
    pub glow: Option<(Pos2, f32)>,
}

impl Glass {
    pub fn new(rect: Rect, corner: Corner, material: Material, darkness: f32) -> Self {
        Self { rect, corner, material, presence: 1., darkness, brightness: 0., light_bend: 0., glow: None }
    }
}

#[derive(Clone, Copy)]
pub enum Op {
    Fill(Rect, Corner, Color),
    Glass(Glass),
}

impl Op {
    fn bounds(&self) -> Rect {
        match self {
            Op::Fill(rect, ..) => rect.expand(1.),
            Op::Glass(g) => g.rect.expand(g.material.shadow_radius * 2. + g.material.shadow_y.abs() + 6.6),
        }
    }

    fn solid(&self) -> bool {
        match self {
            Op::Fill(..) => true,
            Op::Glass(Glass { material: m, presence, .. }) => {
                m.tint.is_some_and(|t| t.a * presence >= 1.) && m.tint_follow == 0. && m.dark_edge <= 0. && m.shadow_tint <= 0.
            }
        }
    }

    fn values(&self, s: f32) -> [[f32; 4]; 13] {
        let (rect, corner) = match self {
            Op::Fill(rect, corner, _) => (*rect, *corner),
            Op::Glass(g) => (g.rect, g.corner),
        };
        let (c, size) = (rect.center(), rect.size().max(Vec2::splat(0.5)));
        let (radius, power) = corner.resolve(size);
        let b = self.bounds();
        let mut v = [[0.; 4]; 13];
        v[0] = [b.min.x * s, b.min.y * s, b.max.x * s, b.max.y * s];
        v[10] = [c.x * s, c.y * s, size.x * 0.5 * s, size.y * 0.5 * s];
        v[11] = [radius.x * s, radius.y * s, power, s];
        let g = match self {
            Op::Fill(_, _, color) => {
                v[12] = [color.rgb[0], color.rgb[1], color.rgb[2], color.a];
                return v;
            }
            Op::Glass(g) => g,
        };
        let (m, d, presence) = (&g.material, g.darkness, g.presence);
        let k = (size.min_elem() * 0.5 * 0.98 / m.depth.max(0.1)).min(1.);
        let clear = CLEAR * m.frost;
        let mut lo = lerp(m.light_range.0, m.dark_range.0, d);
        let mut hi = lerp(m.light_range.1, m.dark_range.1, d);
        if m.tint.is_none() {
            lo *= 1. - 0.05 * clear;
            hi = lerp(hi, 1., 0.25 * clear);
        }
        let tint = m.tint.unwrap_or(Color::gray(1., 0.));
        let (glow_at, glow) = g.glow.unwrap_or((c, 0.));
        v[1] = [m.sideways, m.corner_dispersion, d, m.tint_follow];
        v[2] = [m.refraction * k.max(0.35) * presence * s, m.depth * k * s, m.outer_refraction * k * presence * s, m.outer_depth * k * s];
        v[3] = [m.dispersion, m.blur * (1. - 0.62 * clear) * s * presence.sqrt(), lerp(1., m.magnify, presence), presence];
        v[4] = [lo, hi, m.saturation, g.light_bend];
        v[5] = [(m.rim * lerp(1., 0.72, d)).min(1.), m.rim_width * s.max(1.), m.dark_edge.min(0.9), m.light_spill * presence];
        v[6] = [m.inner_glow * lerp(1., 0.6, d), m.inner_shadow, g.brightness, m.rim_base];
        v[7] = [m.pinch * k * presence * s, m.pinch_width * k * s, c.x * s, c.y * s];
        v[8] = [m.shadow.min(0.6) * presence, m.shadow_radius * s, m.shadow_y * s, m.shadow_tint];
        v[9] = [glow_at.x * s, glow_at.y * s, glow * presence, (size.max_elem() * 0.5).clamp(22., 70.) * s];
        v[12] = [tint.rgb[0], tint.rgb[1], tint.rgb[2], tint.a];
        v
    }
}

fn reach(v: &[[f32; 4]; 13], s: f32) -> (i32, f32) {
    let half = v[10][2].min(v[10][3]);
    let mut r = v[3][1];
    if v[5][3] > 0. {
        r = r.max(14. * s);
    }
    if v[8][0] > 0. && v[8][3] > 0. {
        r = r.max((half * 1.6).max(10. * s));
    }
    if v[5][2] > 0. {
        r = r.max((half * 0.85).max(6. * s));
    }
    let level = (1. + r * 0.75).log2().ceil().clamp(0., LEVELS as f32 - 1.) as i32;
    let bend = (v[2][2] + v[2][0] + 1.6 * v[7][0]) * (1. + v[3][0].abs());
    (level, 4. * (1 << level) as f32 + v[2][1] * 0.8 + bend + 6. * s)
}

struct Gpu {
    shade: glow::Program,
    blur: glow::Program,
    empty: glow::VertexArray,
    sheet: glow::Texture,
    targets: Vec<glow::Framebuffer>,
    size: [i32; 2],
    at: Slots,
}

struct Slots {
    values: Option<glow::UniformLocation>,
    window: Option<glow::UniformLocation>,
    used: Option<glow::UniformLocation>,
}

unsafe fn program(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<glow::Program, String> {
    let program = gl.create_program()?;
    for (kind, text) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, text);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader));
        }
        gl.attach_shader(program, shader);
        gl.delete_shader(shader);
    }
    gl.link_program(program);
    if gl.get_program_link_status(program) { Ok(program) } else { Err(gl.get_program_info_log(program)) }
}

impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let shade = program(gl, VERTEX, concat!("#version 330 core\n", include_str!("glass.frag")))?;
        let blur = program(gl, COVER, BLUR)?;
        let find = |name| gl.get_uniform_location(shade, name);
        let at = Slots { values: find("V"), window: find("window"), used: gl.get_uniform_location(blur, "used") };
        Ok(Self {
            shade,
            blur,
            at,
            empty: gl.create_vertex_array()?,
            sheet: gl.create_texture()?,
            targets: (1..LEVELS).map(|_| gl.create_framebuffer()).collect::<Result<_, _>>()?,
            size: [0; 2],
        })
    }

    unsafe fn grow(&mut self, gl: &glow::Context, need: [i32; 2], fbo: Option<glow::Framebuffer>) {
        gl.bind_texture(glow::TEXTURE_2D, Some(self.sheet));
        if need[0] <= self.size[0] && need[1] <= self.size[1] {
            return;
        }
        self.size = std::array::from_fn(|i| (need[i].max(self.size[i]) + 127) / 128 * 128);
        for (key, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, key, value as i32);
        }
        for level in 0..LEVELS {
            gl.tex_image_2d(glow::TEXTURE_2D, level, glow::RGBA16F as i32, self.size[0] >> level, self.size[1] >> level, 0, glow::RGBA, glow::HALF_FLOAT, glow::PixelUnpackData::Slice(None));
        }
        for (level, target) in (1..LEVELS).zip(&self.targets) {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(*target));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.sheet), level);
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, fbo);
    }

    unsafe fn draw(&mut self, gl: &glow::Context, info: &PaintCallbackInfo, fbo: Option<glow::Framebuffer>, ops: &[Op]) {
        let s = info.pixels_per_point;
        let [w, h] = info.screen_size_px.map(|x| x as i32);
        gl.bind_vertex_array(Some(self.empty));
        gl.use_program(Some(self.shade));
        gl.active_texture(glow::TEXTURE0);
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC1_ALPHA);
        let clip = info.clip_rect_in_pixels();
        for op in ops.iter().filter(|op| op.bounds().intersects(info.clip_rect)) {
            let values = op.values(s);
            let mut extra = [[0., 0., 1., 1.], [1., 1., matches!(op, Op::Fill(..)) as u32 as f32, 1.]];
            if !op.solid() {
                let (levels, margin) = reach(&values, s);
                let [cx, cy, hx, hy] = values[10];
                let b = values[0];
                let x0 = ((cx - hx - margin).min(b[0]).floor() as i32).clamp(0, w);
                let y0 = ((cy - hy - margin).min(b[1]).floor() as i32).clamp(0, h);
                let x1 = ((cx + hx + margin).max(b[2]).ceil() as i32).clamp(0, w);
                let y1 = ((cy + hy + margin).max(b[3]).ceil() as i32).clamp(0, h);
                let (rw, rh) = (x1 - x0, y1 - y0);
                if rw < 2 || rh < 2 {
                    continue;
                }
                self.grow(gl, [rw, rh], fbo);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, LEVELS - 1);
                gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, x0, h - y1, rw, rh);
                gl.disable(glow::BLEND);
                gl.use_program(Some(self.blur));
                gl.uniform_2_f32(self.at.used.as_ref(), rw as f32 / self.size[0] as f32, rh as f32 / self.size[1] as f32);
                for level in 1..=levels {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, level - 1);
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, level - 1);
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.targets[level as usize - 1]));
                    gl.viewport(0, 0, self.size[0] >> level, self.size[1] >> level);
                    gl.scissor(0, 0, (rw >> level) + 1, (rh >> level) + 1);
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                }
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, LEVELS - 1);
                gl.bind_framebuffer(glow::FRAMEBUFFER, fbo);
                gl.enable(glow::BLEND);
                extra = [[x0 as f32, y0 as f32, rw as f32, rh as f32], [self.size[0] as f32, self.size[1] as f32, 0., 0.]];
            }
            gl.viewport(0, 0, w, h);
            gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
            gl.use_program(Some(self.shade));
            gl.uniform_2_f32(self.at.window.as_ref(), w as f32, h as f32);
            let all: Vec<f32> = values.iter().chain(&extra).flatten().copied().collect();
            gl.uniform_4_f32_slice(self.at.values.as_ref(), &all);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_vertex_array(None);
    }
}

thread_local!(static GPU: RefCell<Option<Result<Gpu, String>>> = const { RefCell::new(None) });

fn shape(ops: Vec<Op>) -> Shape {
    let rect = ops.iter().fold(Rect::NOTHING, |r, op| r.union(op.bounds()));
    let callback = CallbackFn::new(move |info: PaintCallbackInfo, canvas: &Canvas| {
        GPU.with_borrow_mut(|gpu| unsafe {
            let gl = canvas.gl();
            match gpu.get_or_insert_with(|| Gpu::new(gl).inspect_err(|e| eprintln!("glass: {e}"))) {
                Ok(gpu) => gpu.draw(gl, &info, canvas.intermediate_fbo(), &ops),
                Err(_) => {}
            }
        });
    });
    Shape::Callback(PaintCallback { rect, callback: Arc::new(callback) })
}

pub fn paint(painter: &Painter, ops: Vec<Op>) {
    painter.add(shape(ops));
}

fn part(fill: Color32, of: Color32) -> Option<f32> {
    let t = fill.a() as f32 / of.a().max(1) as f32;
    let near = |a: u8, b: u8| (a as f32 - b as f32 * t).abs() <= 2.5;
    (fill.a() > 2 && t <= 1.02 && near(fill.r(), of.r()) && near(fill.g(), of.g()) && near(fill.b(), of.b())).then_some(t.min(1.))
}

pub fn menus(ctx: &Context, fill: Color32, light: bool) {
    let layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().filter(|l| matches!(l.order, Order::Foreground | Order::Tooltip)).collect());
    let sheet = |shape: &Shape| match shape {
        Shape::Rect(r) if r.corner_radius.nw >= 10 => part(r.fill, fill).map(|t| (r.rect, r.corner_radius.nw, t)),
        _ => None,
    };
    let mut material = Material::THICK;
    material.blur = 32.;
    ctx.graphics_mut(|graphics| {
        for layer in layers {
            let Some(list) = graphics.get_mut(layer) else { continue };
            let found = list.all_entries().enumerate().find_map(|(index, entry)| match &entry.shape {
                Shape::Vec(parts) => parts.iter().find_map(sheet).map(|s| (index, s)),
                one => sheet(one).map(|s| (index, s)),
            });
            if let Some((index, (rect, radius, alpha))) = found {
                let mut glass = Glass::new(rect, Corner::Radius(radius as f32), material, if light { 0. } else { 1. });
                glass.presence = alpha;
                list.mutate_shape(layers::ShapeIdx(index), |entry| entry.shape = shape(vec![Op::Glass(glass)]));
            }
        }
    });
}

#[test]
fn glass_holds_through_a_fade() {
    let chip = Color32::from_white_alpha(30);
    for step in 2..=20 {
        let t = step as f32 / 20.;
        assert!((part(chip.gamma_multiply(t), chip).unwrap() - t).abs() < 0.05, "{t}");
    }
    assert_eq!(part(Color32::from_rgb(192, 45, 68), chip), None);
}
