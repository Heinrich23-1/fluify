//! OpenGL: el mismo dibujo que hace Direct3D en Windows, con un programa y pocas texturas de
//! tamaño fijo. Sirve OpenGL 3.3 o, si no hay, OpenGL ES 3.

use crate::ui::{ATLAS, Frame, Quad, Upload, WALL, tier_pixels, tier_slots};
use glow::HasContext as _;
use glutin::config::{Config, ConfigTemplateBuilder};
use glutin::context::{ContextApi, ContextAttributesBuilder, GlProfile, NotCurrentGlContext as _, PossiblyCurrentContext, Version};
use glutin::display::{Display, DisplayApiPreference, GetGlDisplay as _, GlDisplay as _};
use glutin::surface::{GlSurface as _, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use std::error::Error;
use std::num::NonZeroU32;
use winit::raw_window_handle::{HasDisplayHandle as _, HasWindowHandle as _, RawDisplayHandle};
use winit::window::Window;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const MAX: usize = 3000;
/// Mitades sucesivas de la ventana con las que se difumina el fondo del vidrio.
const STEPS: usize = 3;
/// Los colores de cada rectángulo: ver `Quad`.
const FIELDS: u32 = 8;
const SOURCE: &str = include_str!("dibujo.glsl");

struct Target {
    texture: glow::Texture,
    paint: glow::Framebuffer,
    size: (u32, u32),
}

struct Program {
    id: glow::Program,
    screen: Option<glow::UniformLocation>,
    tone: Option<glow::UniformLocation>,
}

pub struct Gpu {
    gl: glow::Context,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    quads: glow::Buffer,
    main: Program,
    down: Program,
    up: Program,
    array: glow::VertexArray,
    /// Para los pasos que no leen rectángulos.
    empty: glow::VertexArray,
    /// Letras, portadas chicas, medianas y grandes, y fondo difuminado.
    textures: [glow::Texture; 5],
    /// Solo existen mientras hay un tema de vidrio.
    glass: Option<(Target, Vec<Target>)>,
    /// Solo existe durante un cambio de tema.
    old: Option<Target>,
    /// Cuántas portadas entran ahora en cada tamaño, y cuántas admite la placa.
    room: [u32; 3],
    most: u32,
    pub size: (u32, u32),
}

/// La conexión con la placa y el formato que va a usar la ventana. En X11 hay que elegirlos antes
/// de crearla.
pub fn prepare(display: RawDisplayHandle) -> Result<Config> {
    let how = match display {
        RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_) => {
            DisplayApiPreference::EglThenGlx(Box::new(winit::platform::x11::register_xlib_error_hook))
        }
        _ => DisplayApiPreference::Egl,
    };
    // SAFETY: winit mantiene abierta la conexión con el escritorio mientras viva el programa.
    unsafe {
        let display = Display::new(display, how)?;
        let wanted = ConfigTemplateBuilder::new().with_alpha_size(0).with_depth_size(0).with_stencil_size(0).build();
        // Sin transparencia y sin suavizado de la placa: cada forma ya suaviza su borde.
        let best = display.find_configs(wanted)?.min_by_key(|c| {
            use glutin::config::GlConfig as _;
            (c.num_samples(), c.supports_transparency() == Some(true), !c.hardware_accelerated(), c.alpha_size(), c.depth_size())
        });
        best.ok_or_else(|| "OpenGL no ofrece ningún formato de ventana".into())
    }
}

impl Gpu {
    pub fn new(window: &Window, config: &Config) -> Result<Self> {
        let size = window.inner_size();
        let (w, h) = (size.width.max(1), size.height.max(1));
        let raw = window.window_handle()?.as_raw();
        let display = config.display();
        // SAFETY: la ventana vive más que `Gpu`, y todo se usa en este mismo hilo.
        unsafe {
            let desktop = ContextAttributesBuilder::new()
                .with_profile(GlProfile::Core)
                .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
                .build(Some(raw));
            let small = ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(Some(Version::new(3, 0)))).build(Some(raw));
            let context = display.create_context(config, &desktop).or_else(|_| display.create_context(config, &small))?;
            let area = SurfaceAttributesBuilder::<WindowSurface>::new().build(raw, NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap());
            let surface = display.create_window_surface(config, &area)?;
            let context = context.make_current(&surface)?;
            // En Wayland el escritorio ya dice cuándo dibujar. Esperar también a la pantalla
            // dejaría trabada una ventana tapada.
            let wayland = matches!(window.display_handle()?.as_raw(), RawDisplayHandle::Wayland(_));
            let pace = if wayland { SwapInterval::DontWait } else { SwapInterval::Wait(NonZeroU32::MIN) };
            let _ = surface.set_swap_interval(&context, pace);
            let gl = glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name));

            let es = gl.version().is_embedded;
            let version = if es { "#version 300 es\n" } else { "#version 330 core\n" };
            let program = |vertex: &str, pixel: &str| -> Result<Program> {
                let id = gl.create_program()?;
                for (kind, name) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, pixel)] {
                    let shader = gl.create_shader(kind)?;
                    gl.shader_source(shader, &format!("{version}#define {name}\n{SOURCE}"));
                    gl.compile_shader(shader);
                    if !gl.get_shader_compile_status(shader) {
                        return Err(format!("{name}: {}", gl.get_shader_info_log(shader)).into());
                    }
                    gl.attach_shader(id, shader);
                    // Se borra de verdad junto con el programa.
                    gl.delete_shader(shader);
                }
                gl.link_program(id);
                if !gl.get_program_link_status(id) {
                    return Err(gl.get_program_info_log(id).into());
                }
                gl.use_program(Some(id));
                for (unit, name) in ["atlas", "small_", "medium_", "large_", "wall", "behind", "before"].iter().enumerate() {
                    gl.uniform_1_i32(gl.get_uniform_location(id, name).as_ref(), unit as i32);
                }
                Ok(Program { id, screen: gl.get_uniform_location(id, "screen"), tone: gl.get_uniform_location(id, "tone") })
            };
            let (main, down, up) = (program("VS", "PS")?, program("FLAT", "DOWN")?, program("FLAT", "UP")?);

            let quads = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(quads));
            gl.buffer_data_size(glow::ARRAY_BUFFER, (MAX * size_of::<Quad>()) as i32, glow::STREAM_DRAW);
            let (array, empty) = (gl.create_vertex_array()?, gl.create_vertex_array()?);
            gl.bind_vertex_array(Some(array));
            for field in 0..FIELDS {
                gl.enable_vertex_attrib_array(field);
                gl.vertex_attrib_divisor(field, 1);
            }
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.disable(glow::DITHER);
            gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

            let most = gl.get_parameter_i32(glow::MAX_ARRAY_TEXTURE_LAYERS).max(256) as u32;
            let atlas = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(atlas));
            // En cero, porque los bordes de cada letra miran a sus vecinas.
            let blank = vec![0; (ATLAS * ATLAS) as usize];
            let (side, blank) = (ATLAS as i32, glow::PixelUnpackData::Slice(Some(&blank)));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::R8 as i32, side, side, 0, glow::RED, glow::UNSIGNED_BYTE, blank);
            smooth(&gl, glow::TEXTURE_2D, 1);
            let textures = [
                atlas,
                layers(&gl, tier_pixels(0), tier_slots(0), 3)?,
                layers(&gl, tier_pixels(1), tier_slots(1), 3)?,
                layers(&gl, tier_pixels(2), tier_slots(2), 3)?,
                layers(&gl, WALL, 2, 1)?,
            ];
            Ok(Self { gl, surface, context, quads, main, down, up, array, empty, textures, glass: None, old: None, room: std::array::from_fn(tier_slots), most, size: (w, h) })
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if self.size == (w, h) || w == 0 || h == 0 {
            return;
        }
        self.surface.resize(&self.context, NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap());
        self.use_glass(false);
        self.forget();
        self.size = (w, h);
    }

    fn target(&self, w: u32, h: u32) -> Option<Target> {
        let (w, h) = (w.max(1), h.max(1));
        let gl = &self.gl;
        // SAFETY: texturas propias, con un tamaño que ya tuvo la ventana.
        unsafe {
            let texture = gl.create_texture().ok()?;
            gl.active_texture(glow::TEXTURE0 + 6);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let empty = glow::PixelUnpackData::Slice(None);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w as i32, h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, empty);
            smooth(gl, glow::TEXTURE_2D, 1);
            let paint = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(paint));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Some(Target { texture, paint, size: (w, h) })
        }
    }

    fn drop_target(&self, target: Target) {
        // SAFETY: objetos propios que ya nadie usa.
        unsafe {
            self.gl.delete_framebuffer(target.paint);
            self.gl.delete_texture(target.texture);
        }
    }

    /// Agranda el lugar para portadas de un tamaño, con las que ya estaban.
    pub fn grow(&mut self, tier: usize, slots: u32) -> bool {
        if slots > self.most {
            return false;
        }
        let gl = &self.gl;
        let (side, had) = (tier_pixels(tier) as i32, self.room[tier]);
        // SAFETY: las dos texturas tienen el mismo formato y los mismos niveles, y la nueva
        // tiene más capas que la vieja, así que cada copia cae adentro.
        unsafe {
            while gl.get_error() != glow::NO_ERROR {}
            gl.active_texture(glow::TEXTURE0 + 1 + tier as u32);
            let Ok(fresh) = layers(gl, side as u32, slots, 3) else { return false };
            if gl.get_error() != glow::NO_ERROR {
                gl.delete_texture(fresh);
                return false;
            }
            let Ok(from) = gl.create_framebuffer() else { return false };
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(from));
            for level in 0..3 {
                for layer in 0..had {
                    gl.framebuffer_texture_layer(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, Some(self.textures[tier + 1]), level, layer as i32);
                    gl.copy_tex_sub_image_3d(glow::TEXTURE_2D_ARRAY, level, 0, 0, layer as i32, 0, 0, side >> level, side >> level);
                }
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
            gl.delete_framebuffer(from);
            gl.delete_texture(self.textures[tier + 1]);
            self.textures[tier + 1] = fresh;
        }
        self.room[tier] = slots;
        true
    }

    /// Prepara o suelta la memoria del vidrio según el tema.
    pub fn use_glass(&mut self, on: bool) {
        if !on {
            if let Some((copy, steps)) = self.glass.take() {
                self.drop_target(copy);
                steps.into_iter().for_each(|s| self.drop_target(s));
            }
        } else if self.glass.is_none() {
            let (w, h) = self.size;
            let steps: Option<Vec<_>> = (1..=STEPS).map(|n| self.target(w >> n, h >> n)).collect();
            self.glass = self.target(w, h).zip(steps);
        }
    }

    pub fn upload(&self, uploads: &mut Vec<Upload>) {
        let gl = &self.gl;
        for u in uploads.drain(..) {
            let bpp = if u.texture == 0 { 1 } else { 4 };
            let levels = if (1..=3).contains(&u.texture) { 3 } else { 1 };
            let (mut from, mut w, mut h) = (0, u.size.0, u.size.1);
            for level in 0..levels {
                let end = from + (w * h * bpp) as usize;
                let bytes = glow::PixelUnpackData::Slice(Some(&u.bytes[from..end]));
                let (x, y, wide, tall) = (u.at.0 as i32, u.at.1 as i32, w as i32, h as i32);
                // SAFETY: `bytes` tiene `w * h * bpp` octetos.
                unsafe {
                    gl.active_texture(glow::TEXTURE0 + u.texture as u32);
                    if u.texture == 0 {
                        gl.bind_texture(glow::TEXTURE_2D, Some(self.textures[0]));
                        gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, x, y, wide, tall, glow::RED, glow::UNSIGNED_BYTE, bytes);
                    } else {
                        gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(self.textures[u.texture]));
                        gl.tex_sub_image_3d(glow::TEXTURE_2D_ARRAY, level, x, y, u.layer as i32, wide, tall, 1, glow::RGBA, glow::UNSIGNED_BYTE, bytes);
                    }
                }
                (from, w, h) = (end, w / 2, h / 2);
            }
        }
    }

    fn use_main(&self, frame: &Frame) {
        let gl = &self.gl;
        // SAFETY: todos los objetos son de este contexto y siguen vivos.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, self.size.0 as i32, self.size.1 as i32);
            gl.use_program(Some(self.main.id));
            gl.uniform_4_f32(self.main.screen.as_ref(), frame.size[0], frame.size[1], frame.mouse[0], frame.mouse[1]);
            gl.uniform_4_f32_slice(self.main.tone.as_ref(), &frame.wall);
            gl.bind_vertex_array(Some(self.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quads));
            gl.enable(glow::BLEND);
            for (unit, target) in [(5, self.glass.as_ref().map(|g| &g.1[0])), (6, self.old.as_ref())] {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, target.map(|t| t.texture));
            }
        }
    }

    /// Copia lo dibujado hasta ahora en la ventana.
    fn copy_screen(&self, to: &Target) {
        let gl = &self.gl;
        // SAFETY: la textura mide lo mismo que la ventana.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.active_texture(glow::TEXTURE0 + 6);
            gl.bind_texture(glow::TEXTURE_2D, Some(to.texture));
            gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, to.size.0 as i32, to.size.1 as i32);
        }
    }

    /// Difumina lo dibujado hasta ahora, para verlo a través de un vidrio.
    fn blur(&self, frame: &Frame) {
        let Some((copy, steps)) = &self.glass else { return };
        let gl = &self.gl;
        self.copy_screen(copy);
        // SAFETY: ninguna textura se lee y escribe a la vez.
        unsafe {
            gl.active_texture(glow::TEXTURE0 + 5);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0 + 6);
            gl.bind_vertex_array(Some(self.empty));
            gl.disable(glow::BLEND);
            let pass = |from: &Target, to: &Target, how: &Program| {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(to.paint));
                gl.bind_texture(glow::TEXTURE_2D, Some(from.texture));
                gl.use_program(Some(how.id));
                gl.viewport(0, 0, to.size.0 as i32, to.size.1 as i32);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            };
            pass(copy, &steps[0], &self.down);
            for pair in steps.windows(2) {
                pass(&pair[0], &pair[1], &self.down);
            }
            for pair in steps.windows(2).rev() {
                pass(&pair[1], &pair[0], &self.up);
            }
        }
        self.use_main(frame);
    }

    /// Guarda la pantalla actual para el cambio de tema. Hay que llamarla tras dibujar y antes de
    /// mostrar: después, OpenGL no garantiza lo que queda.
    pub fn keep(&mut self) {
        self.forget();
        let (w, h) = self.size;
        self.old = self.target(w, h);
        if let Some(old) = &self.old {
            self.copy_screen(old);
        }
    }

    pub fn forget(&mut self) {
        if let Some(old) = self.old.take() {
            self.drop_target(old);
        }
    }

    /// Dibuja `quads`. En cada posición de `cuts` se difumina lo anterior.
    pub fn draw(&self, frame: &Frame, clear: [f32; 4], quads: &[Quad], cuts: &[usize]) {
        let quads = &quads[..quads.len().min(MAX)];
        let gl = &self.gl;
        let each = size_of::<Quad>();
        // SAFETY: `Quad` son 32 números seguidos, y se copian como mucho `MAX`, que es lo que
        // mide el búfer.
        unsafe {
            for (unit, texture) in self.textures.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + unit as u32);
                gl.bind_texture(if unit == 0 { glow::TEXTURE_2D } else { glow::TEXTURE_2D_ARRAY }, Some(*texture));
            }
            self.use_main(frame);
            // Pedirlo de nuevo evita esperar a que la placa termine con el cuadro anterior.
            gl.buffer_data_size(glow::ARRAY_BUFFER, (MAX * each) as i32, glow::STREAM_DRAW);
            gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, std::slice::from_raw_parts(quads.as_ptr().cast(), quads.len() * each));
            gl.clear_color(clear[0], clear[1], clear[2], 1.);
            gl.clear(glow::COLOR_BUFFER_BIT);
            let mut from = 0;
            for cut in cuts.iter().copied().chain([quads.len()]) {
                let cut = cut.min(quads.len());
                if cut > from {
                    for field in 0..FIELDS {
                        gl.vertex_attrib_pointer_f32(field, 4, glow::FLOAT, false, each as i32, (from * each) as i32 + field as i32 * 16);
                    }
                    gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (cut - from) as i32);
                }
                from = cut;
                if cut < quads.len() {
                    self.blur(frame);
                }
            }
        }
    }

    pub fn present(&self) -> bool {
        self.surface.swap_buffers(&self.context).is_ok()
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.use_glass(false);
        self.forget();
    }
}

/// Lineal en los dos sentidos y sin repetir, con esa cantidad de niveles.
///
/// # Safety
/// Tiene que haber una textura elegida en `kind`.
unsafe fn smooth(gl: &glow::Context, kind: u32, levels: i32) {
    let shrink = if levels > 1 { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR };
    // SAFETY: valores que OpenGL conoce.
    unsafe {
        gl.tex_parameter_i32(kind, glow::TEXTURE_MIN_FILTER, shrink as i32);
        gl.tex_parameter_i32(kind, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(kind, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(kind, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(kind, glow::TEXTURE_BASE_LEVEL, 0);
        gl.tex_parameter_i32(kind, glow::TEXTURE_MAX_LEVEL, levels - 1);
    }
}

/// Una textura con `slots` capas cuadradas. Queda elegida.
///
/// # Safety
/// El contexto tiene que estar activo en este hilo.
unsafe fn layers(gl: &glow::Context, side: u32, slots: u32, levels: i32) -> std::result::Result<glow::Texture, String> {
    // SAFETY: se reserva el lugar sin copiar nada.
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(texture));
        for level in 0..levels {
            let side = (side >> level) as i32;
            let empty = glow::PixelUnpackData::Slice(None);
            gl.tex_image_3d(glow::TEXTURE_2D_ARRAY, level, glow::RGBA8 as i32, side, side, slots as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, empty);
        }
        smooth(gl, glow::TEXTURE_2D_ARRAY, levels);
        Ok(texture)
    }
}
