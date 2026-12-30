//! Interfaccia utente `egui 0.36.2` integrata su `wgpu 30` (`EguiPlugin`, `EguiContexts`,
//! `EguiPrimaryContextPass`, texture utente e ponte input `winit -> egui`).

use crate::asset::{AssetId, Handle, IntoAssetId};
use crate::ecs::{
    App, Component, First, Last, Plugin, Resource, ScheduleLabel, SystemChangeTick, SystemParam,
    UnsafeWorldCell, With, World,
};
use crate::image::Image;
use crate::input::mouse::MouseScrollUnit;
use crate::input::{KeyCode, MouseButton};
use crate::time::{Real, Time};
use crate::window::{PrimaryWindow, Window};
pub use egui;
use glam::Vec2;
use hashbrown::HashMap;
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EguiPrimaryContextPass;
impl ScheduleLabel for EguiPrimaryContextPass {}

#[derive(Clone, Copy, Debug, Default)]
pub struct PrimaryEguiContext;
impl Component for PrimaryEguiContext {}

#[derive(Clone, Copy, Debug, Default)]
pub struct EguiCameraView;
impl Component for EguiCameraView {}

#[derive(Clone, Debug)]
pub enum EguiTextureHandle {
    Strong(Handle<Image>),
    Weak(AssetId<Image>),
}

impl EguiTextureHandle {
    pub fn asset_id(&self) -> AssetId<Image> {
        match self {
            Self::Strong(h) => h.id(),
            Self::Weak(id) => *id,
        }
    }
}

#[derive(Default)]
pub struct EguiStateResource {
    pub ctx: egui::Context,
    pub pending_events: Vec<egui::Event>,
    pub modifiers: egui::Modifiers,
    pub user_textures: HashMap<AssetId<Image>, egui::TextureId>,
    pub reverse_user_textures: HashMap<u64, AssetId<Image>>,
    next_user_tex_id: u64,
    in_frame: bool,
    pub last_output: Option<egui::FullOutput>,
    pub pixels_per_point: f32,
    pub screen_size_px: [u32; 2],
}

impl Resource for EguiStateResource {}

impl Drop for EguiStateResource {
    fn drop(&mut self) {
        if let Some(ref mut out) = self.last_output {
            out.textures_delta.clear();
        }
    }
}

impl EguiStateResource {
    pub fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            pending_events: Vec::new(),
            modifiers: egui::Modifiers::NONE,
            user_textures: HashMap::new(),
            reverse_user_textures: HashMap::new(),
            next_user_tex_id: 1,
            in_frame: false,
            last_output: None,
            pixels_per_point: 1.0,
            screen_size_px: [1280, 720],
        }
    }

    pub fn register_image(&mut self, id: AssetId<Image>) -> egui::TextureId {
        if let Some(&tid) = self.user_textures.get(&id) {
            return tid;
        }
        let num = self.next_user_tex_id;
        self.next_user_tex_id += 1;
        let tid = egui::TextureId::User(num);
        self.user_textures.insert(id, tid);
        self.reverse_user_textures.insert(num, id);
        tid
    }
}

pub struct EguiContexts<'w, 's> {
    state: &'w mut EguiStateResource,
    _marker: std::marker::PhantomData<&'s ()>,
}

impl<'w, 's> SystemParam for EguiContexts<'w, 's> {
    type State = ();
    type Item<'world, 'state> = EguiContexts<'world, 'state>;

    fn init_state(world: &mut World) {
        if !world.contains_resource::<EguiStateResource>() {
            world.insert_resource(EguiStateResource::new());
        }
    }

    unsafe fn get_param<'world, 'state>(
        _state: &'state mut (),
        world: UnsafeWorldCell<'world>,
        _change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data = unsafe { world.resource_data_mut::<EguiStateResource>() }
            .expect("EguiStateResource initialized");
        let state = data.value.downcast_mut::<EguiStateResource>().unwrap();
        EguiContexts {
            state,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<'w, 's> EguiContexts<'w, 's> {
    #[allow(clippy::result_unit_err)]
    pub fn ctx_mut(&mut self) -> Result<&mut egui::Context, ()> {
        Ok(&mut self.state.ctx)
    }

    pub fn add_image(&mut self, handle: EguiTextureHandle) -> egui::TextureId {
        self.state.register_image(handle.asset_id())
    }

    pub fn image_id(&self, id: impl IntoAssetId<Image>) -> Option<egui::TextureId> {
        self.state.user_textures.get(&id.into_asset_id()).copied()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EguiPlugin;

impl Plugin for EguiPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<EguiStateResource>() {
            app.insert_resource(EguiStateResource::new());
        }
        app.add_systems(First, egui_begin_pass)
            .add_systems(Last, egui_end_pass);
    }
}

fn egui_begin_pass(world: &mut World) {
    let (phys_w, phys_h, sf) = {
        let q = world.query_filtered::<&Window, With<PrimaryWindow>>();
        if let Ok(w) = q.single(world) {
            (w.physical_width(), w.physical_height(), w.scale_factor())
        } else {
            (1280, 720, 1.0)
        }
    };
    let elapsed = world
        .get_resource::<Time<Real>>()
        .map_or(0.0, |t| t.elapsed_secs_f64());

    let Some(mut eg) = world.get_resource_mut::<EguiStateResource>() else {
        return;
    };
    if eg.in_frame {
        let out = eg.ctx.end_pass();
        eg.last_output = Some(out);
        eg.in_frame = false;
    }

    // Rispetta zoom_factor impostato da `ui_style::apply_ui_scale`.
    let zoom = eg.ctx.zoom_factor().max(0.25);
    let ppp = (sf * zoom).max(0.5);
    eg.pixels_per_point = ppp;
    eg.screen_size_px = [phys_w.max(1), phys_h.max(1)];

    let screen_pts = egui::vec2(phys_w as f32 / ppp, phys_h as f32 / ppp);
    let events = std::mem::take(&mut eg.pending_events);
    let mut raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen_pts)),
        time: Some(elapsed),
        events,
        ..Default::default()
    };
    raw.viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(sf);

    eg.ctx.begin_pass(raw);
    eg.in_frame = true;
}

fn egui_end_pass(world: &mut World) {
    let Some(mut eg) = world.get_resource_mut::<EguiStateResource>() else {
        return;
    };
    if eg.in_frame {
        let out = eg.ctx.end_pass();
        for cmd in &out.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = cmd
                && let Ok(mut cb) = arboard::Clipboard::new()
            {
                let _ = cb.set_text(text.clone());
            }
        }
        eg.last_output = Some(out);
        eg.in_frame = false;
    }
}

// --- Traduzione eventi winit -> egui ---

fn to_egui_modifiers(m: winit::keyboard::ModifiersState) -> egui::Modifiers {
    egui::Modifiers {
        alt: m.alt_key(),
        ctrl: m.control_key(),
        shift: m.shift_key(),
        mac_cmd: cfg!(target_os = "macos") && m.super_key(),
        command: if cfg!(target_os = "macos") {
            m.super_key()
        } else {
            m.control_key()
        },
    }
}

pub(crate) fn feed_egui_modifiers(world: &mut World, m: winit::keyboard::ModifiersState) {
    if let Some(mut eg) = world.get_resource_mut::<EguiStateResource>() {
        eg.modifiers = to_egui_modifiers(m);
    }
}

pub(crate) fn feed_egui_pointer_moved(world: &mut World, logical_window_pos: Vec2) {
    if let Some(mut eg) = world.get_resource_mut::<EguiStateResource>() {
        let zoom = eg.ctx.zoom_factor().max(0.25);
        let pos = egui::pos2(logical_window_pos.x / zoom, logical_window_pos.y / zoom);
        eg.pending_events.push(egui::Event::PointerMoved(pos));
    }
}

pub(crate) fn feed_egui_mouse_button(
    world: &mut World,
    button: MouseButton,
    pressed: bool,
    logical_window_pos: Vec2,
    m: winit::keyboard::ModifiersState,
) {
    let eb = match button {
        MouseButton::Left => egui::PointerButton::Primary,
        MouseButton::Right => egui::PointerButton::Secondary,
        MouseButton::Middle => egui::PointerButton::Middle,
        MouseButton::Back => egui::PointerButton::Extra1,
        MouseButton::Forward => egui::PointerButton::Extra2,
        MouseButton::Other(_) => return,
    };
    if let Some(mut eg) = world.get_resource_mut::<EguiStateResource>() {
        let zoom = eg.ctx.zoom_factor().max(0.25);
        let pos = egui::pos2(logical_window_pos.x / zoom, logical_window_pos.y / zoom);
        eg.pending_events.push(egui::Event::PointerButton {
            pos,
            button: eb,
            pressed,
            modifiers: to_egui_modifiers(m),
        });
    }
}

pub(crate) fn feed_egui_scroll(world: &mut World, unit: MouseScrollUnit, delta: Vec2) {
    if let Some(mut eg) = world.get_resource_mut::<EguiStateResource>() {
        let eu = match unit {
            MouseScrollUnit::Line => egui::MouseWheelUnit::Line,
            MouseScrollUnit::Pixel => egui::MouseWheelUnit::Point,
        };
        let modifiers = eg.modifiers;
        eg.pending_events.push(egui::Event::MouseWheel {
            unit: eu,
            delta: egui::vec2(delta.x, delta.y),
            phase: egui::TouchPhase::Move,
            modifiers,
        });
    }
}

pub(crate) fn feed_egui_keyboard(
    world: &mut World,
    code: KeyCode,
    logical: &winit::keyboard::Key,
    text: Option<&str>,
    pressed: bool,
    repeat: bool,
    m: winit::keyboard::ModifiersState,
) {
    let Some(mut eg) = world.get_resource_mut::<EguiStateResource>() else {
        return;
    };
    let modifiers = to_egui_modifiers(m);

    if pressed && modifiers.command {
        match code {
            KeyCode::KeyC => {
                eg.pending_events.push(egui::Event::Copy);
                return;
            }
            KeyCode::KeyX => {
                eg.pending_events.push(egui::Event::Cut);
                return;
            }
            KeyCode::KeyV => {
                if let Ok(mut cb) = arboard::Clipboard::new()
                    && let Ok(clip) = cb.get_text()
                {
                    eg.pending_events.push(egui::Event::Paste(clip));
                    return;
                }
            }
            _ => {}
        }
    }

    if let Some(ek) = map_keycode_to_egui(code, logical) {
        eg.pending_events.push(egui::Event::Key {
            key: ek,
            physical_key: None,
            pressed,
            repeat,
            modifiers,
        });
    }

    if pressed
        && !modifiers.ctrl
        && !modifiers.command
        && let Some(txt) = text
    {
        let filtered: String = txt
            .chars()
            .filter(|&c| !c.is_control() && c != '\r' && c != '\n' && c != '\t')
            .collect();
        if !filtered.is_empty() {
            eg.pending_events.push(egui::Event::Text(filtered));
        }
    }
}

fn map_keycode_to_egui(code: KeyCode, _logical: &winit::keyboard::Key) -> Option<egui::Key> {
    use egui::Key as EK;
    Some(match code {
        KeyCode::ArrowDown => EK::ArrowDown,
        KeyCode::ArrowLeft => EK::ArrowLeft,
        KeyCode::ArrowRight => EK::ArrowRight,
        KeyCode::ArrowUp => EK::ArrowUp,
        KeyCode::Escape => EK::Escape,
        KeyCode::Tab => EK::Tab,
        KeyCode::Backspace => EK::Backspace,
        KeyCode::Enter | KeyCode::NumpadEnter => EK::Enter,
        KeyCode::Space => EK::Space,
        KeyCode::Insert => EK::Insert,
        KeyCode::Delete => EK::Delete,
        KeyCode::Home => EK::Home,
        KeyCode::End => EK::End,
        KeyCode::PageUp => EK::PageUp,
        KeyCode::PageDown => EK::PageDown,
        KeyCode::Minus | KeyCode::NumpadSubtract => EK::Minus,
        KeyCode::Equal | KeyCode::NumpadAdd => EK::Plus,
        KeyCode::Digit0 | KeyCode::Numpad0 => EK::Num0,
        KeyCode::Digit1 | KeyCode::Numpad1 => EK::Num1,
        KeyCode::Digit2 | KeyCode::Numpad2 => EK::Num2,
        KeyCode::Digit3 | KeyCode::Numpad3 => EK::Num3,
        KeyCode::Digit4 | KeyCode::Numpad4 => EK::Num4,
        KeyCode::Digit5 | KeyCode::Numpad5 => EK::Num5,
        KeyCode::Digit6 | KeyCode::Numpad6 => EK::Num6,
        KeyCode::Digit7 | KeyCode::Numpad7 => EK::Num7,
        KeyCode::Digit8 | KeyCode::Numpad8 => EK::Num8,
        KeyCode::Digit9 | KeyCode::Numpad9 => EK::Num9,
        KeyCode::KeyA => EK::A,
        KeyCode::KeyB => EK::B,
        KeyCode::KeyC => EK::C,
        KeyCode::KeyD => EK::D,
        KeyCode::KeyE => EK::E,
        KeyCode::KeyF => EK::F,
        KeyCode::KeyG => EK::G,
        KeyCode::KeyH => EK::H,
        KeyCode::KeyI => EK::I,
        KeyCode::KeyJ => EK::J,
        KeyCode::KeyK => EK::K,
        KeyCode::KeyL => EK::L,
        KeyCode::KeyM => EK::M,
        KeyCode::KeyN => EK::N,
        KeyCode::KeyO => EK::O,
        KeyCode::KeyP => EK::P,
        KeyCode::KeyQ => EK::Q,
        KeyCode::KeyR => EK::R,
        KeyCode::KeyS => EK::S,
        KeyCode::KeyT => EK::T,
        KeyCode::KeyU => EK::U,
        KeyCode::KeyV => EK::V,
        KeyCode::KeyW => EK::W,
        KeyCode::KeyX => EK::X,
        KeyCode::KeyY => EK::Y,
        KeyCode::KeyZ => EK::Z,
        KeyCode::F1 => EK::F1,
        KeyCode::F2 => EK::F2,
        KeyCode::F3 => EK::F3,
        KeyCode::F4 => EK::F4,
        KeyCode::F5 => EK::F5,
        KeyCode::F6 => EK::F6,
        KeyCode::F7 => EK::F7,
        KeyCode::F8 => EK::F8,
        KeyCode::F9 => EK::F9,
        KeyCode::F10 => EK::F10,
        KeyCode::F11 => EK::F11,
        KeyCode::F12 => EK::F12,
        _ => return None,
    })
}

pub mod input {
    use crate::ecs::Message;
    #[derive(Clone, Debug)]
    pub struct EguiInputEvent;
    impl Message for EguiInputEvent {}
}

pub mod render {
    pub use super::EguiCameraView;
}

// --- Renderer wgpu 30 dedicato per egui 0.36 ---

const EGUI_WGSL: &str = r#"
struct ScreenUniform {
    screen_size_pts: vec2<f32>,
    is_srgb_surface: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> screen: ScreenUniform;
@group(1) @binding(0) var r_tex: texture_2d<f32>;
@group(1) @binding(1) var r_samp: sampler;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: u32,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color_linear: vec4<f32>,
    @location(2) color_srgb: vec4<f32>,
};

fn srgb_to_linear_chan(c: f32) -> f32 {
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var out: VsOut;
    let x = 2.0 * v.pos.x / screen.screen_size_pts.x - 1.0;
    let y = 1.0 - 2.0 * v.pos.y / screen.screen_size_pts.y;
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = v.uv;
    let r = f32(v.color & 255u) / 255.0;
    let g = f32((v.color >> 8u) & 255u) / 255.0;
    let b = f32((v.color >> 16u) & 255u) / 255.0;
    let a = f32((v.color >> 24u) & 255u) / 255.0;
    out.color_srgb = vec4<f32>(r, g, b, a);
    out.color_linear = vec4<f32>(
        srgb_to_linear_chan(r),
        srgb_to_linear_chan(g),
        srgb_to_linear_chan(b),
        a
    );
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let tex = textureSampleLevel(r_tex, r_samp, in.uv, 0.0);
    if (screen.is_srgb_surface > 0.5) {
        // `Color32` di egui è premoltiplicato in spazio sRGB: in superficie sRGB convertiamo il risultato finale.
        let tex_srgb = vec4<f32>(
            pow(max(tex.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)),
            tex.a
        );
        let prod = in.color_srgb * tex_srgb;
        return vec4<f32>(
            srgb_to_linear_chan(prod.r),
            srgb_to_linear_chan(prod.g),
            srgb_to_linear_chan(prod.b),
            prod.a
        );
    } else {
        return in.color_srgb * tex;
    }
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ScreenUniform {
    screen_size_pts: [f32; 2],
    is_srgb_surface: f32,
    _pad: f32,
}

struct ManagedEguiTex {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

pub struct EguiWgpuRenderer {
    pipeline: wgpu::RenderPipeline,
    screen_buf: wgpu::Buffer,
    screen_bg: wgpu::BindGroup,
    tex_bgl: wgpu::BindGroupLayout,
    linear_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    managed_textures: HashMap<egui::TextureId, ManagedEguiTex>,
    user_bind_groups: HashMap<(u64, u64), wgpu::BindGroup>,
    is_srgb: bool,
}

impl EguiWgpuRenderer {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let is_srgb = target_format.is_srgb();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("one_engine_egui_shader"),
            source: wgpu::ShaderSource::Wgsl(EGUI_WGSL.into()),
        });

        let screen_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("egui_screen_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("egui_tex_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let screen_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("egui_screen_buf"),
            contents: bytemuck::bytes_of(&ScreenUniform {
                screen_size_pts: [1280.0, 720.0],
                is_srgb_surface: if is_srgb { 1.0 } else { 0.0 },
                _pad: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let screen_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("egui_screen_bg"),
            layout: &screen_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen_buf.as_entire_binding(),
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("egui_pipeline_layout"),
            bind_group_layouts: &[Some(&screen_bgl), Some(&tex_bgl)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("egui_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 20,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 8,
                            shader_location: 1,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Uint32,
                            offset: 16,
                            shader_location: 2,
                        },
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("egui_linear_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("egui_nearest_sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        Self {
            pipeline,
            screen_buf,
            screen_bg,
            tex_bgl,
            linear_sampler,
            nearest_sampler,
            managed_textures: HashMap::new(),
            user_bind_groups: HashMap::new(),
            is_srgb,
        }
    }

    pub fn update_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        delta: &egui::TexturesDelta,
    ) {
        for (id, deltas) in &delta.set {
            for image_delta in deltas {
                let [w, h] = image_delta.image.size();
                let pixels: Vec<u8> = match &image_delta.image {
                    egui::ImageData::Color(color_img) => {
                        color_img.pixels.iter().flat_map(|c| c.to_array()).collect()
                    }
                };

                if let Some(pos) = image_delta.pos
                    && let Some(existing) = self.managed_textures.get(id)
                {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &existing.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: pos[0] as u32,
                                y: pos[1] as u32,
                                z: 0,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        &pixels,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(4 * w as u32),
                            rows_per_image: Some(h as u32),
                        },
                        wgpu::Extent3d {
                            width: w as u32,
                            height: h as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                } else {
                    let texture = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("egui_managed_tex"),
                        size: wgpu::Extent3d {
                            width: (w as u32).max(1),
                            height: (h as u32).max(1),
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8UnormSrgb,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    });
                    if w > 0 && h > 0 {
                        queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &texture,
                                mip_level: 0,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            &pixels,
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(4 * w as u32),
                                rows_per_image: Some(h as u32),
                            },
                            wgpu::Extent3d {
                                width: w as u32,
                                height: h as u32,
                                depth_or_array_layers: 1,
                            },
                        );
                    }
                    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                    let sampler = match image_delta.options.magnification {
                        egui::TextureFilter::Nearest => &self.nearest_sampler,
                        egui::TextureFilter::Linear => &self.linear_sampler,
                    };
                    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("egui_managed_tex_bg"),
                        layout: &self.tex_bgl,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(sampler),
                            },
                        ],
                    });
                    self.managed_textures.insert(
                        *id,
                        ManagedEguiTex {
                            texture,
                            bind_group,
                        },
                    );
                }
            }
        }
        for id in &delta.free {
            self.managed_textures.remove(id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        ctx: &egui::Context,
        output: &egui::FullOutput,
        screen_px: [u32; 2],
        ppp: f32,
        resolve_user_tex: impl Fn(u64) -> Option<(&'a wgpu::TextureView, u64)>,
    ) {
        self.update_textures(device, queue, &output.textures_delta);
        let clipped = ctx.tessellate(output.shapes.clone(), ppp);
        if clipped.is_empty() {
            return;
        }

        let mut all_vertices: Vec<u8> = Vec::with_capacity(clipped.len() * 256);
        let mut all_indices: Vec<u32> = Vec::with_capacity(clipped.len() * 32);
        struct DrawCmd {
            tex_id: egui::TextureId,
            scissor: [u32; 4],
            base_vertex: i32,
            first_index: u32,
            index_count: u32,
        }
        let mut draws = Vec::with_capacity(clipped.len());

        for egui::ClippedPrimitive {
            clip_rect,
            primitive,
        } in clipped
        {
            let egui::epaint::Primitive::Mesh(mesh) = primitive else {
                continue;
            };
            if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                continue;
            }
            let min_x = (clip_rect.min.x * ppp).round().max(0.0) as u32;
            let min_y = (clip_rect.min.y * ppp).round().max(0.0) as u32;
            let max_x = (clip_rect.max.x * ppp)
                .round()
                .min(screen_px[0] as f32)
                .max(0.0) as u32;
            let max_y = (clip_rect.max.y * ppp)
                .round()
                .min(screen_px[1] as f32)
                .max(0.0) as u32;
            if max_x <= min_x || max_y <= min_y {
                continue;
            }

            let base_vertex = (all_vertices.len() / 20) as i32;
            let first_index = all_indices.len() as u32;
            all_vertices.extend_from_slice(bytemuck::cast_slice(&mesh.vertices));
            all_indices.extend_from_slice(&mesh.indices);

            if let egui::TextureId::User(uid) = mesh.texture_id
                && let Some((view, ver)) = resolve_user_tex(uid)
            {
                self.user_bind_groups.entry((uid, ver)).or_insert_with(|| {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("egui_user_tex_bg"),
                        layout: &self.tex_bgl,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                            },
                        ],
                    })
                });
            }

            draws.push(DrawCmd {
                tex_id: mesh.texture_id,
                scissor: [min_x, min_y, max_x - min_x, max_y - min_y],
                base_vertex,
                first_index,
                index_count: mesh.indices.len() as u32,
            });
        }

        if draws.is_empty() {
            return;
        }

        queue.write_buffer(
            &self.screen_buf,
            0,
            bytemuck::bytes_of(&ScreenUniform {
                screen_size_pts: [screen_px[0] as f32 / ppp, screen_px[1] as f32 / ppp],
                is_srgb_surface: if self.is_srgb { 1.0 } else { 0.0 },
                _pad: 0.0,
            }),
        );

        let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("egui_vbuf"),
            contents: &all_vertices,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("egui_ibuf"),
            contents: bytemuck::cast_slice(&all_indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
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
            multiview_mask: None,
        });

        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.screen_bg, &[]);
        pass.set_vertex_buffer(0, vbuf.slice(..));
        pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);

        for cmd in &draws {
            let bg = match cmd.tex_id {
                egui::TextureId::Managed(_) => self
                    .managed_textures
                    .get(&cmd.tex_id)
                    .map(|t| &t.bind_group),
                egui::TextureId::User(uid) => resolve_user_tex(uid)
                    .and_then(|(_, ver)| self.user_bind_groups.get(&(uid, ver))),
            };
            if let Some(bg) = bg {
                pass.set_scissor_rect(
                    cmd.scissor[0],
                    cmd.scissor[1],
                    cmd.scissor[2],
                    cmd.scissor[3],
                );
                pass.set_bind_group(1, bg, &[]);
                pass.draw_indexed(
                    cmd.first_index..(cmd.first_index + cmd.index_count),
                    cmd.base_vertex,
                    0..1,
                );
            }
        }
    }
}
