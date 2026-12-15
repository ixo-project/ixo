use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use iced::keyboard;
use iced::mouse;
use iced::widget::shader::{self, wgpu, Primitive, Program, Storage};
use iced::{event, Element, Length, Rectangle};

use crate::engine::FrameBuffer;

#[derive(Debug, Clone)]
pub enum ViewportInput {
    Resize(i32, i32),
    MouseMove { x: i32, y: i32, leave: bool },
    MouseButton { x: i32, y: i32, button: u8, pressed: bool },
    MouseWheel { x: i32, y: i32, dx: i32, dy: i32 },
    NavigateBack,
    NavigateForward,
    KeyEvent { kind: u8, vk: i32, ch: u16, native: i32 },
}

const WGSL_SHADER: &str = r#"
struct Uniforms {
    vp_size: vec2<f32>,
    tex_size: vec2<f32>,
    edge_rgb: vec4<f32>,
};

@group(0) @binding(0) var cef_tex: texture_2d<f32>;
@group(0) @binding(1) var cef_sampler: sampler;
@group(0) @binding(2) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
    );
    var uvs = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let pixel_uv = (in.uv * u.vp_size) / max(u.tex_size, vec2<f32>(1.0, 1.0));
    if (pixel_uv.x > 1.0 || pixel_uv.y > 1.0) {
        return vec4<f32>(u.edge_rgb.rgb, 1.0);
    }
    let c = textureSample(cef_tex, cef_sampler, pixel_uv);
    return vec4<f32>(c.rgb, 1.0);
}
"#;

#[repr(C)]
#[derive(Copy, Clone)]
struct UniformBytes {
    vp_size: [f32; 2],
    tex_size: [f32; 2],
    edge_rgb: [f32; 4],
}

impl UniformBytes {
    fn as_bytes(&self) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(
                (self as *const Self) as *const u8,
                std::mem::size_of::<Self>(),
            )
        }
    }
}

struct TabGpuEntry {
    texture: wgpu::Texture,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    tex_size: (u32, u32),
    last_gen: u64,
    edge_rgb: [f32; 3],
    last_vp_size: (f32, f32),
    last_edge_rgb: [f32; 3],
    last_used: u64,
}

struct CefGpuPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    tabs: HashMap<u64, TabGpuEntry>,
    tex_format: wgpu::TextureFormat,
    use_counter: u64,
}

impl CefGpuPipeline {
    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shoclaw_cef_shader"),
            source: wgpu::ShaderSource::Wgsl(WGSL_SHADER.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shoclaw_cef_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shoclaw_cef_pl"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shoclaw_cef_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shoclaw_cef_sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let tex_format = if target_format.is_srgb() {
            wgpu::TextureFormat::Bgra8UnormSrgb
        } else {
            wgpu::TextureFormat::Bgra8Unorm
        };

        Self {
            pipeline,
            bind_group_layout,
            sampler,
            tabs: HashMap::new(),
            tex_format,
            use_counter: 0,
        }
    }

    fn upload_if_needed(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tab_id: u64,
        vp_size: (f32, f32),
        fb_arc: &Arc<Mutex<FrameBuffer>>,
    ) {
        let Ok(mut fb) = fb_arc.lock() else {
            return;
        };
        if fb.width == 0 || fb.height == 0 || fb.bgra.is_empty() {
            return;
        }

        // Cap GPU textures strictly to visible panes (max 3: primary, split, devtools) via LRU
        self.use_counter = self.use_counter.wrapping_add(1);
        while self.tabs.len() >= 3 && !self.tabs.contains_key(&tab_id) {
            if let Some((&oldest_id, _)) = self.tabs.iter().min_by_key(|(_, e)| e.last_used) {
                self.tabs.remove(&oldest_id);
            } else {
                break;
            }
        }

        let needs_create = match self.tabs.get(&tab_id) {
            Some(entry) => entry.tex_size != (fb.width, fb.height),
            None => true,
        };

        if needs_create {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("shoclaw_cef_tex"),
                size: wgpu::Extent3d {
                    width: fb.width,
                    height: fb.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.tex_format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shoclaw_cef_uniform"),
                size: std::mem::size_of::<UniformBytes>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shoclaw_cef_bg"),
                layout: &self.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform_buf.as_entire_binding(),
                    },
                ],
            });
            self.tabs.insert(
                tab_id,
                TabGpuEntry {
                    texture: tex,
                    uniform_buf,
                    bind_group: bg,
                    tex_size: (fb.width, fb.height),
                    last_gen: 0,
                    edge_rgb: fb.edge_rgb,
                    last_vp_size: (0.0, 0.0),
                    last_edge_rgb: [-1.0, -1.0, -1.0],
                    last_used: self.use_counter,
                },
            );
        }

        if let Some(entry) = self.tabs.get_mut(&tab_id) {
            entry.last_used = self.use_counter;
            if entry.last_gen != fb.generation || needs_create {
                let stride = (fb.width * 4) as usize;
                let (y0, rows, data) = if !needs_create
                    && !fb.full_dirty
                    && fb.dirty_y_min < fb.dirty_y_max
                    && fb.dirty_y_max <= fb.height
                {
                    let y0 = fb.dirty_y_min;
                    let y1 = fb.dirty_y_max;
                    let off = (y0 as usize) * stride;
                    let end = (y1 as usize) * stride;
                    if end <= fb.bgra.len() {
                        (y0, y1 - y0, &fb.bgra[off..end])
                    } else {
                        (0, fb.height, fb.bgra.as_slice())
                    }
                } else {
                    (0, fb.height, fb.bgra.as_slice())
                };
                queue.write_texture(
                    wgpu::ImageCopyTexture {
                        texture: &entry.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(fb.width * 4),
                        rows_per_image: Some(rows),
                    },
                    wgpu::Extent3d {
                        width: fb.width,
                        height: rows,
                        depth_or_array_layers: 1,
                    },
                );
                entry.last_gen = fb.generation;
                entry.edge_rgb = fb.edge_rgb;
                fb.dirty_y_min = u32::MAX;
                fb.dirty_y_max = 0;
                fb.dirty_rects.clear();
                fb.full_dirty = false;
            }
            if needs_create
                || entry.last_vp_size != vp_size
                || entry.last_edge_rgb != entry.edge_rgb
            {
                let edge = if self.tex_format.is_srgb() {
                    fn srgb_to_linear(c: f32) -> f32 {
                        if c <= 0.04045 {
                            c / 12.92
                        } else {
                            ((c + 0.055) / 1.055).powf(2.4)
                        }
                    }
                    [
                        srgb_to_linear(entry.edge_rgb[0]),
                        srgb_to_linear(entry.edge_rgb[1]),
                        srgb_to_linear(entry.edge_rgb[2]),
                        1.0,
                    ]
                } else {
                    [entry.edge_rgb[0], entry.edge_rgb[1], entry.edge_rgb[2], 1.0]
                };
                let u = UniformBytes {
                    vp_size: [vp_size.0.max(1.0), vp_size.1.max(1.0)],
                    tex_size: [entry.tex_size.0 as f32, entry.tex_size.1 as f32],
                    edge_rgb: edge,
                };
                queue.write_buffer(&entry.uniform_buf, 0, u.as_bytes());
                entry.last_vp_size = vp_size;
                entry.last_edge_rgb = entry.edge_rgb;
            }
        }
    }
}

pub struct CefPrimitive {
    tab_id: u64,
    frame: Option<Arc<Mutex<FrameBuffer>>>,
}

impl std::fmt::Debug for CefPrimitive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CefPrimitive")
            .field("tab_id", &self.tab_id)
            .finish()
    }
}

impl Primitive for CefPrimitive {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        storage: &mut Storage,
        bounds: &Rectangle,
        _viewport: &shader::Viewport,
    ) {
        if !storage.has::<CefGpuPipeline>() {
            storage.store(CefGpuPipeline::new(device, format));
        }
        if let Some(ref fb) = self.frame {
            if let Some(pipe) = storage.get_mut::<CefGpuPipeline>() {
                pipe.upload_if_needed(
                    device,
                    queue,
                    self.tab_id,
                    (bounds.width, bounds.height),
                    fb,
                );
            }
        }
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        storage: &Storage,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(pipe) = storage.get::<CefGpuPipeline>() else {
            return;
        };
        let Some(entry) = pipe.tabs.get(&self.tab_id) else {
            return;
        };
        if self.frame.is_none() || clip_bounds.width == 0 || clip_bounds.height == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shoclaw_cef_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.set_viewport(
            clip_bounds.x as f32,
            clip_bounds.y as f32,
            clip_bounds.width as f32,
            clip_bounds.height as f32,
            0.0,
            1.0,
        );
        pass.set_pipeline(&pipe.pipeline);
        pass.set_bind_group(0, &entry.bind_group, &[]);
        pass.draw(0..6, 0..1);
    }
}

pub struct CefViewport<Message> {
    tab_id: u64,
    frame: Option<Arc<Mutex<FrameBuffer>>>,
    on_input: Box<dyn Fn(ViewportInput) -> Message>,
    focused: bool,
}

impl<Message: 'static> CefViewport<Message> {
    pub fn view(
        tab_id: u64,
        frame: Option<Arc<Mutex<FrameBuffer>>>,
        focused: bool,
        on_input: impl Fn(ViewportInput) -> Message + 'static,
    ) -> Element<'static, Message> {
        iced::widget::shader(Self {
            tab_id,
            frame,
            on_input: Box::new(on_input),
            focused,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

pub struct ViewportState {
    last_size: (i32, i32),
    cursor_in: bool,
    last_pos: (i32, i32),
    last_move_sent: Option<std::time::Instant>,
    last_sent_pos: (i32, i32),
    scroll_rem_x: f32,
    scroll_rem_y: f32,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            last_size: (0, 0),
            cursor_in: false,
            last_pos: (0, 0),
            last_move_sent: None,
            last_sent_pos: (-1, -1),
            scroll_rem_x: 0.0,
            scroll_rem_y: 0.0,
        }
    }
}

thread_local! {
    static PRESSED_NATIVE: std::cell::Cell<[i32; 256]> = const { std::cell::Cell::new([0; 256]) };
}

fn native_key_code(physical: &keyboard::key::Physical) -> i32 {
    use keyboard::key::Code as C;
    let keyboard::key::Physical::Code(code) = physical else {
        return 0;
    };
    let (win, xkb, mac): (u32, u32, u32) = match code {
        C::KeyA => (0x1E, 38, 0x00),
        C::KeyB => (0x30, 56, 0x0B),
        C::KeyC => (0x2E, 54, 0x08),
        C::KeyD => (0x20, 40, 0x02),
        C::KeyE => (0x12, 26, 0x0E),
        C::KeyF => (0x21, 41, 0x03),
        C::KeyG => (0x22, 42, 0x05),
        C::KeyH => (0x23, 43, 0x04),
        C::KeyI => (0x17, 31, 0x22),
        C::KeyJ => (0x24, 44, 0x26),
        C::KeyK => (0x25, 45, 0x28),
        C::KeyL => (0x26, 46, 0x25),
        C::KeyM => (0x32, 58, 0x2E),
        C::KeyN => (0x31, 57, 0x2D),
        C::KeyO => (0x18, 32, 0x1F),
        C::KeyP => (0x19, 33, 0x23),
        C::KeyQ => (0x10, 24, 0x0C),
        C::KeyR => (0x13, 27, 0x0F),
        C::KeyS => (0x1F, 39, 0x01),
        C::KeyT => (0x14, 28, 0x11),
        C::KeyU => (0x16, 30, 0x20),
        C::KeyV => (0x2F, 55, 0x09),
        C::KeyW => (0x11, 25, 0x0D),
        C::KeyX => (0x2D, 53, 0x07),
        C::KeyY => (0x15, 29, 0x10),
        C::KeyZ => (0x2C, 52, 0x06),
        C::Digit1 => (0x02, 10, 0x12),
        C::Digit2 => (0x03, 11, 0x13),
        C::Digit3 => (0x04, 12, 0x14),
        C::Digit4 => (0x05, 13, 0x15),
        C::Digit5 => (0x06, 14, 0x17),
        C::Digit6 => (0x07, 15, 0x16),
        C::Digit7 => (0x08, 16, 0x1A),
        C::Digit8 => (0x09, 17, 0x1C),
        C::Digit9 => (0x0A, 18, 0x19),
        C::Digit0 => (0x0B, 19, 0x1D),
        C::Escape => (0x01, 9, 0x35),
        C::Minus => (0x0C, 20, 0x1B),
        C::Equal => (0x0D, 21, 0x18),
        C::Backspace => (0x0E, 22, 0x33),
        C::Tab => (0x0F, 23, 0x30),
        C::BracketLeft => (0x1A, 34, 0x21),
        C::BracketRight => (0x1B, 35, 0x1E),
        C::Enter => (0x1C, 36, 0x24),
        C::ControlLeft => (0x1D, 37, 0x3B),
        C::Semicolon => (0x27, 47, 0x29),
        C::Quote => (0x28, 48, 0x27),
        C::Backquote => (0x29, 49, 0x32),
        C::ShiftLeft => (0x2A, 50, 0x38),
        C::Backslash => (0x2B, 51, 0x2A),
        C::Comma => (0x33, 59, 0x2B),
        C::Period => (0x34, 60, 0x2F),
        C::Slash => (0x35, 61, 0x2C),
        C::ShiftRight => (0x36, 62, 0x3C),
        C::AltLeft => (0x38, 64, 0x3A),
        C::Space => (0x39, 65, 0x31),
        C::CapsLock => (0x3A, 66, 0x39),
        C::F1 => (0x3B, 67, 0x7A),
        C::F2 => (0x3C, 68, 0x78),
        C::F3 => (0x3D, 69, 0x63),
        C::F4 => (0x3E, 70, 0x76),
        C::F5 => (0x3F, 71, 0x60),
        C::F6 => (0x40, 72, 0x61),
        C::F7 => (0x41, 73, 0x62),
        C::F8 => (0x42, 74, 0x64),
        C::F9 => (0x43, 75, 0x65),
        C::F10 => (0x44, 76, 0x6D),
        C::F11 => (0x57, 95, 0x67),
        C::F12 => (0x58, 96, 0x6F),
        C::ControlRight => (0xE01D, 105, 0x3E),
        C::AltRight => (0xE038, 108, 0x3D),
        C::Home => (0xE047, 110, 0x73),
        C::ArrowUp => (0xE048, 111, 0x7E),
        C::PageUp => (0xE049, 112, 0x74),
        C::ArrowLeft => (0xE04B, 113, 0x7B),
        C::ArrowRight => (0xE04D, 114, 0x7C),
        C::End => (0xE04F, 115, 0x77),
        C::ArrowDown => (0xE050, 116, 0x7D),
        C::PageDown => (0xE051, 117, 0x79),
        C::Insert => (0xE052, 118, 0x72),
        C::Delete => (0xE053, 119, 0x75),
        C::SuperLeft => (0xE05B, 133, 0x37),
        C::SuperRight => (0xE05C, 134, 0x36),
        _ => return 0,
    };
    if cfg!(target_os = "windows") {
        win as i32
    } else if cfg!(target_os = "macos") {
        mac as i32
    } else {
        xkb as i32
    }
}

fn iced_key_to_vk(key: &keyboard::Key) -> (i32, u16) {
    use keyboard::key::Named;
    match key {
        keyboard::Key::Named(n) => match n {
            Named::Backspace => (0x08, 0),
            Named::Tab => (0x09, 0),
            Named::Enter => (0x0D, 13),
            Named::Escape => (0x1B, 0),
            Named::Space => (0x20, 32),
            Named::PageUp => (0x21, 0),
            Named::PageDown => (0x22, 0),
            Named::End => (0x23, 0),
            Named::Home => (0x24, 0),
            Named::ArrowLeft => (0x25, 0),
            Named::ArrowUp => (0x26, 0),
            Named::ArrowRight => (0x27, 0),
            Named::ArrowDown => (0x28, 0),
            Named::Insert => (0x2D, 0),
            Named::Delete => (0x2E, 0),
            Named::F1 => (0x70, 0),
            Named::F2 => (0x71, 0),
            Named::F3 => (0x72, 0),
            Named::F4 => (0x73, 0),
            Named::F5 => (0x74, 0),
            Named::F6 => (0x75, 0),
            Named::F7 => (0x76, 0),
            Named::F8 => (0x77, 0),
            Named::F9 => (0x78, 0),
            Named::F10 => (0x79, 0),
            Named::F11 => (0x7A, 0),
            Named::F12 => (0x7B, 0),
            _ => (0, 0),
        },
        keyboard::Key::Character(s) => {
            if let Some(ch) = s.chars().next() {
                let up = ch.to_ascii_uppercase();
                let vk = if up.is_ascii_alphanumeric() {
                    up as i32
                } else {
                    match ch {
                        ';' | ':' => 0xBA,
                        '=' | '+' => 0xBB,
                        ',' | '<' => 0xBC,
                        '-' | '_' => 0xBD,
                        '.' | '>' => 0xBE,
                        '/' | '?' => 0xBF,
                        '`' | '~' => 0xC0,
                        '[' | '{' => 0xDB,
                        '\\' | '|' => 0xDC,
                        ']' | '}' => 0xDD,
                        '\'' | '"' => 0xDE,
                        _ => 0,
                    }
                };
                (vk, ch as u16)
            } else {
                (0, 0)
            }
        }
        keyboard::Key::Unidentified => (0, 0),
    }
}

impl<Message: 'static> Program<Message> for CefViewport<Message> {
    type State = ViewportState;
    type Primitive = CefPrimitive;

    fn update(
        &self,
        state: &mut Self::State,
        event: shader::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        shell: &mut iced::advanced::Shell<'_, Message>,
    ) -> (event::Status, Option<Message>) {
        let bw = bounds.width.round().max(100.0) as i32;
        let bh = bounds.height.round().max(100.0) as i32;
        if state.last_size != (bw, bh) {
            state.last_size = (bw, bh);
            shell.publish((self.on_input)(ViewportInput::Resize(bw, bh)));
        }

        match event {
            shader::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    if state.cursor_in && state.last_sent_pos == (x, y) {
                        return (event::Status::Ignored, None);
                    }
                    let now = std::time::Instant::now();
                    if state.cursor_in {
                        if let Some(prev) = state.last_move_sent {
                            if now.duration_since(prev).as_millis() < 8 {
                                state.last_pos = (x, y);
                                return (event::Status::Ignored, None);
                            }
                        }
                    }
                    state.cursor_in = true;
                    state.last_pos = (x, y);
                    state.last_sent_pos = (x, y);
                    state.last_move_sent = Some(now);
                    return (
                        event::Status::Ignored,
                        Some((self.on_input)(ViewportInput::MouseMove {
                            x,
                            y,
                            leave: false,
                        })),
                    );
                } else if state.cursor_in {
                    state.cursor_in = false;
                    state.last_sent_pos = (-1, -1);
                    let (x, y) = state.last_pos;
                    return (
                        event::Status::Ignored,
                        Some((self.on_input)(ViewportInput::MouseMove {
                            x,
                            y,
                            leave: true,
                        })),
                    );
                }
            }
            shader::Event::Mouse(mouse::Event::CursorLeft) => {
                if state.cursor_in {
                    state.cursor_in = false;
                    let (x, y) = state.last_pos;
                    return (
                        event::Status::Ignored,
                        Some((self.on_input)(ViewportInput::MouseMove {
                            x,
                            y,
                            leave: true,
                        })),
                    );
                }
            }
            shader::Event::Mouse(mouse::Event::ButtonPressed(btn)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    match btn {
                        mouse::Button::Back => {
                            return (
                                event::Status::Captured,
                                Some((self.on_input)(ViewportInput::NavigateBack)),
                            );
                        }
                        mouse::Button::Forward => {
                            return (
                                event::Status::Captured,
                                Some((self.on_input)(ViewportInput::NavigateForward)),
                            );
                        }
                        _ => {
                            let code = match btn {
                                mouse::Button::Middle => 2,
                                mouse::Button::Right => 3,
                                _ => 1,
                            };
                            return (
                                event::Status::Captured,
                                Some((self.on_input)(ViewportInput::MouseButton {
                                    x,
                                    y,
                                    button: code,
                                    pressed: true,
                                })),
                            );
                        }
                    }
                }
            }
            shader::Event::Mouse(mouse::Event::ButtonReleased(btn)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    let code = match btn {
                        mouse::Button::Middle => 2,
                        mouse::Button::Right => 3,
                        _ => 1,
                    };
                    return (
                        event::Status::Captured,
                        Some((self.on_input)(ViewportInput::MouseButton {
                            x,
                            y,
                            button: code,
                            pressed: false,
                        })),
                    );
                }
            }
            shader::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    let (fx, fy) = match delta {
                        mouse::ScrollDelta::Lines { x, y } => (x * 120.0, y * 120.0),
                        mouse::ScrollDelta::Pixels { x, y } => (x, y),
                    };
                    state.scroll_rem_x += fx;
                    state.scroll_rem_y += fy;
                    let dx = state.scroll_rem_x.trunc() as i32;
                    let dy = state.scroll_rem_y.trunc() as i32;
                    state.scroll_rem_x -= dx as f32;
                    state.scroll_rem_y -= dy as f32;
                    if dx != 0 || dy != 0 {
                        return (
                            event::Status::Captured,
                            Some((self.on_input)(ViewportInput::MouseWheel { x, y, dx, dy })),
                        );
                    }
                }
            }
            shader::Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                text,
                ..
            }) if self.focused => {
                // Never swallow browser-level shortcuts (F12, F5, Alt+1..9/Left/Right, Ctrl+1..9/Shift+*/T/W/L/B/H/J/D/R/F/Q)
                let is_digit_phys = matches!(
                    physical_key,
                    keyboard::key::Physical::Code(
                        keyboard::key::Code::Digit1
                            | keyboard::key::Code::Digit2
                            | keyboard::key::Code::Digit3
                            | keyboard::key::Code::Digit4
                            | keyboard::key::Code::Digit5
                            | keyboard::key::Code::Digit6
                            | keyboard::key::Code::Digit7
                            | keyboard::key::Code::Digit8
                            | keyboard::key::Code::Digit9
                    )
                );
                let is_browser_shortcut = matches!(
                    key,
                    keyboard::Key::Named(
                        keyboard::key::Named::F12 | keyboard::key::Named::F5
                    )
                ) || (modifiers.control()
                    && modifiers.shift()
                    && (matches!(
                        physical_key,
                        keyboard::key::Physical::Code(
                            keyboard::key::Code::KeyB
                                | keyboard::key::Code::KeyS
                                | keyboard::key::Code::KeyO
                                | keyboard::key::Code::KeyH
                                | keyboard::key::Code::KeyI
                                | keyboard::key::Code::KeyM
                        )
                    ) || matches!(key, keyboard::Key::Named(keyboard::key::Named::Tab))))
                    || (modifiers.control() && modifiers.alt())
                    || (modifiers.alt()
                        && (is_digit_phys
                            || matches!(
                                key,
                                keyboard::Key::Named(
                                    keyboard::key::Named::ArrowLeft
                                        | keyboard::key::Named::ArrowRight
                                )
                            )))
                    || (modifiers.control()
                        && (is_digit_phys
                            || matches!(
                                key.as_ref(),
                                keyboard::Key::Character(
                                    "t" | "T" | "w" | "W" | "l" | "L" | "b" | "B" | "h" | "H"
                                        | "j" | "J" | "d" | "D" | "r" | "R" | "f" | "F" | "q"
                                        | "Q" | "=" | "+" | "-" | "_" | "0" | ","
                                )
                            )));
                if is_browser_shortcut {
                    return (event::Status::Ignored, None);
                }
                let (vk, ch) = iced_key_to_vk(&key);
                if vk != 0 {
                    shell.publish((self.on_input)(ViewportInput::KeyEvent {
                        kind: 0,
                        vk,
                        ch,
                        native: {
                            let native = native_key_code(&physical_key);
                            PRESSED_NATIVE.with(|t| {
                                let mut table = t.get();
                                table[(vk & 0xFF) as usize] = native;
                                t.set(table);
                            });
                            native
                        },
                    }));
                }
                if let Some(txt) = text {
                    for c in txt.chars() {
                        if !c.is_control() || c == '\r' || c == '\t' {
                            shell.publish((self.on_input)(ViewportInput::KeyEvent {
                                kind: 2,
                                vk: c as i32,
                                ch: c as u16,
                                native: 0,
                            }));
                        }
                    }
                }
                return (event::Status::Captured, None);
            }
            shader::Event::Keyboard(keyboard::Event::KeyReleased { key, .. }) if self.focused => {
                let (vk, ch) = iced_key_to_vk(&key);
                if vk != 0 {
                    return (
                        event::Status::Captured,
                        Some((self.on_input)(ViewportInput::KeyEvent {
                            kind: 1,
                            vk,
                            ch,
                            native: PRESSED_NATIVE.with(|t| t.get()[(vk & 0xFF) as usize]),
                        })),
                    );
                }
            }
            _ => {}
        }

        (event::Status::Ignored, None)
    }

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        CefPrimitive {
            tab_id: self.tab_id,
            frame: self.frame.clone(),
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Idle
        } else {
            mouse::Interaction::None
        }
    }
}
