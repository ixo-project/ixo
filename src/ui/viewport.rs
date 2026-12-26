 use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use iced::keyboard;
use iced::mouse;
use iced::wgpu;
use iced::widget::shader::{self, Action, Pipeline, Primitive, Program};
use iced::{window, Element, Event, Length, Rectangle};

use crate::engine::{AcceleratedFrame, DirectInputHandle, FrameBuffer, PopupRect};

#[derive(Debug, Clone)]
pub enum ViewportInput {
    Resize(i32, i32),
    MouseMove { x: i32, y: i32, leave: bool },
    MouseButton { x: i32, y: i32, button: u8, pressed: bool },
    MouseWheel { x: i32, y: i32, dx: i32, dy: i32 },
    NavigateBack,
    NavigateForward,
    KeyEvent { kind: u8, vk: i32, ch: u16, native: i32 },
    Batch(Vec<ViewportInput>),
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
    let slide_x = u.edge_rgb.w;
    let p = vec2<f32>(in.uv.x * u.vp_size.x - slide_x, in.uv.y * u.vp_size.y);
    let pixel_uv = p / max(u.tex_size, vec2<f32>(1.0, 1.0));
    if (abs(slide_x) > 0.5 && (pixel_uv.x < 0.0 || pixel_uv.x > 1.0 || pixel_uv.y < 0.0 || pixel_uv.y > 1.0)) {
        return vec4<f32>(0.055, 0.067, 0.09, 1.0);
    }
    let clamped_uv = clamp(pixel_uv, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));
    let c = textureSample(cef_tex, cef_sampler, clamped_uv);
    let fade = 1.0 - clamp(abs(slide_x) / 260.0, 0.0, 0.28);
    return vec4<f32>(c.rgb * fade, 1.0);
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

static WORKSPACE_SLIDE_PX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SMOOTH_SCROLL_ENABLED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);
static SCROLL_SPEED_BITS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(1.0_f32.to_bits());

#[inline]
pub fn set_smooth_scroll_enabled(enabled: bool) {
    SMOOTH_SCROLL_ENABLED.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

#[inline]
fn smooth_scroll_enabled() -> bool {
    SMOOTH_SCROLL_ENABLED.load(std::sync::atomic::Ordering::Relaxed)
}

#[inline]
pub fn set_scroll_speed(speed: f32) {
    let clamped = crate::config::clamp_scroll_speed(speed);
    SCROLL_SPEED_BITS.store(clamped.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

#[inline]
pub fn scroll_speed() -> f32 {
    let raw = f32::from_bits(SCROLL_SPEED_BITS.load(std::sync::atomic::Ordering::Relaxed));
    crate::config::clamp_scroll_speed(raw)
}

const WHEEL_NOTCH_PX: f32 = 96.0;

#[inline]
fn wheel_notch_px_with_speed(speed: f32) -> f32 {
    WHEEL_NOTCH_PX * crate::config::clamp_scroll_speed(speed)
}
const SMOOTH_SCROLL_TAU_SECS: f32 = 0.068;
const SMOOTH_SCROLL_MAX_REM: f32 = 1800.0;
const SMOOTH_SCROLL_SETTLE_PX: f32 = 0.35;

/// Scales continuous touchpad `ScrollDelta::Pixels` into responsive browser scroll pixels.
///
/// On Linux Wayland, `winit` forwards raw `wl_pointer.axis` surface units (~10 units per
/// discrete notch, much smaller than native Chrome/Firefox/GTK Wayland scroll scaling).
/// A smoothstep precision-to-flick curve keeps slow reading precise (~4.8x) while fast
/// flicks glide smoothly down long pages (up to ~8.6x), preserving exact scroll angle.
fn scale_trackpad_pixels_for_os(px: f32, py: f32, is_linux: bool) -> (f32, f32) {
    if !is_linux {
        return (px, py);
    }
    let mag = px.hypot(py);
    if mag <= 0.001 {
        return (0.0, 0.0);
    }
    let t = ((mag - 4.0) / 24.0).clamp(0.0, 1.0);
    let boost = t * t * (3.0 - 2.0 * t);
    let factor = 4.8 + boost * 3.8;
    (px * factor, py * factor)
}

#[inline]
fn scale_trackpad_pixels_with_speed(px: f32, py: f32, is_linux: bool, speed: f32) -> (f32, f32) {
    let (sx, sy) = scale_trackpad_pixels_for_os(px, py, is_linux);
    let mult = crate::config::clamp_scroll_speed(speed);
    (sx * mult, sy * mult)
}

#[inline]
fn scale_trackpad_pixels(px: f32, py: f32) -> (f32, f32) {
    scale_trackpad_pixels_with_speed(px, py, cfg!(target_os = "linux"), scroll_speed())
}

#[inline]
fn scale_native_scroll_delta_for_os(
    delta: mouse::ScrollDelta,
    is_linux: bool,
    speed: f32,
) -> mouse::ScrollDelta {
    match delta {
        mouse::ScrollDelta::Pixels { x, y } => {
            let (sx, sy) = scale_trackpad_pixels_with_speed(x, y, is_linux, speed);
            mouse::ScrollDelta::Pixels { x: sx, y: sy }
        }
        mouse::ScrollDelta::Lines { x, y } => {
            let mult = crate::config::clamp_scroll_speed(speed);
            mouse::ScrollDelta::Lines {
                x: x * mult,
                y: y * mult,
            }
        }
    }
}

/// Zero-overhead widget wrapper that applies Ixo's trackpad curve and user `scroll_speed`
/// multiplier to wheel/trackpad events before handing them to a native Iced `scrollable`.
struct ScrollBoost<'a, Message> {
    content: Element<'a, Message>,
}

impl<Message> iced::advanced::Widget<Message, iced::Theme, iced::Renderer>
    for ScrollBoost<'_, Message>
{
    fn size(&self) -> iced::Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> iced::Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &Event,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
            let boosted = Event::Mouse(mouse::Event::WheelScrolled {
                delta: scale_native_scroll_delta_for_os(
                    *delta,
                    cfg!(target_os = "linux"),
                    scroll_speed(),
                ),
            });
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                &boosted,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        } else {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

/// Wraps a native Iced `scrollable` so Linux Wayland trackpad deltas and the user's
/// `Scroll & Trackpad Speed` setting apply consistently on internal pages and panels.
pub fn boost_scrollable<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(ScrollBoost {
        content: content.into(),
    })
}

/// Advances a frame-rate-independent exponential smooth-scroll axis by `dt_secs`,
/// conserving sub-pixel remainders in `frac` so total scrolled pixels match the target.
fn advance_smooth_axis(rem: &mut f32, frac: &mut f32, dt_secs: f32) -> i32 {
    if rem.abs() <= SMOOTH_SCROLL_SETTLE_PX {
        if *rem != 0.0 {
            *frac += *rem;
            *rem = 0.0;
        }
        let tail = frac.round() as i32;
        if tail != 0 {
            *frac = 0.0;
        }
        return tail;
    }
    let dt = dt_secs.clamp(0.001, 0.033);
    let alpha = 1.0 - (-dt / SMOOTH_SCROLL_TAU_SECS).exp();
    let mut step = *rem * alpha;
    *rem -= step;
    if rem.abs() <= SMOOTH_SCROLL_SETTLE_PX {
        step += *rem;
        *rem = 0.0;
    }
    *frac += step;
    let whole = frac.trunc() as i32;
    *frac -= whole as f32;
    whole
}

#[inline]
pub fn set_workspace_slide_offset_px(px: f32) {
    WORKSPACE_SLIDE_PX.store(px.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

#[inline]
fn workspace_slide_offset_px() -> f32 {
    f32::from_bits(WORKSPACE_SLIDE_PX.load(std::sync::atomic::Ordering::Relaxed))
}

fn encode_edge_rgb(edge_rgb: [f32; 3], is_srgb: bool, slide_px: f32) -> [f32; 4] {
    if is_srgb {
        fn srgb_to_linear(c: f32) -> f32 {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        [
            srgb_to_linear(edge_rgb[0]),
            srgb_to_linear(edge_rgb[1]),
            srgb_to_linear(edge_rgb[2]),
            slide_px,
        ]
    } else {
        [edge_rgb[0], edge_rgb[1], edge_rgb[2], slide_px]
    }
}

#[cfg(target_os = "linux")]
const DMABUF_RING_MAX_SLOTS: usize = 4;

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DmaBufKey {
    dev: u64,
    ino: u64,
    w: u32,
    h: u32,
    modifier: u64,
    format: wgpu::TextureFormat,
}

#[cfg(target_os = "linux")]
fn dmabuf_key_for(accel: &AcceleratedFrame, format: wgpu::TextureFormat) -> Option<DmaBufKey> {
    use std::os::fd::AsRawFd;
    let fd = accel.planes.first()?.fd.as_raw_fd();
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::fstat(fd, &mut st) };
    if rc == 0 && st.st_ino != 0 {
        Some(DmaBufKey {
            dev: st.st_dev as u64,
            ino: st.st_ino as u64,
            w: accel.width,
            h: accel.height,
            modifier: accel.modifier,
            format,
        })
    } else {
        None
    }
}

static PENDING_GPU_EVICTIONS: std::sync::OnceLock<std::sync::Mutex<Vec<u64>>> =
    std::sync::OnceLock::new();
static OPEN_WINDOW_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
static HOVER_SUPPRESS_EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
static HOVER_SUPPRESS_UNTIL_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[inline]
fn hover_clock_ms() -> u64 {
    HOVER_SUPPRESS_EPOCH
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

/// Briefly suppresses synthetic hover `CursorMoved` events during abrupt viewport geometry
/// shifts (e.g., entering/exiting HTML5 fullscreen when the topbar & sidebar hide/show),
/// preventing stale tooltips (like YouTube's seek-bar preview) from firing at old coords.
pub fn suppress_hover_briefly(duration_ms: u64) {
    let until = hover_clock_ms().saturating_add(duration_ms);
    HOVER_SUPPRESS_UNTIL_MS.fetch_max(until, std::sync::atomic::Ordering::Relaxed);
}

#[inline]
fn clear_hover_suppression() {
    HOVER_SUPPRESS_UNTIL_MS.store(0, std::sync::atomic::Ordering::Relaxed);
}

#[inline]
fn is_hover_suppressed() -> bool {
    let until = HOVER_SUPPRESS_UNTIL_MS.load(std::sync::atomic::Ordering::Relaxed);
    until != 0 && hover_clock_ms() < until
}

/// Updates the active open-window count so `CefGpuPipeline`'s LRU texture cap scales cleanly
/// with visible panes across multiple windows (strictly 3 textures when 1 window is open).
pub fn set_open_window_count(count: usize) {
    OPEN_WINDOW_COUNT.store(count.max(1), std::sync::atomic::Ordering::Relaxed);
}

#[inline]
fn gpu_texture_lru_cap_for(open_windows: usize) -> usize {
    open_windows.max(1).saturating_mul(3).min(24)
}

#[inline]
fn gpu_texture_lru_cap() -> usize {
    gpu_texture_lru_cap_for(OPEN_WINDOW_COUNT.load(std::sync::atomic::Ordering::Relaxed))
}

/// Schedules immediate release of GPU textures / Linux DMA-BUF ring slots for a closed,
/// sleeping, or hidden tab so Ixo Browser Core never holds stale VRAM/RAM buffers.
pub fn evict_gpu_tab(tab_id: u64) {
    let list = PENDING_GPU_EVICTIONS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(mut guard) = list.lock() {
        if !guard.contains(&tab_id) {
            guard.push(tab_id);
        }
    }
}

fn drain_gpu_evictions<T>(tabs: &mut HashMap<u64, T>) {
    let Some(list) = PENDING_GPU_EVICTIONS.get() else {
        return;
    };
    if let Ok(mut guard) = list.lock() {
        for id in guard.drain(..) {
            tabs.remove(&id);
        }
    }
}

struct PopupGpuEntry {
    texture: wgpu::Texture,
    _uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    is_cpu_texture: bool,
    tex_size: (u32, u32),
    tex_format: wgpu::TextureFormat,
    last_gen: u64,
    rect: PopupRect,
}

fn compute_popup_physical_rect(
    clip_bounds: &Rectangle<u32>,
    vp_logical: (f32, f32),
    popup_rect: PopupRect,
) -> Option<(f32, f32, f32, f32)> {
    if clip_bounds.width == 0 || clip_bounds.height == 0 || popup_rect.width == 0 || popup_rect.height == 0 {
        return None;
    }
    let scale_x = clip_bounds.width as f32 / vp_logical.0.max(1.0);
    let scale_y = clip_bounds.height as f32 / vp_logical.1.max(1.0);
    let clip_left = clip_bounds.x as f32;
    let clip_top = clip_bounds.y as f32;
    let clip_right = (clip_bounds.x + clip_bounds.width) as f32;
    let clip_bottom = (clip_bounds.y + clip_bounds.height) as f32;

    let raw_left = clip_left + (popup_rect.x as f32) * scale_x;
    let raw_top = clip_top + (popup_rect.y as f32) * scale_y;
    let raw_right = raw_left + (popup_rect.width as f32) * scale_x;
    let raw_bottom = raw_top + (popup_rect.height as f32) * scale_y;

    let left = raw_left.clamp(clip_left, clip_right);
    let top = raw_top.clamp(clip_top, clip_bottom);
    let right = raw_right.clamp(left, clip_right);
    let bottom = raw_bottom.clamp(top, clip_bottom);
    let w = right - left;
    let h = bottom - top;
    if w < 1.0 || h < 1.0 {
        return None;
    }
    Some((left, top, w, h))
}

struct TabGpuEntry {
    texture: wgpu::Texture,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    #[cfg(target_os = "linux")]
    dmabuf_ring: Vec<(DmaBufKey, wgpu::Texture, wgpu::BindGroup)>,
    #[cfg(target_os = "linux")]
    active_dmabuf: Option<usize>,
    is_cpu_texture: bool,
    tex_size: (u32, u32),
    tex_format: wgpu::TextureFormat,
    last_gen: u64,
    edge_rgb: [f32; 3],
    last_vp_size: (f32, f32),
    last_edge_rgb: [f32; 3],
    last_slide_px: f32,
    last_used: u64,
}

impl TabGpuEntry {
    fn active_bind_group(&self) -> &wgpu::BindGroup {
        #[cfg(target_os = "linux")]
        if let Some(idx) = self.active_dmabuf {
            if let Some(slot) = self.dmabuf_ring.get(idx) {
                return &slot.2;
            }
        }
        &self.bind_group
    }
}

pub fn perf_log_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("IXO_PERF_LOG").is_some())
}

static PERF_ZC_FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PERF_ZC_HITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PERF_ZC_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PERF_REDRAWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PERF_VIEWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PERF_VIEW_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn record_view_sample(elapsed_us: u64) {
    if !perf_log_enabled() {
        return;
    }
    use std::sync::atomic::Ordering;
    PERF_VIEWS.fetch_add(1, Ordering::Relaxed);
    PERF_VIEW_US.fetch_add(elapsed_us, Ordering::Relaxed);
}

fn maybe_flush_perf_log() {
    use std::sync::atomic::Ordering;
    static LAST_PRINT: std::sync::OnceLock<std::sync::Mutex<std::time::Instant>> =
        std::sync::OnceLock::new();
    let mu = LAST_PRINT.get_or_init(|| std::sync::Mutex::new(std::time::Instant::now()));
    if let Ok(mut last) = mu.try_lock() {
        let dt = last.elapsed().as_secs_f64();
        if dt >= 1.0 {
            let zc = PERF_ZC_FRAMES.swap(0, Ordering::Relaxed);
            let hits = PERF_ZC_HITS.swap(0, Ordering::Relaxed);
            let us = PERF_ZC_US.swap(0, Ordering::Relaxed);
            let redraws = PERF_REDRAWS.swap(0, Ordering::Relaxed);
            let views = PERF_VIEWS.swap(0, Ordering::Relaxed);
            let view_us = PERF_VIEW_US.swap(0, Ordering::Relaxed);
            let cef_paints = crate::engine::take_cef_paint_count();
            *last = std::time::Instant::now();
            if zc > 0 || cef_paints > 0 || redraws > 15 {
                let cef_fps = cef_paints as f64 / dt;
                let zc_fps = zc as f64 / dt;
                let redraw_fps = redraws as f64 / dt;
                let view_fps = views as f64 / dt;
                let avg_prepare_us = us / zc.max(1);
                let avg_view_us = view_us / views.max(1);
                eprintln!(
                    "[ixo][perf] cef_fps={cef_fps:.1} zc_fps={zc_fps:.1} redraw_fps={redraw_fps:.1} view_fps={view_fps:.1}({avg_view_us}us) dmabuf_hit={hits}/{zc} prepare_us={avg_prepare_us}"
                );
            }
        }
    }
}

fn record_redraw_sample() {
    if !perf_log_enabled() {
        return;
    }
    PERF_REDRAWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    maybe_flush_perf_log();
}

fn record_perf_sample(hit: bool, elapsed_us: u64) {
    if !perf_log_enabled() {
        return;
    }
    use std::sync::atomic::Ordering;
    PERF_ZC_FRAMES.fetch_add(1, Ordering::Relaxed);
    if hit {
        PERF_ZC_HITS.fetch_add(1, Ordering::Relaxed);
    }
    PERF_ZC_US.fetch_add(elapsed_us, Ordering::Relaxed);
    maybe_flush_perf_log();
}

pub struct CefGpuPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    tabs: HashMap<u64, TabGpuEntry>,
    popups: HashMap<u64, PopupGpuEntry>,
    tex_format: wgpu::TextureFormat,
    use_counter: u64,
}

impl Pipeline for CefGpuPipeline {
    fn new(
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        Self::create(device, format)
    }

    fn trim(&mut self) {
        drain_gpu_evictions(&mut self.tabs);
        self.popups.retain(|id, _| self.tabs.contains_key(id));
    }
}

impl CefGpuPipeline {
    fn create(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ixo_cef_shader"),
            source: wgpu::ShaderSource::Wgsl(WGSL_SHADER.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ixo_cef_bgl"),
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
            label: Some("ixo_cef_pl"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ixo_cef_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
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
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ixo_cef_sampler"),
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
            popups: HashMap::new(),
            tex_format,
            use_counter: 0,
        }
    }

    fn upload_popup_if_needed(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tab_id: u64,
        fb: &mut FrameBuffer,
    ) {
        if !fb.popup_visible {
            self.popups.remove(&tab_id);
            return;
        }
        let rect = fb.popup_rect;
        if let Some(accel) = fb.popup_accelerated.take() {
            let desired_format = accel_wgpu_format(&accel, self.tex_format.is_srgb());
            let (w, h) = (accel.width, accel.height);
            if w > 0 && h > 0 {
                if let Ok(tex) = import_zero_copy_texture(device, accel, desired_format) {
                    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                    let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ixo_cef_popup_uniform"),
                        size: std::mem::size_of::<UniformBytes>() as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("ixo_cef_popup_bg"),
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
                    let u = UniformBytes {
                        vp_size: [w as f32, h as f32],
                        tex_size: [w as f32, h as f32],
                        edge_rgb: encode_edge_rgb([0.055, 0.067, 0.09], desired_format.is_srgb(), 0.0),
                    };
                    queue.write_buffer(&uniform_buf, 0, u.as_bytes());
                    self.popups.insert(
                        tab_id,
                        PopupGpuEntry {
                            texture: tex,
                            _uniform_buf: uniform_buf,
                            bind_group: bg,
                            is_cpu_texture: false,
                            tex_size: (w, h),
                            tex_format: desired_format,
                            last_gen: fb.popup_generation,
                            rect,
                        },
                    );
                }
            }
            return;
        }

        if fb.popup_width > 0 && fb.popup_height > 0 && !fb.popup_bgra.is_empty() {
            let (w, h) = (fb.popup_width, fb.popup_height);
            let needs_create = match self.popups.get(&tab_id) {
                Some(entry) => {
                    !entry.is_cpu_texture
                        || entry.tex_size != (w, h)
                        || entry.tex_format != self.tex_format
                }
                None => true,
            };
            if needs_create {
                let tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("ixo_cef_popup_tex"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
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
                    label: Some("ixo_cef_popup_uniform"),
                    size: std::mem::size_of::<UniformBytes>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ixo_cef_popup_bg"),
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
                let u = UniformBytes {
                    vp_size: [w as f32, h as f32],
                    tex_size: [w as f32, h as f32],
                    edge_rgb: encode_edge_rgb([0.055, 0.067, 0.09], self.tex_format.is_srgb(), 0.0),
                };
                queue.write_buffer(&uniform_buf, 0, u.as_bytes());
                self.popups.insert(
                    tab_id,
                    PopupGpuEntry {
                        texture: tex,
                        _uniform_buf: uniform_buf,
                        bind_group: bg,
                        is_cpu_texture: true,
                        tex_size: (w, h),
                        tex_format: self.tex_format,
                        last_gen: 0,
                        rect,
                    },
                );
            }
            if let Some(entry) = self.popups.get_mut(&tab_id) {
                entry.rect = rect;
                if entry.last_gen != fb.popup_generation || needs_create {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &entry.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        fb.popup_bgra.as_slice(),
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(w * 4),
                            rows_per_image: Some(h),
                        },
                        wgpu::Extent3d {
                            width: w,
                            height: h,
                            depth_or_array_layers: 1,
                        },
                    );
                    entry.last_gen = fb.popup_generation;
                }
            }
        } else if let Some(entry) = self.popups.get_mut(&tab_id) {
            entry.rect = rect;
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
        drain_gpu_evictions(&mut self.tabs);
        self.popups.retain(|id, _| self.tabs.contains_key(id));
        let zero_copy = crate::engine::is_zero_copy_gpu_enabled();
        let slide_px = workspace_slide_offset_px();
        let Ok(mut fb) = fb_arc.lock() else {
            return;
        };
        self.upload_popup_if_needed(device, queue, tab_id, &mut fb);
        if zero_copy {
            let accel_opt = fb.accelerated.take();
            if accel_opt.is_none() && fb.bgra.is_empty() {
                // Still update viewport uniform if size or workspace slide offset changed
                if let Some(entry) = self.tabs.get_mut(&tab_id) {
                    entry.last_used = self.use_counter;
                    if entry.last_vp_size != vp_size || (entry.last_slide_px - slide_px).abs() > 0.01 {
                        let u = UniformBytes {
                            vp_size: [vp_size.0.max(1.0), vp_size.1.max(1.0)],
                            tex_size: [entry.tex_size.0 as f32, entry.tex_size.1 as f32],
                            edge_rgb: encode_edge_rgb(entry.edge_rgb, entry.tex_format.is_srgb(), slide_px),
                        };
                        queue.write_buffer(&entry.uniform_buf, 0, u.as_bytes());
                        entry.last_vp_size = vp_size;
                        entry.last_slide_px = slide_px;
                    }
                }
                return;
            }
            if let Some(accel) = accel_opt {
            let gen = fb.generation;
            let edge_rgb = fb.edge_rgb;
            drop(fb);

            let desired_format = accel_wgpu_format(&accel, self.tex_format.is_srgb());
            let (w, h) = (accel.width, accel.height);
            if w == 0 || h == 0 {
                return;
            }

            self.use_counter = self.use_counter.wrapping_add(1);
            let lru_cap = gpu_texture_lru_cap();
            while self.tabs.len() >= lru_cap && !self.tabs.contains_key(&tab_id) {
                if let Some((&oldest_id, _)) = self.tabs.iter().min_by_key(|(_, e)| e.last_used) {
                    self.tabs.remove(&oldest_id);
                } else {
                    break;
                }
            }

            // True Zero-Copy Direct Bind across Linux (Vulkan DMA-BUF), Windows (DX12 DXGI),
            // and macOS (Metal IOSurface): zero CPU copy, zero GPU-to-GPU copy, zero extra queue.submit.
            // On Linux, also cache imported DMA-BUF Vulkan images + bind groups by kernel (st_dev, st_ino)
            // so CEF's reused swapchain pool buffers take 0 Vulkan allocations / 0 DRM ioctls per frame.
            let t0 = if perf_log_enabled() {
                Some(std::time::Instant::now())
            } else {
                None
            };
            #[cfg(target_os = "linux")]
            {
                if let Some(key) = dmabuf_key_for(&accel, desired_format) {
                    if let Some(existing) = self.tabs.get_mut(&tab_id) {
                        if let Some(hit_idx) = existing.dmabuf_ring.iter().position(|(k, _, _)| *k == key) {
                            // True LRU: move hit slot to MRU back so active swapchain buffers are never evicted.
                            let mru_idx = existing.dmabuf_ring.len() - 1;
                            if hit_idx != mru_idx {
                                let entry_item = existing.dmabuf_ring.remove(hit_idx);
                                existing.dmabuf_ring.push(entry_item);
                            }
                            existing.active_dmabuf = Some(mru_idx);
                            existing.last_gen = gen;
                            existing.last_used = self.use_counter;
                            let dirty = existing.tex_size != (w, h)
                                || existing.last_vp_size != vp_size
                                || existing.last_edge_rgb != edge_rgb
                                || (existing.last_slide_px - slide_px).abs() > 0.01;
                            if dirty {
                                let edge = encode_edge_rgb(edge_rgb, desired_format.is_srgb(), slide_px);
                                let u = UniformBytes {
                                    vp_size: [vp_size.0.max(1.0), vp_size.1.max(1.0)],
                                    tex_size: [w as f32, h as f32],
                                    edge_rgb: edge,
                                };
                                queue.write_buffer(&existing.uniform_buf, 0, u.as_bytes());
                                existing.tex_size = (w, h);
                                existing.last_vp_size = vp_size;
                                existing.last_edge_rgb = edge_rgb;
                                existing.edge_rgb = edge_rgb;
                                existing.last_slide_px = slide_px;
                            }
                            if let Some(start) = t0 {
                                record_perf_sample(true, start.elapsed().as_micros() as u64);
                            }
                            return;
                        }
                    }
                    // Cache miss: import DMA-BUF once and retain in a 6-slot per-tab ring.
                    match import_zero_copy_texture(device, accel, desired_format) {
                        Ok(tex) => {
                            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                            if let Some(existing) = self.tabs.get_mut(&tab_id) {
                                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                                    label: Some("ixo_cef_bg"),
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
                                            resource: existing.uniform_buf.as_entire_binding(),
                                        },
                                    ],
                                });
                                if existing.tex_size != (w, h) {
                                    existing.dmabuf_ring.clear();
                                } else if existing.dmabuf_ring.len() >= DMABUF_RING_MAX_SLOTS {
                                    // Evict least-recently-used buffer at index 0.
                                    existing.dmabuf_ring.remove(0);
                                }
                                existing.dmabuf_ring.push((key, tex, bg));
                                existing.active_dmabuf = Some(existing.dmabuf_ring.len() - 1);
                                existing.last_gen = gen;
                                existing.last_used = self.use_counter;
                                let dirty = existing.tex_size != (w, h)
                                    || existing.last_vp_size != vp_size
                                    || existing.last_edge_rgb != edge_rgb
                                    || (existing.last_slide_px - slide_px).abs() > 0.01;
                                if dirty {
                                    let edge = encode_edge_rgb(edge_rgb, desired_format.is_srgb(), slide_px);
                                    let u = UniformBytes {
                                        vp_size: [vp_size.0.max(1.0), vp_size.1.max(1.0)],
                                        tex_size: [w as f32, h as f32],
                                        edge_rgb: edge,
                                    };
                                    queue.write_buffer(&existing.uniform_buf, 0, u.as_bytes());
                                    existing.tex_size = (w, h);
                                    existing.last_vp_size = vp_size;
                                    existing.last_edge_rgb = edge_rgb;
                                    existing.edge_rgb = edge_rgb;
                                    existing.last_slide_px = slide_px;
                                }
                            } else {
                                let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
                                    label: Some("ixo_cef_uniform"),
                                    size: std::mem::size_of::<UniformBytes>() as u64,
                                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                                    mapped_at_creation: false,
                                });
                                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                                    label: Some("ixo_cef_bg"),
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
                                let edge = encode_edge_rgb(edge_rgb, desired_format.is_srgb(), slide_px);
                                let u = UniformBytes {
                                    vp_size: [vp_size.0.max(1.0), vp_size.1.max(1.0)],
                                    tex_size: [w as f32, h as f32],
                                    edge_rgb: edge,
                                };
                                queue.write_buffer(&uniform_buf, 0, u.as_bytes());
                                let dummy_tex = device.create_texture(&wgpu::TextureDescriptor {
                                    label: Some("ixo_cef_dummy"),
                                    size: wgpu::Extent3d {
                                        width: 1,
                                        height: 1,
                                        depth_or_array_layers: 1,
                                    },
                                    mip_level_count: 1,
                                    sample_count: 1,
                                    dimension: wgpu::TextureDimension::D2,
                                    format: desired_format,
                                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                                    view_formats: &[],
                                });
                                let dummy_view =
                                    dummy_tex.create_view(&wgpu::TextureViewDescriptor::default());
                                let dummy_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                                    label: Some("ixo_cef_dummy_bg"),
                                    layout: &self.bind_group_layout,
                                    entries: &[
                                        wgpu::BindGroupEntry {
                                            binding: 0,
                                            resource: wgpu::BindingResource::TextureView(&dummy_view),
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
                                        texture: dummy_tex,
                                        uniform_buf,
                                        bind_group: dummy_bg,
                                        dmabuf_ring: vec![(key, tex, bg)],
                                        active_dmabuf: Some(0),
                                        is_cpu_texture: false,
                                        tex_size: (w, h),
                                        tex_format: desired_format,
                                        last_gen: gen,
                                        edge_rgb,
                                        last_vp_size: vp_size,
                                        last_edge_rgb: edge_rgb,
                                        last_slide_px: slide_px,
                                        last_used: self.use_counter,
                                    },
                                );
                            }
                            if let Some(start) = t0 {
                                record_perf_sample(false, start.elapsed().as_micros() as u64);
                            }
                        }
                        Err(err) => {
                            static LOGGED_ERR: std::sync::atomic::AtomicBool =
                                std::sync::atomic::AtomicBool::new(false);
                            if !LOGGED_ERR.swap(true, std::sync::atomic::Ordering::Relaxed) {
                                eprintln!("[ixo][gpu] Zero-Copy GPU import error: {err}");
                            }
                            crate::engine::trigger_zero_copy_fallback(&err, true);
                        }
                    }
                    return;
                }
            }
            match import_zero_copy_texture(device, accel, desired_format) {
                Ok(tex) => {
                    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                    let (uniform_buf, uniform_dirty) = if let Some(existing) = self.tabs.remove(&tab_id) {
                        let dirty = existing.tex_size != (w, h)
                            || existing.last_vp_size != vp_size
                            || existing.last_edge_rgb != edge_rgb
                            || (existing.last_slide_px - slide_px).abs() > 0.01;
                        (existing.uniform_buf, dirty)
                    } else {
                        (
                            device.create_buffer(&wgpu::BufferDescriptor {
                                label: Some("ixo_cef_uniform"),
                                size: std::mem::size_of::<UniformBytes>() as u64,
                                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                                mapped_at_creation: false,
                            }),
                            true,
                        )
                    };
                    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("ixo_cef_bg"),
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
                    if uniform_dirty {
                        let edge = encode_edge_rgb(edge_rgb, desired_format.is_srgb(), slide_px);
                        let u = UniformBytes {
                            vp_size: [vp_size.0.max(1.0), vp_size.1.max(1.0)],
                            tex_size: [w as f32, h as f32],
                            edge_rgb: edge,
                        };
                        queue.write_buffer(&uniform_buf, 0, u.as_bytes());
                    }
                    self.tabs.insert(
                        tab_id,
                        TabGpuEntry {
                            texture: tex,
                            uniform_buf,
                            bind_group: bg,
                            #[cfg(target_os = "linux")]
                            dmabuf_ring: Vec::new(),
                            #[cfg(target_os = "linux")]
                            active_dmabuf: None,
                            is_cpu_texture: false,
                            tex_size: (w, h),
                            tex_format: desired_format,
                            last_gen: gen,
                            edge_rgb,
                            last_vp_size: vp_size,
                            last_edge_rgb: edge_rgb,
                            last_slide_px: slide_px,
                            last_used: self.use_counter,
                        },
                    );
                    if let Some(start) = t0 {
                        record_perf_sample(false, start.elapsed().as_micros() as u64);
                    }
                }
                Err(err) => {
                    static LOGGED_ERR: std::sync::atomic::AtomicBool =
                        std::sync::atomic::AtomicBool::new(false);
                    if !LOGGED_ERR.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        eprintln!("[ixo][gpu] Zero-Copy GPU import error: {err}");
                    }
                    crate::engine::trigger_zero_copy_fallback(&err, true);
                }
            }
            return;
            }
        }

        if fb.width == 0 || fb.height == 0 || fb.bgra.is_empty() {
            return;
        }

        // Cap GPU textures strictly to visible panes (3 per open window: primary, split, devtools) via LRU
        self.use_counter = self.use_counter.wrapping_add(1);
        let lru_cap = gpu_texture_lru_cap();
        while self.tabs.len() >= lru_cap && !self.tabs.contains_key(&tab_id) {
            if let Some((&oldest_id, _)) = self.tabs.iter().min_by_key(|(_, e)| e.last_used) {
                self.tabs.remove(&oldest_id);
            } else {
                break;
            }
        }

        let needs_create = match self.tabs.get(&tab_id) {
            Some(entry) => {
                !entry.is_cpu_texture
                    || entry.tex_size != (fb.width, fb.height)
                    || entry.tex_format != self.tex_format
            }
            None => true,
        };

        if needs_create {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ixo_cef_tex"),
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
                label: Some("ixo_cef_uniform"),
                size: std::mem::size_of::<UniformBytes>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ixo_cef_bg"),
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
                    #[cfg(target_os = "linux")]
                    dmabuf_ring: Vec::new(),
                    #[cfg(target_os = "linux")]
                    active_dmabuf: None,
                    is_cpu_texture: true,
                    tex_size: (fb.width, fb.height),
                    tex_format: self.tex_format,
                    last_gen: 0,
                    edge_rgb: fb.edge_rgb,
                    last_vp_size: (0.0, 0.0),
                    last_edge_rgb: [-1.0, -1.0, -1.0],
                    last_slide_px: 0.0,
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
                    wgpu::TexelCopyTextureInfo {
                        texture: &entry.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout {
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
                || (entry.last_slide_px - slide_px).abs() > 0.01
            {
                let edge = encode_edge_rgb(entry.edge_rgb, self.tex_format.is_srgb(), slide_px);
                let u = UniformBytes {
                    vp_size: [vp_size.0.max(1.0), vp_size.1.max(1.0)],
                    tex_size: [entry.tex_size.0 as f32, entry.tex_size.1 as f32],
                    edge_rgb: edge,
                };
                queue.write_buffer(&entry.uniform_buf, 0, u.as_bytes());
                entry.last_vp_size = vp_size;
                entry.last_edge_rgb = entry.edge_rgb;
                entry.last_slide_px = slide_px;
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
    type Pipeline = CefGpuPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        _viewport: &shader::Viewport,
    ) {
        record_redraw_sample();
        if let Some(ref fb) = self.frame {
            pipeline.upload_if_needed(
                device,
                queue,
                self.tab_id,
                (bounds.width, bounds.height),
                fb,
            );
        }
    }

    fn render(
        &self,
        pipeline: &Self::Pipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(entry) = pipeline.tabs.get(&self.tab_id) else {
            return;
        };
        if self.frame.is_none() || clip_bounds.width == 0 || clip_bounds.height == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ixo_cef_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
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
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, entry.active_bind_group(), &[]);
        pass.draw(0..6, 0..1);

        if let Some(popup) = pipeline.popups.get(&self.tab_id) {
            if let Some((px, py, pw, ph)) =
                compute_popup_physical_rect(clip_bounds, entry.last_vp_size, popup.rect)
            {
                let sx = (px.floor() as u32).max(clip_bounds.x);
                let sy = (py.floor() as u32).max(clip_bounds.y);
                let sw = (pw.ceil() as u32).min(clip_bounds.x + clip_bounds.width - sx);
                let sh = (ph.ceil() as u32).min(clip_bounds.y + clip_bounds.height - sy);
                if sw > 0 && sh > 0 {
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.set_viewport(px, py, pw, ph, 0.0, 1.0);
                    pass.set_bind_group(0, &popup.bind_group, &[]);
                    pass.draw(0..6, 0..1);
                }
            }
        }
    }
}

pub struct CefViewport<Message> {
    tab_id: u64,
    frame: Option<Arc<Mutex<FrameBuffer>>>,
    direct_input: Option<DirectInputHandle>,
    cef_modifiers: u32,
    ctrl_held: bool,
    on_input: Box<dyn Fn(ViewportInput) -> Message>,
    focused: bool,
}

impl<Message: 'static> CefViewport<Message> {
    pub fn view(
        tab_id: u64,
        frame: Option<Arc<Mutex<FrameBuffer>>>,
        direct_input: Option<DirectInputHandle>,
        cef_modifiers: u32,
        ctrl_held: bool,
        focused: bool,
        on_input: impl Fn(ViewportInput) -> Message + 'static,
    ) -> Element<'static, Message> {
        iced::widget::shader(Self {
            tab_id,
            frame,
            direct_input,
            cef_modifiers,
            ctrl_held,
            on_input: Box::new(on_input),
            focused,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

#[cfg(windows)]
fn drop_point(bounds: Rectangle, _cursor: mouse::Cursor) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetCursorPos, WindowFromPoint, GA_ROOT};
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt).ok()?;
        let hwnd = GetAncestor(WindowFromPoint(pt), GA_ROOT);
        if !ScreenToClient(hwnd, &mut pt).as_bool() {
            return None;
        }
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let pos = iced::Point::new(pt.x as f32 / scale, pt.y as f32 / scale);
        bounds
            .contains(pos)
            .then(|| ((pos.x - bounds.x).round() as i32, (pos.y - bounds.y).round() as i32))
    }
}

#[cfg(not(windows))]
fn drop_point(bounds: Rectangle, cursor: mouse::Cursor, last_pos: (i32, i32)) -> Option<(i32, i32)> {
    if let Some(p) = cursor.position_in(bounds) {
        return Some((p.x.round() as i32, p.y.round() as i32));
    }
    // Wayland suppresses wl_pointer::motion during external OS drag-and-drop sessions,
    // so cursor.position_in(bounds) is None. Fall back to last known viewport cursor or center.
    let bw = bounds.width.round().max(1.0) as i32;
    let bh = bounds.height.round().max(1.0) as i32;
    if last_pos.0 > 0 && last_pos.0 < bw && last_pos.1 > 0 && last_pos.1 < bh {
        Some(last_pos)
    } else {
        Some((bw / 2, bh / 2))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RedrawPace {
    None,
    NextFrame,
    At(std::time::Instant),
}

/// Adaptive redraw pacer for `CefViewport`.
///
/// - Interactive input (144Hz mouse-wheel smooth glide, touchpad gestures, direct typing,
///   web drag) and sustained >80 FPS animations (`<= 12.5ms` intervals) use `NextFrame`
///   (`Action::request_redraw()`) for full VSync smoothness with 0 `IxoApp::view()` rebuilds.
/// - Continuous 16–75 FPS video & moderate animations (24/25/30/50/60fps) use timed
///   `At(instant)` (`Action::request_redraw_at(...)`) paced to CEF's actual cadence while
///   keeping `FAST_DRAW_UNTIL_MS` extended, eliminating both 144Hz over-redraws on 60fps
///   video and per-frame `frame_ready_stream()` / `IxoApp::view()` rebuilds on 24–30fps video.
/// - `FAST_DRAW_UNTIL_MS` always expires strictly before `fast_until` / `paced_until` so the
///   final frame is guaranteed to render and subsequent paints wake `frame_ready_stream()`.
#[derive(Default)]
struct FramePacer {
    last_drawn_gen: u64,
    last_gen_at: Option<std::time::Instant>,
    ema_interval_ms: Option<f32>,
    high_fps_streak: u8,
    fast_until: Option<std::time::Instant>,
    paced_until: Option<std::time::Instant>,
    miss_streak: u8,
}

impl FramePacer {
    /// Intervals at or below 12.5ms (~80 FPS) indicate high-refresh (>60fps) content
    /// (90/120/144Hz animations) while keeping 60fps video (16.67ms, even with jitter) paced.
    const HIGH_FPS_INTERVAL_MS: f32 = 12.5;
    /// Intervals up to 75ms (~13.3 FPS) cover 23.976/24fps video (41.7ms + 3:2 pulldown jitter)
    /// while leaving sparse UI blinks (e.g. 500ms text caret) event-driven.
    const MAX_STREAM_INTERVAL_MS: f32 = 75.0;
    const HIGH_FPS_PROMOTE_STREAK: u8 = 3;
    const FAST_TAIL_MS: u64 = 220;
    const FAST_SUPPRESS_MS: u64 = 190;
    const PACED_TAIL_MS: u64 = 260;
    const PACED_SUPPRESS_MS: u64 = 200;

    fn boost_interactive(&mut self, now: std::time::Instant, duration_ms: u64) {
        let deadline = now + std::time::Duration::from_millis(duration_ms);
        self.fast_until = Some(match self.fast_until {
            Some(existing) if existing > deadline => existing,
            _ => deadline,
        });
    }

    fn on_redraw(&mut self, now: std::time::Instant, cur_gen: u64) -> (RedrawPace, Option<u64>) {
        let mut extend_fast_draw_ms: Option<u64> = None;
        let frame_changed = cur_gen != self.last_drawn_gen;

        if frame_changed {
            let gen_delta = cur_gen.wrapping_sub(self.last_drawn_gen).max(1);
            let prev_at = self.last_gen_at;
            self.last_drawn_gen = cur_gen;
            self.last_gen_at = Some(now);
            self.miss_streak = 0;

            if let Some(prev) = prev_at {
                let raw_dt_ms = now.duration_since(prev).as_secs_f32() * 1000.0;
                let sample_ms = raw_dt_ms / (gen_delta as f32);
                let max_gap_ms = Self::MAX_STREAM_INTERVAL_MS * (gen_delta as f32).min(4.0);

                if raw_dt_ms <= max_gap_ms && sample_ms <= Self::MAX_STREAM_INTERVAL_MS {
                    let clamped_sample = sample_ms.clamp(6.0, Self::MAX_STREAM_INTERVAL_MS);
                    let ema = match self.ema_interval_ms {
                        None => clamped_sample,
                        Some(prev_ema) => {
                            let alpha = if gen_delta >= 2 {
                                0.55
                            } else if clamped_sample > prev_ema * 1.5 {
                                0.45
                            } else {
                                0.20
                            };
                            prev_ema * (1.0 - alpha) + clamped_sample * alpha
                        }
                    };
                    self.ema_interval_ms = Some(ema);

                    if ema <= Self::HIGH_FPS_INTERVAL_MS
                        && sample_ms <= Self::HIGH_FPS_INTERVAL_MS
                    {
                        self.high_fps_streak = self.high_fps_streak.saturating_add(1);
                    } else {
                        self.high_fps_streak = 0;
                    }

                    if self.high_fps_streak >= Self::HIGH_FPS_PROMOTE_STREAK {
                        self.boost_interactive(now, Self::FAST_TAIL_MS);
                        extend_fast_draw_ms = Some(Self::FAST_SUPPRESS_MS);
                    } else {
                        let paced_deadline =
                            now + std::time::Duration::from_millis(Self::PACED_TAIL_MS);
                        self.paced_until = Some(paced_deadline);
                        extend_fast_draw_ms = Some(Self::PACED_SUPPRESS_MS);
                    }
                } else {
                    self.ema_interval_ms = None;
                    self.high_fps_streak = 0;
                }
            }
        }

        if self.fast_until.is_some_and(|until| now < until) {
            return (RedrawPace::NextFrame, extend_fast_draw_ms);
        }
        self.fast_until = None;

        if let Some(until) = self.paced_until {
            if now < until {
                let delay_ms = if frame_changed {
                    let target_ms = self.ema_interval_ms.unwrap_or(16.67);
                    // Wake ~1.5ms ahead of nominal cadence so 60Hz monitors still lock
                    // cleanly to 60 FPS without dropping VSyncs, while 144Hz monitors
                    // stay near the content's native 24-60 FPS instead of spinning at 144.
                    (target_ms - 1.5).clamp(11.0, 50.0)
                } else {
                    self.miss_streak = self.miss_streak.saturating_add(1);
                    match self.miss_streak {
                        1 => 6.0,
                        2 => 12.0,
                        _ => self.ema_interval_ms.unwrap_or(30.0).clamp(16.0, 42.0),
                    }
                };
                let next_at = (now + std::time::Duration::from_secs_f32(delay_ms / 1000.0))
                    .min(until);
                return (RedrawPace::At(next_at), extend_fast_draw_ms);
            }
            self.paced_until = None;
            self.ema_interval_ms = None;
            self.high_fps_streak = 0;
            self.miss_streak = 0;
        }

        (RedrawPace::None, extend_fast_draw_ms)
    }
}

pub struct ViewportState {
    last_size: (i32, i32),
    cursor_in: bool,
    last_pos: (i32, i32),
    last_move_sent: Option<std::time::Instant>,
    last_sent_pos: (i32, i32),
    pixel_rem_x: f32,
    pixel_rem_y: f32,
    pixel_pos: (i32, i32),
    last_pixel_flush: Option<std::time::Instant>,
    smooth_rem_x: f32,
    smooth_rem_y: f32,
    smooth_frac_x: f32,
    smooth_frac_y: f32,
    smooth_pos: (i32, i32),
    last_smooth_step: Option<std::time::Instant>,
    last_wheel_tab_id: u64,
    pacer: FramePacer,
    dragging_files: bool,
    drag_enter_sent: bool,
    last_drag_over_sent: Option<std::time::Instant>,
    drop_hovered: std::collections::HashSet<std::path::PathBuf>,
    drop_files: Vec<std::path::PathBuf>,
    drop_batch_at: Option<std::time::Instant>,
    pending_drop: Option<(std::time::Instant, i32, i32, bool)>,
    local_buttons_mask: u32,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            last_size: (0, 0),
            cursor_in: false,
            last_pos: (0, 0),
            last_move_sent: None,
            last_sent_pos: (-1, -1),
            pixel_rem_x: 0.0,
            pixel_rem_y: 0.0,
            pixel_pos: (0, 0),
            last_pixel_flush: None,
            smooth_rem_x: 0.0,
            smooth_rem_y: 0.0,
            smooth_frac_x: 0.0,
            smooth_frac_y: 0.0,
            smooth_pos: (0, 0),
            last_smooth_step: None,
            last_wheel_tab_id: 0,
            pacer: FramePacer::default(),
            dragging_files: false,
            drag_enter_sent: false,
            last_drag_over_sent: None,
            drop_hovered: std::collections::HashSet::new(),
            drop_files: Vec::new(),
            drop_batch_at: None,
            pending_drop: None,
            local_buttons_mask: 0,
        }
    }
}

impl ViewportState {
    fn clear_scroll_state(&mut self) {
        self.pixel_rem_x = 0.0;
        self.pixel_rem_y = 0.0;
        self.last_pixel_flush = None;
        self.smooth_rem_x = 0.0;
        self.smooth_rem_y = 0.0;
        self.smooth_frac_x = 0.0;
        self.smooth_frac_y = 0.0;
        self.last_smooth_step = None;
    }
}

thread_local! {
    static PRESSED_NATIVE: std::cell::Cell<[i32; 256]> = const { std::cell::Cell::new([0; 256]) };
    /// Keys whose key-down went straight to the page, so their key-up takes the same path
    /// and cannot overtake a key-down still waiting in the window's update queue.
    static PRESSED_DIRECT: std::cell::Cell<[bool; 256]> = const { std::cell::Cell::new([false; 256]) };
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
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let mut pending: Vec<ViewportInput> = Vec::new();
        // Windows reports minimized windows as 0x0; ignore degenerate bounds so we never
        // overwrite CEF's real viewport size with a tiny 200x160 box in the top-left corner.
        if bounds.width >= 1.0 && bounds.height >= 1.0 {
            let bw = bounds.width.round().max(100.0) as i32;
            let bh = bounds.height.round().max(100.0) as i32;
            if state.last_size != (bw, bh) {
                state.last_size = (bw, bh);
                pending.push(ViewportInput::Resize(bw, bh));
            }
        }

        let mut captured = false;
        let mut request_redraw = false;
        let mut request_redraw_at: Option<std::time::Instant> = None;

        match event {
            Event::Window(window::Event::RedrawRequested(_)) => {
                crate::engine::pump_cef_burst();
                if state.last_wheel_tab_id != self.tab_id {
                    state.clear_scroll_state();
                    state.last_wheel_tab_id = self.tab_id;
                }
                let now = std::time::Instant::now();
                // Flush VSync-coalesced 1:1 touchpad pixel deltas so tail movement never stalls.
                if state.pixel_rem_x.abs() >= 1.0 || state.pixel_rem_y.abs() >= 1.0 {
                    let dx = state.pixel_rem_x.trunc() as i32;
                    let dy = state.pixel_rem_y.trunc() as i32;
                    state.pixel_rem_x -= dx as f32;
                    state.pixel_rem_y -= dy as f32;
                    if dx != 0 || dy != 0 {
                        let (px, py) = state.pixel_pos;
                        state.last_pixel_flush = Some(now);
                        if let Some(ref di) = self.direct_input {
                            di.send_mouse_wheel(px, py, dx, dy, self.cef_modifiers);
                        } else {
                            pending.push(ViewportInput::MouseWheel { x: px, y: py, dx, dy });
                        }
                        state.pacer.boost_interactive(now, 240);
                        crate::engine::extend_fast_draw_until(210);
                        request_redraw = true;
                    }
                }
                // Advance frame-rate-independent 144Hz smooth mouse-wheel glide.
                if state.smooth_rem_x.abs() > 0.0
                    || state.smooth_rem_y.abs() > 0.0
                    || state.smooth_frac_x.abs() >= 0.5
                    || state.smooth_frac_y.abs() >= 0.5
                {
                    let dt = state
                        .last_smooth_step
                        .map(|prev| now.duration_since(prev).as_secs_f32())
                        .unwrap_or(1.0 / 120.0);
                    state.last_smooth_step = Some(now);
                    let dx = advance_smooth_axis(&mut state.smooth_rem_x, &mut state.smooth_frac_x, dt);
                    let dy = advance_smooth_axis(&mut state.smooth_rem_y, &mut state.smooth_frac_y, dt);
                    if dx != 0 || dy != 0 {
                        let (sx, sy) = state.smooth_pos;
                        if let Some(ref di) = self.direct_input {
                            di.send_mouse_wheel(sx, sy, dx, dy, self.cef_modifiers);
                        } else {
                            pending.push(ViewportInput::MouseWheel { x: sx, y: sy, dx, dy });
                        }
                    }
                    if state.smooth_rem_x != 0.0 || state.smooth_rem_y != 0.0 {
                        state.pacer.boost_interactive(now, 240);
                        crate::engine::extend_fast_draw_until(210);
                        request_redraw = true;
                    } else {
                        state.last_smooth_step = None;
                        state.pacer.boost_interactive(now, 160);
                        crate::engine::extend_fast_draw_until(130);
                        request_redraw = true;
                    }
                }
                if state.cursor_in && !state.dragging_files && state.last_pos != state.last_sent_pos {
                    let (x, y) = state.last_pos;
                    state.last_sent_pos = (x, y);
                    state.last_move_sent = Some(std::time::Instant::now());
                    let effective_mods = self.cef_modifiers | state.local_buttons_mask;
                    if let Some(ref di) = self.direct_input {
                        di.send_mouse_move(x, y, effective_mods, false);
                    } else {
                        pending.push(ViewportInput::MouseMove {
                            x,
                            y,
                            leave: false,
                        });
                    }
                }
                if let Some(batch_at) = state.drop_batch_at {
                    if !state.drop_files.is_empty() && batch_at.elapsed().as_millis() >= 25 {
                        let files = std::mem::take(&mut state.drop_files);
                        state.drop_hovered.clear();
                        state.drop_batch_at = None;
                        #[cfg(windows)]
                        let pt = drop_point(bounds, cursor);
                        #[cfg(not(windows))]
                        let pt = drop_point(bounds, cursor, state.last_pos);
                        if let (Some(di), Some((x, y))) = (&self.direct_input, pt) {
                            di.drag_files_enter(x, y, &files);
                            state.pending_drop = Some((std::time::Instant::now(), x, y, false));
                        }
                    }
                    request_redraw = true;
                }
                if let Some((at, x, y, ref mut over_sent)) = state.pending_drop {
                    let elapsed = at.elapsed().as_millis();
                    if !*over_sent && elapsed >= 60 {
                        *over_sent = true;
                        if let Some(ref di) = self.direct_input {
                            di.drag_files_over(x, y);
                        }
                    } else if *over_sent && elapsed >= 130 {
                        state.pending_drop = None;
                        state.dragging_files = false;
                        state.drag_enter_sent = false;
                        if let Some(ref di) = self.direct_input {
                            di.drag_files_drop(x, y);
                        }
                    }
                    request_redraw = true;
                }
                let cur_gen = crate::engine::cef_frame_generation();
                let (pace, fast_draw_ms) = state.pacer.on_redraw(now, cur_gen);
                if let Some(ms) = fast_draw_ms {
                    crate::engine::extend_fast_draw_until(ms);
                }
                match pace {
                    RedrawPace::NextFrame => request_redraw = true,
                    RedrawPace::At(at) => request_redraw_at = Some(at),
                    RedrawPace::None => {}
                }
            }
            Event::Window(window::Event::Unfocused) => {
                state.local_buttons_mask = 0;
                if let Some(ref di) = self.direct_input {
                    if di.is_web_dragging() {
                        di.cancel_web_drag();
                    }
                }
            }
            Event::Window(window::Event::FileHovered(path)) => {
                if let Some(ref di) = self.direct_input {
                    if di.is_web_dragging() {
                        di.cancel_web_drag();
                    }
                }
                state.dragging_files = true;
                if !path.as_os_str().is_empty() {
                    state.drop_hovered.insert(path.clone());
                }
                if !state.drag_enter_sent {
                    if let (Some(di), Some(pos)) = (&self.direct_input, cursor.position_in(bounds)) {
                        let x = pos.x.round() as i32;
                        let y = pos.y.round() as i32;
                        state.last_pos = (x, y);
                        let hovered: Vec<std::path::PathBuf> =
                            state.drop_hovered.iter().cloned().collect();
                        di.drag_files_enter(x, y, &hovered);
                        state.drag_enter_sent = true;
                        state.last_drag_over_sent = Some(std::time::Instant::now());
                        request_redraw = true;
                    }
                }
            }
            Event::Window(window::Event::FilesHoveredLeft) => {
                if state.drag_enter_sent {
                    if let Some(ref di) = self.direct_input {
                        di.drag_files_leave();
                    }
                }
                state.dragging_files = false;
                state.drag_enter_sent = false;
                state.last_drag_over_sent = None;
                state.drop_hovered.clear();
                state.drop_files.clear();
                state.drop_batch_at = None;
                state.pending_drop = None;
            }
            Event::Window(window::Event::FileDropped(path)) => {
                if !path.as_os_str().is_empty() && !state.drop_files.contains(path) {
                    state.drop_files.push(path.clone());
                }
                if !state.drop_hovered.is_empty() && state.drop_files.len() >= state.drop_hovered.len() {
                    let files = std::mem::take(&mut state.drop_files);
                    state.drop_hovered.clear();
                    state.drop_batch_at = None;
                    #[cfg(windows)]
                    let pt = drop_point(bounds, cursor);
                    #[cfg(not(windows))]
                    let pt = drop_point(bounds, cursor, state.last_pos);
                    if let (Some(di), Some((x, y))) = (&self.direct_input, pt) {
                        di.drag_files_enter(x, y, &files);
                        state.pending_drop = Some((std::time::Instant::now(), x, y, false));
                        request_redraw = true;
                        captured = true;
                    }
                } else {
                    state.drop_batch_at = Some(std::time::Instant::now());
                    request_redraw = true;
                    captured = true;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging_files {
                    if let Some(pos) = cursor.position_in(bounds) {
                        let x = pos.x.round() as i32;
                        let y = pos.y.round() as i32;
                        state.last_pos = (x, y);
                        let now = std::time::Instant::now();
                        if !state.drag_enter_sent {
                            if let Some(ref di) = self.direct_input {
                                let hovered: Vec<std::path::PathBuf> =
                                    state.drop_hovered.iter().cloned().collect();
                                di.drag_files_enter(x, y, &hovered);
                                state.drag_enter_sent = true;
                                state.last_drag_over_sent = Some(now);
                                request_redraw = true;
                            }
                        } else if state
                            .last_drag_over_sent
                            .map(|prev| now.duration_since(prev).as_millis() >= 16)
                            .unwrap_or(true)
                        {
                            if let Some(ref di) = self.direct_input {
                                di.drag_files_over(x, y);
                                state.last_drag_over_sent = Some(now);
                                request_redraw = true;
                            }
                        }
                    } else if state.drag_enter_sent {
                        if let Some(ref di) = self.direct_input {
                            di.drag_files_leave();
                        }
                        state.drag_enter_sent = false;
                        state.last_drag_over_sent = None;
                    }
                } else if let Some(pos) = cursor.position_in(bounds) {
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    if is_hover_suppressed() {
                        state.cursor_in = false;
                        state.last_pos = (x, y);
                        state.last_sent_pos = (-1, -1);
                        return None;
                    }
                    let skip = if state.cursor_in && state.last_sent_pos == (x, y) {
                        true
                    } else if state.cursor_in {
                        if let Some(prev) = state.last_move_sent {
                            if std::time::Instant::now().duration_since(prev).as_millis() < 8 {
                                state.last_pos = (x, y);
                                request_redraw = true;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if !skip {
                        state.cursor_in = true;
                        state.last_pos = (x, y);
                        state.last_sent_pos = (x, y);
                        let now = std::time::Instant::now();
                        state.last_move_sent = Some(now);
                        let effective_mods = self.cef_modifiers | state.local_buttons_mask;
                        if let Some(ref di) = self.direct_input {
                            di.send_mouse_move(x, y, effective_mods, false);
                            if di.is_web_dragging() {
                                state.pacer.boost_interactive(now, 180);
                                crate::engine::extend_fast_draw_until(150);
                                request_redraw = true;
                            }
                        } else {
                            pending.push(ViewportInput::MouseMove {
                                x,
                                y,
                                leave: false,
                            });
                        }
                    }
                } else if state.cursor_in {
                    state.cursor_in = false;
                    state.last_sent_pos = (-1, -1);
                    crate::engine::reset_web_cursor();
                    let (x, y) = state.last_pos;
                    let effective_mods = self.cef_modifiers | state.local_buttons_mask;
                    if let Some(ref di) = self.direct_input {
                        di.send_mouse_move(x, y, effective_mods, true);
                    } else {
                        pending.push(ViewportInput::MouseMove {
                            x,
                            y,
                            leave: true,
                        });
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.cursor_in {
                    state.cursor_in = false;
                    state.last_sent_pos = (-1, -1);
                    crate::engine::reset_web_cursor();
                    let (x, y) = state.last_pos;
                    let effective_mods = self.cef_modifiers | state.local_buttons_mask;
                    if let Some(ref di) = self.direct_input {
                        di.send_mouse_move(x, y, effective_mods, true);
                    } else {
                        pending.push(ViewportInput::MouseMove {
                            x,
                            y,
                            leave: true,
                        });
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(btn)) => {
                clear_hover_suppression();
                if let Some(pos) = cursor.position_in(bounds) {
                    state.clear_scroll_state();
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    state.last_pos = (x, y);
                    captured = true;
                    match btn {
                        mouse::Button::Back => {
                            pending.push(ViewportInput::NavigateBack);
                        }
                        mouse::Button::Forward => {
                            pending.push(ViewportInput::NavigateForward);
                        }
                        _ => {
                            let (code, bit) = match btn {
                                mouse::Button::Middle => (2, 1 << 5),
                                mouse::Button::Right => (3, 1 << 6),
                                _ => (1, 1 << 4),
                            };
                            state.local_buttons_mask |= bit;
                            pending.push(ViewportInput::MouseButton {
                                x,
                                y,
                                button: code,
                                pressed: true,
                            });
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(btn)) => {
                let (code, bit) = match btn {
                    mouse::Button::Middle => (2, 1 << 5),
                    mouse::Button::Right => (3, 1 << 6),
                    _ => (1, 1 << 4),
                };
                let was_held = (state.local_buttons_mask & bit) != 0;
                state.local_buttons_mask &= !bit;
                if *btn == mouse::Button::Left
                    && self
                        .direct_input
                        .as_ref()
                        .is_some_and(|di| di.is_web_dragging())
                {
                    let drop_pos = cursor
                        .position_in(bounds)
                        .map(|pos| (pos.x.round() as i32, pos.y.round() as i32));
                    if let Some(ref di) = self.direct_input {
                        di.end_web_drag(
                            drop_pos,
                            (self.cef_modifiers | state.local_buttons_mask) & !(1 << 4),
                        );
                    }
                    state.pacer.boost_interactive(std::time::Instant::now(), 200);
                    crate::engine::extend_fast_draw_until(170);
                    request_redraw = true;
                    captured = true;
                } else if let Some(pos) = cursor.position_in(bounds) {
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    captured = true;
                    pending.push(ViewportInput::MouseButton {
                        x,
                        y,
                        button: code,
                        pressed: false,
                    });
                } else if was_held {
                    let (x, y) = state.last_pos;
                    pending.push(ViewportInput::MouseButton {
                        x,
                        y,
                        button: code,
                        pressed: false,
                    });
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let x = pos.x.round() as i32;
                    let y = pos.y.round() as i32;
                    let now = std::time::Instant::now();
                    if state.last_wheel_tab_id != self.tab_id {
                        state.clear_scroll_state();
                        state.last_wheel_tab_id = self.tab_id;
                    }
                    captured = true;
                    if self.ctrl_held {
                        let (dx, dy) = match *delta {
                            mouse::ScrollDelta::Lines { x, y } => {
                                ((x * 120.0).round() as i32, (y * 120.0).round() as i32)
                            }
                            mouse::ScrollDelta::Pixels { x, y } => {
                                (x.round() as i32, y.round() as i32)
                            }
                        };
                        if dx != 0 || dy != 0 {
                            pending.push(ViewportInput::MouseWheel { x, y, dx, dy });
                        }
                    } else {
                        match *delta {
                            mouse::ScrollDelta::Lines { x: lx, y: ly } => {
                                state.pixel_rem_x = 0.0;
                                state.pixel_rem_y = 0.0;
                                let notch_px = wheel_notch_px_with_speed(scroll_speed());
                                let fx = lx * notch_px;
                                let fy = ly * notch_px;
                                if !smooth_scroll_enabled() {
                                    let dx = fx.round() as i32;
                                    let dy = fy.round() as i32;
                                    if dx != 0 || dy != 0 {
                                        if let Some(ref di) = self.direct_input {
                                            di.send_mouse_wheel(x, y, dx, dy, self.cef_modifiers);
                                        } else {
                                            pending.push(ViewportInput::MouseWheel { x, y, dx, dy });
                                        }
                                        state.pacer.boost_interactive(now, 240);
                                        crate::engine::extend_fast_draw_until(210);
                                        request_redraw = true;
                                    }
                                } else {
                                    if fx != 0.0
                                        && state.smooth_rem_x != 0.0
                                        && fx.signum() != state.smooth_rem_x.signum()
                                    {
                                        state.smooth_rem_x = 0.0;
                                        state.smooth_frac_x = 0.0;
                                    }
                                    if fy != 0.0
                                        && state.smooth_rem_y != 0.0
                                        && fy.signum() != state.smooth_rem_y.signum()
                                    {
                                        state.smooth_rem_y = 0.0;
                                        state.smooth_frac_y = 0.0;
                                    }
                                    state.smooth_rem_x = (state.smooth_rem_x + fx)
                                        .clamp(-SMOOTH_SCROLL_MAX_REM, SMOOTH_SCROLL_MAX_REM);
                                    state.smooth_rem_y = (state.smooth_rem_y + fy)
                                        .clamp(-SMOOTH_SCROLL_MAX_REM, SMOOTH_SCROLL_MAX_REM);
                                    state.smooth_pos = (x, y);
                                    // Emit an immediate first slice when starting from rest for 0ms feel.
                                    if state.last_smooth_step.is_none() {
                                        let dx = advance_smooth_axis(
                                            &mut state.smooth_rem_x,
                                            &mut state.smooth_frac_x,
                                            0.010,
                                        );
                                        let dy = advance_smooth_axis(
                                            &mut state.smooth_rem_y,
                                            &mut state.smooth_frac_y,
                                            0.010,
                                        );
                                        state.last_smooth_step = Some(now);
                                        if dx != 0 || dy != 0 {
                                            if let Some(ref di) = self.direct_input {
                                                di.send_mouse_wheel(
                                                    x,
                                                    y,
                                                    dx,
                                                    dy,
                                                    self.cef_modifiers,
                                                );
                                            } else {
                                                pending.push(ViewportInput::MouseWheel {
                                                    x,
                                                    y,
                                                    dx,
                                                    dy,
                                                });
                                            }
                                        }
                                    }
                                    state.pacer.boost_interactive(now, 360);
                                    crate::engine::extend_fast_draw_until(320);
                                    request_redraw = true;
                                }
                            }
                            mouse::ScrollDelta::Pixels { x: px, y: py } => {
                                state.smooth_rem_x = 0.0;
                                state.smooth_rem_y = 0.0;
                                state.smooth_frac_x = 0.0;
                                state.smooth_frac_y = 0.0;
                                state.last_smooth_step = None;
                                let (spx, spy) = scale_trackpad_pixels(px, py);
                                state.pixel_rem_x += spx;
                                state.pixel_rem_y += spy;
                                state.pixel_pos = (x, y);
                                let flush_now = state
                                    .last_pixel_flush
                                    .map(|prev| now.duration_since(prev).as_millis() >= 6)
                                    .unwrap_or(true);
                                if flush_now {
                                    let dx = state.pixel_rem_x.trunc() as i32;
                                    let dy = state.pixel_rem_y.trunc() as i32;
                                    state.pixel_rem_x -= dx as f32;
                                    state.pixel_rem_y -= dy as f32;
                                    if dx != 0 || dy != 0 {
                                        state.last_pixel_flush = Some(now);
                                        if let Some(ref di) = self.direct_input {
                                            di.send_mouse_wheel(x, y, dx, dy, self.cef_modifiers);
                                        } else {
                                            pending.push(ViewportInput::MouseWheel {
                                                x,
                                                y,
                                                dx,
                                                dy,
                                            });
                                        }
                                    }
                                }
                                state.pacer.boost_interactive(now, 240);
                                crate::engine::extend_fast_draw_until(210);
                                request_redraw = true;
                            }
                        }
                    }
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                text,
                ..
            }) if self.focused => {
                if matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape))
                    && self
                        .direct_input
                        .as_ref()
                        .is_some_and(|di| di.is_web_dragging())
                {
                    if let Some(ref di) = self.direct_input {
                        di.cancel_web_drag();
                    }
                    state.local_buttons_mask &= !(1 << 4);
                    request_redraw = true;
                    captured = true;
                } else {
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
                ) || (modifiers.command()
                    && modifiers.shift()
                    && !modifiers.alt()
                    && matches!(
                        physical_key,
                        keyboard::key::Physical::Code(
                            keyboard::key::Code::KeyB
                                | keyboard::key::Code::KeyS
                                | keyboard::key::Code::KeyO
                                | keyboard::key::Code::KeyH
                                | keyboard::key::Code::KeyI
                                | keyboard::key::Code::KeyM
                                | keyboard::key::Code::KeyN
                                | keyboard::key::Code::KeyT
                        )
                    ))
                    || (modifiers.control()
                        && modifiers.shift()
                        && matches!(key, keyboard::Key::Named(keyboard::key::Named::Tab)))
                    // Only Ctrl+Alt+S is ours. AltGr arrives as Ctrl+Alt on Windows, so any
                    // wider match would swallow characters like @ { [ € on non-US layouts.
                    || (modifiers.command()
                        && modifiers.alt()
                        && matches!(key.as_ref(), keyboard::Key::Character("s" | "S")))
                    || (modifiers.alt()
                        && !modifiers.control()
                        && !modifiers.logo()
                        && (is_digit_phys
                            || (!cfg!(target_os = "macos")
                                && matches!(
                                    key,
                                    keyboard::Key::Named(
                                        keyboard::key::Named::ArrowLeft
                                            | keyboard::key::Named::ArrowRight
                                    )
                                ))))
                    || (modifiers.command()
                        && !modifiers.alt()
                        && (is_digit_phys
                            || matches!(
                                key.as_ref(),
                                keyboard::Key::Character(
                                    "t" | "T" | "w" | "W" | "l" | "L" | "b" | "B" | "h" | "H"
                                        | "j" | "J" | "d" | "D" | "r" | "R" | "f" | "F" | "q"
                                        | "Q" | "k" | "K" | "=" | "+" | "-" | "_" | "0" | ","
                                )
                            )
                            || (cfg!(target_os = "macos")
                                && matches!(key.as_ref(), keyboard::Key::Character("[" | "]")))));
                // Plain typing (no Ctrl/Alt/Cmd, which carry copy, paste and other shortcuts
                // that the window handles) goes straight to the page.
                let direct = (!is_browser_shortcut
                    && !modifiers.control()
                    && !modifiers.alt()
                    && !modifiers.logo())
                .then_some(self.direct_input.as_ref())
                .flatten();
                if let Some(di) = direct {
                    captured = true;
                    let (vk, ch) = iced_key_to_vk(key);
                    if vk != 0 {
                        let native = native_key_code(physical_key);
                        PRESSED_NATIVE.with(|t| {
                            let mut table = t.get();
                            table[(vk & 0xFF) as usize] = native;
                            t.set(table);
                        });
                        PRESSED_DIRECT.with(|t| {
                            let mut table = t.get();
                            table[(vk & 0xFF) as usize] = true;
                            t.set(table);
                        });
                        di.send_key_event(0, vk, ch, native, self.cef_modifiers);
                    }
                    if let Some(txt) = text {
                        for c in txt.chars() {
                            if !c.is_control() || c == '\r' || c == '\t' {
                                di.send_key_event(2, c as i32, c as u16, 0, self.cef_modifiers);
                            }
                        }
                    }
                    // Draw the page's answer as soon as it paints, the same fast path the
                    // mouse wheel uses, instead of waiting for the next UI tick.
                    let now = std::time::Instant::now();
                    state.pacer.boost_interactive(now, 300);
                    crate::engine::extend_fast_draw_until(260);
                    request_redraw = true;
                } else if !is_browser_shortcut {
                    captured = true;
                    let (vk, ch) = iced_key_to_vk(key);
                    if vk != 0 {
                        PRESSED_DIRECT.with(|t| {
                            let mut table = t.get();
                            table[(vk & 0xFF) as usize] = false;
                            t.set(table);
                        });
                        pending.push(ViewportInput::KeyEvent {
                            kind: 0,
                            vk,
                            ch,
                            native: {
                                let native = native_key_code(physical_key);
                                PRESSED_NATIVE.with(|t| {
                                    let mut table = t.get();
                                    table[(vk & 0xFF) as usize] = native;
                                    t.set(table);
                                });
                                native
                            },
                        });
                    }
                    if let Some(txt) = text {
                        for c in txt.chars() {
                            if !c.is_control() || c == '\r' || c == '\t' {
                                pending.push(ViewportInput::KeyEvent {
                                    kind: 2,
                                    vk: c as i32,
                                    ch: c as u16,
                                    native: 0,
                                });
                            }
                        }
                    }
                }
                }
            }
            Event::Keyboard(keyboard::Event::KeyReleased { key, .. }) if self.focused => {
                let (vk, ch) = iced_key_to_vk(key);
                let was_direct = vk != 0
                    && PRESSED_DIRECT.with(|t| {
                        let mut table = t.get();
                        let d = table[(vk & 0xFF) as usize];
                        table[(vk & 0xFF) as usize] = false;
                        t.set(table);
                        d
                    });
                if let (true, Some(di)) = (was_direct, self.direct_input.as_ref()) {
                    captured = true;
                    di.send_key_event(
                        1,
                        vk,
                        ch,
                        PRESSED_NATIVE.with(|t| t.get()[(vk & 0xFF) as usize]),
                        self.cef_modifiers,
                    );
                    request_redraw = true;
                } else if vk != 0 {
                    captured = true;
                    pending.push(ViewportInput::KeyEvent {
                        kind: 1,
                        vk,
                        ch,
                        native: PRESSED_NATIVE.with(|t| t.get()[(vk & 0xFF) as usize]),
                    });
                }
            }
            _ => {}
        }

        if pending.is_empty() {
            if request_redraw {
                let act = Action::request_redraw();
                Some(if captured { act.and_capture() } else { act })
            } else if let Some(at) = request_redraw_at {
                let act = Action::request_redraw_at(at);
                Some(if captured { act.and_capture() } else { act })
            } else if captured {
                Some(Action::capture())
            } else {
                None
            }
        } else {
            let input = if pending.len() == 1 {
                pending.pop().unwrap()
            } else {
                ViewportInput::Batch(pending)
            };
            let action = Action::publish((self.on_input)(input));
            Some(if captured {
                action.and_capture()
            } else {
                action
            })
        }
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
            crate::engine::current_web_cursor()
        } else {
            mouse::Interaction::None
        }
    }
}

fn accel_wgpu_format(accel: &AcceleratedFrame, srgb: bool) -> wgpu::TextureFormat {
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    {
        match accel.format {
            cef::sys::cef_color_type_t::CEF_COLOR_TYPE_RGBA_8888 => {
                if srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                }
            }
            _ => {
                if srgb {
                    wgpu::TextureFormat::Bgra8UnormSrgb
                } else {
                    wgpu::TextureFormat::Bgra8Unorm
                }
            }
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = accel;
        if srgb {
            wgpu::TextureFormat::Bgra8UnormSrgb
        } else {
            wgpu::TextureFormat::Bgra8Unorm
        }
    }
}

#[cfg(target_os = "linux")]
fn import_zero_copy_texture(
    device: &wgpu::Device,
    accel: AcceleratedFrame,
    wgpu_format: wgpu::TextureFormat,
) -> Result<wgpu::Texture, String> {
    use ash::vk;
    use std::os::fd::{AsRawFd, IntoRawFd};
    use wgpu::hal::api::Vulkan;

    if accel.planes.is_empty() || accel.width == 0 || accel.height == 0 {
        return Err("Empty DMA-BUF planes or zero dimensions".into());
    }

    let vk_format = match wgpu_format {
        wgpu::TextureFormat::Bgra8UnormSrgb => vk::Format::B8G8R8A8_SRGB,
        wgpu::TextureFormat::Bgra8Unorm => vk::Format::B8G8R8A8_UNORM,
        wgpu::TextureFormat::Rgba8UnormSrgb => vk::Format::R8G8B8A8_SRGB,
        wgpu::TextureFormat::Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
        other => return Err(format!("Unsupported zero-copy texture format: {other:?}")),
    };

    let size = wgpu::Extent3d {
        width: accel.width,
        height: accel.height,
        depth_or_array_layers: 1,
    };

    struct VkImportGuard {
        device: ash::Device,
        image: vk::Image,
        memory: vk::DeviceMemory,
    }
    impl Drop for VkImportGuard {
        fn drop(&mut self) {
            unsafe {
                if self.image != vk::Image::null() {
                    self.device.destroy_image(self.image, None);
                }
                if self.memory != vk::DeviceMemory::null() {
                    self.device.free_memory(self.memory, None);
                }
            }
        }
    }

    let hal_texture = unsafe {
        let Some(hal_device) = device.as_hal::<Vulkan>() else {
            return Err("Active wgpu backend is not Vulkan".into());
        };
        let exts = hal_device.enabled_device_extensions();
        if !exts.contains(&ash::khr::external_memory_fd::NAME)
            || !exts.contains(&ash::ext::external_memory_dma_buf::NAME)
        {
            return Err(
                "Vulkan device missing VK_KHR_external_memory_fd / VK_EXT_external_memory_dma_buf"
                    .into(),
            );
        }
        let has_drm_mod = exts.contains(&ash::ext::image_drm_format_modifier::NAME);

        let raw_device = hal_device.raw_device().clone();
        let raw_instance = hal_device.shared_instance().raw_instance();
        let phys_device = hal_device.raw_physical_device();

        const DRM_FORMAT_MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;
        let use_explicit_mod = has_drm_mod && accel.modifier != DRM_FORMAT_MOD_INVALID;

        let plane_layouts: Vec<vk::SubresourceLayout> = accel
            .planes
            .iter()
            .map(|p| vk::SubresourceLayout {
                offset: p.offset,
                row_pitch: u64::from(p.stride),
                ..Default::default()
            })
            .collect();

        let mut external_memory = vk::ExternalMemoryImageCreateInfo::default()
            .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
        let mut modifier_info = vk::ImageDrmFormatModifierExplicitCreateInfoEXT::default()
            .drm_format_modifier(accel.modifier)
            .plane_layouts(&plane_layouts);

        let image = if use_explicit_mod {
            let image_info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk_format)
                .extent(vk::Extent3D {
                    width: accel.width,
                    height: accel.height,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
                .usage(vk::ImageUsageFlags::SAMPLED)
                .sharing_mode(vk::SharingMode::EXCLUSIVE)
                .push_next(&mut modifier_info)
                .push_next(&mut external_memory);
            raw_device
                .create_image(&image_info, None)
                .map_err(|e| format!("vkCreateImage (DRM modifier 0x{:x}) failed: {e:?}", accel.modifier))?
        } else {
            let tiling = if accel.modifier == 0 {
                vk::ImageTiling::LINEAR
            } else {
                vk::ImageTiling::OPTIMAL
            };
            let image_info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk_format)
                .extent(vk::Extent3D {
                    width: accel.width,
                    height: accel.height,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(tiling)
                .usage(vk::ImageUsageFlags::SAMPLED)
                .sharing_mode(vk::SharingMode::EXCLUSIVE)
                .push_next(&mut external_memory);
            raw_device
                .create_image(&image_info, None)
                .map_err(|e| format!("vkCreateImage ({tiling:?}) failed: {e:?}"))?
        };

        static LOGGED_IMPORT_INFO: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        if !LOGGED_IMPORT_INFO.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let gpu_props = raw_instance.get_physical_device_properties(phys_device);
            let gpu_name = std::ffi::CStr::from_ptr(gpu_props.device_name.as_ptr())
                .to_string_lossy()
                .into_owned();
            eprintln!(
                "[ixo][gpu] True Zero-Copy DMA-BUF direct bind: GPU='{gpu_name}', drm_mod_ext={has_drm_mod}, modifier=0x{:x}, planes={}, stride={}, {}x{}, format={:?}",
                accel.modifier,
                accel.planes.len(),
                accel.planes[0].stride,
                accel.width,
                accel.height,
                wgpu_format
            );
        }

        let mut guard = VkImportGuard {
            device: raw_device.clone(),
            image,
            memory: vk::DeviceMemory::null(),
        };

        let reqs = raw_device.get_image_memory_requirements(image);
        let ext_fd_fn = ash::khr::external_memory_fd::Device::new(raw_instance, &raw_device);
        let mut fd_props = vk::MemoryFdPropertiesKHR::default();
        let primary_fd = accel.planes[0].fd.as_raw_fd();
        ext_fd_fn
            .get_memory_fd_properties(
                vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT,
                primary_fd,
                &mut fd_props,
            )
            .map_err(|e| format!("vkGetMemoryFdPropertiesKHR failed: {e:?}"))?;

        let mem_props = raw_instance.get_physical_device_memory_properties(phys_device);
        let type_bits = reqs.memory_type_bits & fd_props.memory_type_bits;
        let memory_type_index = (0..mem_props.memory_type_count)
            .find(|i| (type_bits & (1u32 << i)) != 0)
            .ok_or_else(|| "No compatible Vulkan memory type for DMA-BUF".to_string())?;

        // Duplicate fd for Vulkan ownership transfer (Vulkan consumes fd on successful allocate_memory)
        let import_fd_owned = accel.planes[0]
            .fd
            .try_clone()
            .map_err(|e| format!("Failed to clone DMA-BUF fd: {e}"))?;
        let mut import_fd = vk::ImportMemoryFdInfoKHR::default()
            .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT)
            .fd(import_fd_owned.as_raw_fd());
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
        let alloc_info = vk::MemoryAllocateInfo::default()
            .allocation_size(reqs.size)
            .memory_type_index(memory_type_index)
            .push_next(&mut import_fd)
            .push_next(&mut dedicated);

        guard.memory = raw_device
            .allocate_memory(&alloc_info, None)
            .map_err(|e| format!("vkAllocateMemory (DMA-BUF) failed: {e:?}"))?;
        let _ = import_fd_owned.into_raw_fd();

        raw_device
            .bind_image_memory(image, guard.memory, 0)
            .map_err(|e| format!("vkBindImageMemory (DMA-BUF) failed: {e:?}"))?;

        let owned_image = guard.image;
        let owned_memory = guard.memory;
        guard.image = vk::Image::null();
        guard.memory = vk::DeviceMemory::null();

        let drop_device = raw_device.clone();
        hal_device.texture_from_raw(
            owned_image,
            &wgpu::hal::TextureDescriptor {
                label: Some("ixo_cef_dmabuf_direct"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu_format,
                usage: wgpu::wgt::TextureUses::RESOURCE,
                memory_flags: wgpu::hal::MemoryFlags::empty(),
                view_formats: vec![],
            },
            Some(Box::new(move || {
                drop_device.destroy_image(owned_image, None);
                drop_device.free_memory(owned_memory, None);
            })),
        )
    };

    let tex = unsafe {
        device.create_texture_from_hal::<Vulkan>(
            hal_texture,
            &wgpu::TextureDescriptor {
                label: Some("ixo_cef_dmabuf_direct"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu_format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        )
    };

    Ok(tex)
}

#[cfg(target_os = "windows")]
fn import_zero_copy_texture(
    device: &wgpu::Device,
    accel: AcceleratedFrame,
    wgpu_format: wgpu::TextureFormat,
) -> Result<wgpu::Texture, String> {
    use wgpu::hal::api::Dx12;
    use windows_dx12::Win32::Foundation::HANDLE;
    use windows_dx12::Win32::Graphics::Direct3D12::ID3D12Resource;

    if accel.handle == 0 || accel.width == 0 || accel.height == 0 {
        return Err("Null Windows shared texture handle or zero dimensions".into());
    }

    let size = wgpu::Extent3d {
        width: accel.width,
        height: accel.height,
        depth_or_array_layers: 1,
    };

    let hal_texture = unsafe {
        let Some(hal_device) = device.as_hal::<Dx12>() else {
            return Err("Active wgpu backend is not DX12".into());
        };
        let mut resource: Option<ID3D12Resource> = None;
        hal_device
            .raw_device()
            .OpenSharedHandle(HANDLE(accel.handle as *mut std::ffi::c_void), &mut resource)
            .map_err(|e| format!("ID3D12Device::OpenSharedHandle failed: {e}"))?;
        let resource =
            resource.ok_or_else(|| "OpenSharedHandle returned null ID3D12Resource".to_string())?;
        <Dx12 as wgpu::hal::Api>::Device::texture_from_raw(
            resource,
            wgpu_format,
            wgpu::TextureDimension::D2,
            size,
            1,
            1,
        )
    };

    let tex = unsafe {
        device.create_texture_from_hal::<Dx12>(
            hal_texture,
            &wgpu::TextureDescriptor {
                label: Some("ixo_cef_dxgi_direct"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu_format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        )
    };

    static LOGGED_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED_OK.swap(true, std::sync::atomic::Ordering::Relaxed) {
        eprintln!(
            "[ixo][gpu] True Zero-Copy DXGI direct bind (Windows DX12, {}x{}, format={:?})",
            accel.width, accel.height, wgpu_format
        );
    }
    Ok(tex)
}

#[cfg(target_os = "macos")]
fn import_zero_copy_texture(
    device: &wgpu::Device,
    accel: AcceleratedFrame,
    wgpu_format: wgpu::TextureFormat,
) -> Result<wgpu::Texture, String> {
    use metal::foreign_types::ForeignType;
    use metal::{MTLPixelFormat, MTLStorageMode, MTLTextureType, MTLTextureUsage, TextureDescriptor};
    use objc::runtime::Object;
    use objc::{msg_send, sel, sel_impl};
    use wgpu::hal::api::Metal;

    if accel.io_surface == 0 || accel.width == 0 || accel.height == 0 {
        return Err("Null macOS IOSurface handle or zero dimensions".into());
    }

    let pixel_format = match wgpu_format {
        wgpu::TextureFormat::Bgra8UnormSrgb => MTLPixelFormat::BGRA8Unorm_sRGB,
        wgpu::TextureFormat::Bgra8Unorm => MTLPixelFormat::BGRA8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb => MTLPixelFormat::RGBA8Unorm_sRGB,
        wgpu::TextureFormat::Rgba8Unorm => MTLPixelFormat::RGBA8Unorm,
        other => return Err(format!("Unsupported macOS zero-copy format: {other:?}")),
    };

    let size = wgpu::Extent3d {
        width: accel.width,
        height: accel.height,
        depth_or_array_layers: 1,
    };

    let hal_texture = unsafe {
        let Some(hal_device) = device.as_hal::<Metal>() else {
            return Err("Active wgpu backend is not Metal".into());
        };
        let mtl_desc = TextureDescriptor::new();
        mtl_desc.set_texture_type(MTLTextureType::D2);
        mtl_desc.set_pixel_format(pixel_format);
        mtl_desc.set_width(u64::from(accel.width));
        mtl_desc.set_height(u64::from(accel.height));
        mtl_desc.set_mipmap_level_count(1);
        mtl_desc.set_array_length(1);
        mtl_desc.set_sample_count(1);
        mtl_desc.set_usage(MTLTextureUsage::ShaderRead);
        mtl_desc.set_storage_mode(MTLStorageMode::Managed);

        let raw_dev_ptr = hal_device.raw_device().lock().as_ptr() as *mut Object;
        let desc_ptr = mtl_desc.as_ptr() as *mut Object;
        let iosurf_ptr = accel.io_surface as *mut std::ffi::c_void;
        #[allow(unexpected_cfgs)]
        let raw_tex_ptr: *mut metal::MTLTexture = msg_send![
            raw_dev_ptr,
            newTextureWithDescriptor:desc_ptr
            iosurface:iosurf_ptr
            plane:0usize
        ];
        if raw_tex_ptr.is_null() {
            return Err("MTLDevice::newTextureWithDescriptor:iosurface:plane: returned null".into());
        }
        let mtl_tex = metal::Texture::from_ptr(raw_tex_ptr);
        <Metal as wgpu::hal::Api>::Device::texture_from_raw(
            mtl_tex,
            wgpu_format,
            MTLTextureType::D2,
            1,
            1,
            wgpu::hal::CopyExtent {
                width: accel.width,
                height: accel.height,
                depth: 1,
            },
        )
    };

    let tex = unsafe {
        device.create_texture_from_hal::<Metal>(
            hal_texture,
            &wgpu::TextureDescriptor {
                label: Some("ixo_cef_iosurface_direct"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu_format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        )
    };

    static LOGGED_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED_OK.swap(true, std::sync::atomic::Ordering::Relaxed) {
        eprintln!(
            "[ixo][gpu] True Zero-Copy IOSurface direct bind (macOS Metal, {}x{}, format={:?})",
            accel.width, accel.height, wgpu_format
        );
    }
    Ok(tex)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn import_zero_copy_texture(
    _device: &wgpu::Device,
    _accel: AcceleratedFrame,
    _wgpu_format: wgpu::TextureFormat,
) -> Result<wgpu::Texture, String> {
    Err("Zero-copy GPU import not implemented on this platform".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smooth_scroll_conserves_exact_distance_at_144hz_and_60hz() {
        for dt in [1.0 / 144.0, 1.0 / 60.0] {
            let mut rem = -WHEEL_NOTCH_PX;
            let mut frac: f32 = 0.0;
            let mut total = 0i32;
            let mut steps = 0usize;
            while rem != 0.0 || frac.abs() >= 0.5 {
                let d = advance_smooth_axis(&mut rem, &mut frac, dt);
                assert!(d <= 0, "scroll must remain monotonic");
                total += d;
                steps += 1;
                assert!(steps < 200, "smooth scroll must settle cleanly");
            }
            assert_eq!(total, -(WHEEL_NOTCH_PX as i32));
        }
    }

    #[test]
    fn test_linux_trackpad_scroll_scales_and_preserves_angle() {
        // Gentle reading scroll gets the precise ~4.8x Wayland baseline.
        let (sx, sy) = scale_trackpad_pixels_for_os(0.0, -2.0, true);
        assert!((sx).abs() < 1e-5);
        assert!((sy - (-9.6)).abs() < 1e-4);

        // Fast flick accelerates smoothly up to 8.6x for long pages.
        let (_, fast_y) = scale_trackpad_pixels_for_os(0.0, -30.0, true);
        assert!((fast_y - (-258.0)).abs() < 1e-3);

        // Diagonal scroll preserves exact aspect ratio / angle.
        let (dx, dy) = scale_trackpad_pixels_for_os(6.0, -12.0, true);
        assert!(((dy / dx) - (-2.0)).abs() < 1e-4);

        // Non-Linux platforms keep native 1:1 calibrated pixel deltas.
        assert_eq!(scale_trackpad_pixels_for_os(3.5, -14.0, false), (3.5, -14.0));
    }

    #[test]
    fn test_native_scroll_delta_boosts_wayland_pixels_and_lines() {
        match scale_native_scroll_delta_for_os(
            mouse::ScrollDelta::Pixels { x: 0.0, y: -2.0 },
            true,
            1.0,
        ) {
            mouse::ScrollDelta::Pixels { x, y } => {
                assert!(x.abs() < 1e-5);
                assert!((y - (-9.6)).abs() < 1e-4);
            }
            _ => panic!("expected Pixels delta"),
        }

        match scale_native_scroll_delta_for_os(
            mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
            true,
            1.5,
        ) {
            mouse::ScrollDelta::Lines { x, y } => {
                assert!(x.abs() < 1e-5);
                assert!((y - (-1.5)).abs() < 1e-5);
            }
            _ => panic!("expected Lines delta"),
        }
    }

    #[test]
    fn test_scroll_speed_scaling_and_clamping() {
        // 1.0x matches the exact baseline for both trackpad and wheel notches.
        assert_eq!(
            scale_trackpad_pixels_with_speed(0.0, -2.0, true, 1.0),
            scale_trackpad_pixels_for_os(0.0, -2.0, true)
        );
        assert!((wheel_notch_px_with_speed(1.0) - WHEEL_NOTCH_PX).abs() < 1e-5);

        // 0.5x halves and 2.0x doubles both Linux smoothstep curve and wheel notches.
        let (_, base_y) = scale_trackpad_pixels_for_os(0.0, -30.0, true);
        let (_, half_y) = scale_trackpad_pixels_with_speed(0.0, -30.0, true, 0.5);
        let (_, double_y) = scale_trackpad_pixels_with_speed(0.0, -30.0, true, 2.0);
        assert!((half_y - base_y * 0.5).abs() < 1e-3);
        assert!((double_y - base_y * 2.0).abs() < 1e-3);

        assert!((wheel_notch_px_with_speed(0.5) - WHEEL_NOTCH_PX * 0.5).abs() < 1e-4);
        assert!((wheel_notch_px_with_speed(2.0) - WHEEL_NOTCH_PX * 2.0).abs() < 1e-4);

        // Non-Linux trackpad scaling also multiplies by scroll_speed.
        assert_eq!(
            scale_trackpad_pixels_with_speed(4.0, -10.0, false, 1.5),
            (6.0, -15.0)
        );

        // Out-of-range and non-finite speeds are clamped cleanly.
        assert!((wheel_notch_px_with_speed(0.1) - WHEEL_NOTCH_PX * 0.5).abs() < 1e-4);
        assert!((wheel_notch_px_with_speed(5.0) - WHEEL_NOTCH_PX * 2.0).abs() < 1e-4);
        assert!((wheel_notch_px_with_speed(f32::NAN) - WHEEL_NOTCH_PX).abs() < 1e-4);

        // Atomic getter/setter clamps and stores values live.
        set_scroll_speed(1.6);
        assert!((scroll_speed() - 1.6).abs() < 1e-6);
        set_scroll_speed(0.05);
        assert_eq!(scroll_speed(), 0.5);
        set_scroll_speed(9.0);
        assert_eq!(scroll_speed(), 2.0);
        set_scroll_speed(1.0);
        assert_eq!(scroll_speed(), 1.0);
    }

    #[test]
    fn test_frame_pacer_60fps_video_paces_instead_of_144hz() {
        let mut pacer = FramePacer::default();
        let t0 = std::time::Instant::now();
        let ms = |n: u64| t0 + std::time::Duration::from_micros(n);

        // Initial frame from idle establishes baseline
        let (pace, suppress) = pacer.on_redraw(ms(0), 1);
        assert_eq!(pace, RedrawPace::None);
        assert_eq!(suppress, None);

        // Sustained 60fps video with realistic jitter (14ms..19ms around 16.67ms)
        let intervals_us = [
            16_667, 14_500, 18_800, 16_667, 15_000, 18_300, 16_667, 16_667,
        ];
        let mut t = 0u64;
        for (i, dt) in intervals_us.iter().enumerate() {
            t += *dt;
            let (pace, suppress) = pacer.on_redraw(ms(t), (i + 2) as u64);
            match pace {
                RedrawPace::At(next_at) => {
                    let wait_ms = next_at.duration_since(ms(t)).as_secs_f32() * 1000.0;
                    assert!(
                        (11.0..=18.0).contains(&wait_ms),
                        "60fps video should pace around ~15ms, got {wait_ms:.2}ms"
                    );
                }
                other => panic!("60fps video must not force 144Hz NextFrame, got {other:?}"),
            }
            assert_eq!(
                suppress,
                Some(FramePacer::PACED_SUPPRESS_MS),
                "60fps video must suppress frame_ready_stream view() rebuilds"
            );
        }
    }

    #[test]
    fn test_frame_pacer_24fps_and_30fps_video_suppress_view_rebuilds() {
        for (label, intervals_us, min_wait_ms, max_wait_ms) in [
            ("30fps", vec![33_333u64; 6], 28.0_f32, 35.0_f32),
            ("24fps", vec![41_667u64; 6], 36.0_f32, 44.0_f32),
            (
                "24fps_pulldown",
                vec![33_333, 50_000, 33_333, 50_000, 33_333, 50_000],
                30.0,
                46.0,
            ),
        ] {
            let mut pacer = FramePacer::default();
            let t0 = std::time::Instant::now();
            let ms = |u: u64| t0 + std::time::Duration::from_micros(u);

            let _ = pacer.on_redraw(ms(0), 1);
            let mut t = 0u64;
            for (i, dt) in intervals_us.iter().enumerate() {
                t += *dt;
                let (pace, suppress) = pacer.on_redraw(ms(t), (i + 2) as u64);
                assert_eq!(
                    suppress,
                    Some(FramePacer::PACED_SUPPRESS_MS),
                    "{label} must keep FAST_DRAW active so view() is not rebuilt every frame"
                );
                match pace {
                    RedrawPace::At(next_at) => {
                        let wait_ms = next_at.duration_since(ms(t)).as_secs_f32() * 1000.0;
                        assert!(
                            (min_wait_ms..=max_wait_ms).contains(&wait_ms),
                            "{label} wait_ms={wait_ms:.2} outside [{min_wait_ms}, {max_wait_ms}]"
                        );
                    }
                    other => panic!("{label} expected RedrawPace::At, got {other:?}"),
                }
            }
        }
    }

    #[test]
    fn test_frame_pacer_interactive_scroll_and_high_fps_animation_use_next_frame() {
        let mut pacer = FramePacer::default();
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);

        // Interactive 144Hz scroll immediately forces NextFrame
        pacer.boost_interactive(at(0), 240);
        let (pace, _) = pacer.on_redraw(at(7), 1);
        assert_eq!(pace, RedrawPace::NextFrame);

        // Sustained 144Hz animation (7ms frames) promotes to NextFrame after streak
        let mut gen = 1u64;
        for step in 1..=5 {
            gen += 1;
            let _ = pacer.on_redraw(at(250 + step * 7), gen);
        }
        gen += 1;
        let (pace, suppress) = pacer.on_redraw(at(250 + 6 * 7), gen);
        assert_eq!(pace, RedrawPace::NextFrame);
        assert_eq!(suppress, Some(FramePacer::FAST_SUPPRESS_MS));

        // Dropping back to 30fps video settles out of NextFrame into paced At(...)
        let mut t = 250 + 6 * 7;
        for _ in 0..10 {
            t += 33;
            gen += 1;
            let _ = pacer.on_redraw(at(t), gen);
        }
        t += 33;
        gen += 1;
        let (pace, suppress) = pacer.on_redraw(at(t), gen);
        assert!(matches!(pace, RedrawPace::At(_)));
        assert_eq!(suppress, Some(FramePacer::PACED_SUPPRESS_MS));
    }

    #[test]
    fn test_frame_pacer_pauses_cleanly_to_idle() {
        let mut pacer = FramePacer::default();
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);

        let _ = pacer.on_redraw(at(0), 1);
        let (pace, suppress) = pacer.on_redraw(at(33), 2);
        assert!(matches!(pace, RedrawPace::At(_)));
        assert_eq!(suppress, Some(FramePacer::PACED_SUPPRESS_MS));
        assert!(FramePacer::PACED_TAIL_MS > FramePacer::PACED_SUPPRESS_MS);

        // Early miss uses short 6ms retry, then 12ms, then backs off and stops at paced_until
        let (miss1, _) = pacer.on_redraw(at(65), 2);
        match miss1 {
            RedrawPace::At(next) => {
                assert_eq!(next.duration_since(at(65)).as_millis(), 6);
            }
            other => panic!("expected 6ms retry on first miss, got {other:?}"),
        }
        let (miss2, _) = pacer.on_redraw(at(71), 2);
        match miss2 {
            RedrawPace::At(next) => {
                assert_eq!(next.duration_since(at(71)).as_millis(), 12);
            }
            other => panic!("expected 12ms retry on second miss, got {other:?}"),
        }

        // After PACED_TAIL_MS (260ms after last frame at t=33ms => t=293ms), returns None
        let (idle, suppress_idle) = pacer.on_redraw(at(300), 2);
        assert_eq!(idle, RedrawPace::None);
        assert_eq!(suppress_idle, None);
    }

    #[test]
    fn test_drain_gpu_evictions_removes_scheduled_tabs() {
        let active_id = crate::tab::allocate_global_tab_id();
        let closed_id = crate::tab::allocate_global_tab_id();
        let minimized_id = crate::tab::allocate_global_tab_id();

        let mut tabs: HashMap<u64, &'static str> = HashMap::new();
        tabs.insert(active_id, "active");
        tabs.insert(closed_id, "closed");
        tabs.insert(minimized_id, "minimized");

        evict_gpu_tab(closed_id);
        evict_gpu_tab(minimized_id);
        evict_gpu_tab(closed_id); // duplicate should be deduplicated cleanly
        drain_gpu_evictions(&mut tabs);

        assert!(tabs.contains_key(&active_id));
        assert!(!tabs.contains_key(&closed_id));
        assert!(!tabs.contains_key(&minimized_id));
    }

    #[test]
    fn test_gpu_texture_lru_cap_scales_with_open_window_count() {
        assert_eq!(gpu_texture_lru_cap_for(0), 3);
        assert_eq!(gpu_texture_lru_cap_for(1), 3);
        assert_eq!(gpu_texture_lru_cap_for(2), 6);
        assert_eq!(gpu_texture_lru_cap_for(4), 12);
        assert_eq!(gpu_texture_lru_cap_for(10), 24);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn test_dmabuf_ring_cap_is_four() {
        assert_eq!(DMABUF_RING_MAX_SLOTS, 4);
    }

    #[test]
    fn test_compressed_wallpaper_jpegs_decode_at_1080p() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in ["assets/ixo_bg1.jpg", "assets/ixo_bg2.jpg"] {
            let path = root.join(name);
            let bytes = std::fs::read(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
            let img = ::image::load_from_memory(&bytes)
                .unwrap_or_else(|e| panic!("failed to decode {}: {e}", path.display()));
            assert_eq!((img.width(), img.height()), (1920, 1080), "{name} dimensions");
        }
    }

    #[test]
    fn test_popup_physical_rect_scales_and_clamps() {
        let clip = Rectangle {
            x: 100,
            y: 50,
            width: 1000,
            height: 800,
        };
        let popup = PopupRect {
            x: 20,
            y: 40,
            width: 200,
            height: 150,
        };
        // 2x HiDPI scale: logical 500x400 -> physical 1000x800
        let got = compute_popup_physical_rect(&clip, (500.0, 400.0), popup);
        assert_eq!(got, Some((140.0, 130.0, 400.0, 300.0)));

        // Zero-sized popup is ignored cleanly
        let empty = PopupRect {
            x: 10,
            y: 10,
            width: 0,
            height: 100,
        };
        assert_eq!(compute_popup_physical_rect(&clip, (500.0, 400.0), empty), None);
    }

    #[test]
    fn test_fullscreen_hover_suppression_window_and_clear() {
        clear_hover_suppression();
        assert!(!is_hover_suppressed());
        suppress_hover_briefly(500);
        assert!(is_hover_suppressed());
        clear_hover_suppression();
        assert!(!is_hover_suppressed());
    }
}
