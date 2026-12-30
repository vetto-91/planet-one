//! Finestra di sistema (`Window`, `PrimaryWindow`, `CursorOptions`, `AppExit`),
//! runner headless (`ScheduleRunnerPlugin`) e ciclo eventi `winit 0.30` (`WinitPlugin`).

use crate::ecs::storage::Entity;
use crate::ecs::{App, Component, Message, Plugin, With};
use crate::input::keyboard::{Key, KeyboardInput};
use crate::input::mouse::{MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel};
use crate::input::{ButtonInput, ButtonState, KeyCode, MouseButton};
use glam::{UVec2, Vec2};
use std::num::NonZeroU8;
use std::process::{ExitCode, Termination};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppExit {
    Success,
    Error(NonZeroU8),
}

impl Message for AppExit {}

impl AppExit {
    pub const fn error() -> Self {
        Self::Error(NonZeroU8::MIN)
    }

    pub const fn from_code(code: u8) -> Self {
        match NonZeroU8::new(code) {
            Some(nz) => Self::Error(nz),
            None => Self::Success,
        }
    }

    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }

    pub const fn is_error(self) -> bool {
        matches!(self, Self::Error(_))
    }
}

impl Termination for AppExit {
    fn report(self) -> ExitCode {
        match self {
            Self::Success => ExitCode::SUCCESS,
            Self::Error(code) => ExitCode::from(code.get()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrimaryWindow;
impl Component for PrimaryWindow {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MonitorSelection {
    #[default]
    Current,
    Primary,
    Index(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoModeSelection {
    #[default]
    Current,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowMode {
    #[default]
    Windowed,
    BorderlessFullscreen(MonitorSelection),
    Fullscreen(MonitorSelection, VideoModeSelection),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentMode {
    #[default]
    AutoVsync,
    AutoNoVsync,
    Fifo,
    Immediate,
    Mailbox,
}

impl PresentMode {
    pub fn to_wgpu(self, supported: &[wgpu::PresentMode]) -> wgpu::PresentMode {
        let preferred = match self {
            Self::AutoVsync | Self::Fifo => wgpu::PresentMode::Fifo,
            Self::AutoNoVsync => {
                if supported.contains(&wgpu::PresentMode::Mailbox) {
                    wgpu::PresentMode::Mailbox
                } else if supported.contains(&wgpu::PresentMode::Immediate) {
                    wgpu::PresentMode::Immediate
                } else {
                    wgpu::PresentMode::Fifo
                }
            }
            Self::Immediate => wgpu::PresentMode::Immediate,
            Self::Mailbox => wgpu::PresentMode::Mailbox,
        };
        if supported.contains(&preferred) {
            preferred
        } else {
            supported
                .first()
                .copied()
                .unwrap_or(wgpu::PresentMode::Fifo)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorGrabMode {
    #[default]
    None,
    Confined,
    Locked,
}

#[derive(Clone, Copy, Debug)]
pub struct CursorOptions {
    pub visible: bool,
    pub grab_mode: CursorGrabMode,
    pub hit_test: bool,
}
impl Component for CursorOptions {}

impl Default for CursorOptions {
    fn default() -> Self {
        Self {
            visible: true,
            grab_mode: CursorGrabMode::None,
            hit_test: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WindowResolution {
    physical_width: u32,
    physical_height: u32,
    scale_factor: f32,
}

impl Default for WindowResolution {
    fn default() -> Self {
        Self::new(1280, 720)
    }
}

impl WindowResolution {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            physical_width: width.max(1),
            physical_height: height.max(1),
            scale_factor: 1.0,
        }
    }

    pub fn set_physical_resolution(&mut self, width: u32, height: u32) {
        self.physical_width = width.max(1);
        self.physical_height = height.max(1);
    }

    pub fn set_scale_factor(&mut self, factor: f32) {
        self.scale_factor = factor.max(0.25);
    }

    #[inline]
    pub fn physical_width(&self) -> u32 {
        self.physical_width
    }

    #[inline]
    pub fn physical_height(&self) -> u32 {
        self.physical_height
    }

    #[inline]
    pub fn physical_size(&self) -> UVec2 {
        UVec2::new(self.physical_width, self.physical_height)
    }

    #[inline]
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    #[inline]
    pub fn width(&self) -> f32 {
        self.physical_width as f32 / self.scale_factor
    }

    #[inline]
    pub fn height(&self) -> f32 {
        self.physical_height as f32 / self.scale_factor
    }

    #[inline]
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width(), self.height())
    }
}

impl From<(u32, u32)> for WindowResolution {
    fn from((w, h): (u32, u32)) -> Self {
        Self::new(w, h)
    }
}

impl From<(f32, f32)> for WindowResolution {
    fn from((w, h): (f32, f32)) -> Self {
        Self::new(w.max(1.0) as u32, h.max(1.0) as u32)
    }
}

impl From<UVec2> for WindowResolution {
    fn from(v: UVec2) -> Self {
        Self::new(v.x, v.y)
    }
}

#[derive(Clone, Debug, Default)]
pub struct InternalWindowState {
    pub(crate) cursor_position: Option<Vec2>,
    pub(crate) pending_cursor_warp: Option<Vec2>,
}

#[derive(Clone, Debug)]
pub struct Window {
    pub title: String,
    pub resolution: WindowResolution,
    pub mode: WindowMode,
    pub present_mode: PresentMode,
    pub resizable: bool,
    pub focused: bool,
    #[doc(hidden)]
    pub internal: InternalWindowState,
}

impl Component for Window {
    fn on_insert(world: &mut crate::ecs::World, entity: Entity) {
        if !world.contains_component::<CursorOptions>(entity) {
            world.insert_component(entity, CursorOptions::default());
        }
    }
}

impl Default for Window {
    fn default() -> Self {
        Self {
            title: "OneEngine".to_string(),
            resolution: WindowResolution::default(),
            mode: WindowMode::Windowed,
            present_mode: PresentMode::AutoVsync,
            resizable: true,
            focused: true,
            internal: InternalWindowState::default(),
        }
    }
}

impl Window {
    #[inline]
    pub fn width(&self) -> f32 {
        self.resolution.width()
    }

    #[inline]
    pub fn height(&self) -> f32 {
        self.resolution.height()
    }

    #[inline]
    pub fn size(&self) -> Vec2 {
        self.resolution.size()
    }

    #[inline]
    pub fn physical_width(&self) -> u32 {
        self.resolution.physical_width()
    }

    #[inline]
    pub fn physical_height(&self) -> u32 {
        self.resolution.physical_height()
    }

    #[inline]
    pub fn physical_size(&self) -> UVec2 {
        self.resolution.physical_size()
    }

    #[inline]
    pub fn scale_factor(&self) -> f32 {
        self.resolution.scale_factor()
    }

    #[inline]
    pub fn cursor_position(&self) -> Option<Vec2> {
        self.internal.cursor_position
    }

    pub fn set_cursor_position(&mut self, position: Option<Vec2>) {
        self.internal.cursor_position = position;
        if let Some(pos) = position {
            self.internal.pending_cursor_warp = Some(pos);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CursorMoved {
    pub window: Entity,
    pub position: Vec2,
    pub delta: Option<Vec2>,
}
impl Message for CursorMoved {}

#[derive(Clone, Copy, Debug)]
pub struct WindowCloseRequested {
    pub window: Entity,
}
impl Message for WindowCloseRequested {}

#[derive(Clone, Copy, Debug)]
pub struct WindowResized {
    pub window: Entity,
    pub width: f32,
    pub height: f32,
}
impl Message for WindowResized {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExitCondition {
    #[default]
    OnAllClosed,
    OnPrimaryClosed,
    DontExit,
}

#[derive(Clone, Debug)]
pub struct WindowPlugin {
    pub primary_window: Option<Window>,
    pub exit_condition: ExitCondition,
    pub close_when_requested: bool,
}

impl Default for WindowPlugin {
    fn default() -> Self {
        Self {
            primary_window: Some(Window::default()),
            exit_condition: ExitCondition::OnAllClosed,
            close_when_requested: true,
        }
    }
}

impl Plugin for WindowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_message::<KeyboardInput>()
            .init_message::<MouseButtonInput>()
            .init_message::<MouseMotion>()
            .init_message::<MouseWheel>()
            .init_message::<CursorMoved>()
            .init_message::<WindowCloseRequested>()
            .init_message::<WindowResized>();

        if let Some(win) = self.primary_window.clone() {
            app.world_mut()
                .spawn((win, PrimaryWindow, CursorOptions::default()));
        }
    }
}

/// Runner a ciclo temporizzato per modalità headless (`ONE_ENGINE_HEADLESS=1`).
#[derive(Clone, Copy, Debug)]
pub struct ScheduleRunnerPlugin {
    pub wait: Option<Duration>,
}

impl ScheduleRunnerPlugin {
    pub fn run_loop(wait_duration: Duration) -> Self {
        Self {
            wait: Some(wait_duration),
        }
    }

    pub fn run_once() -> Self {
        Self { wait: None }
    }
}

impl Plugin for ScheduleRunnerPlugin {
    fn build(&self, app: &mut App) {
        let wait = self.wait;
        app.set_runner(move |mut app| {
            crate::render::init_headless_renderer(&mut app);
            if let Some(period) = wait {
                loop {
                    let start = Instant::now();
                    app.update();
                    crate::render::render_frame(&mut app);
                    if let Some(exit) = app.should_exit() {
                        app.cleanup();
                        return exit;
                    }
                    let elapsed = start.elapsed();
                    if period > elapsed {
                        std::thread::sleep(period - elapsed);
                    }
                }
            } else {
                app.update();
                crate::render::render_frame(&mut app);
                let exit = app.should_exit().unwrap_or(AppExit::Success);
                app.cleanup();
                exit
            }
        });
    }
}

/// Plugin per gamepad stub (per compatibilità `disable::<GilrsPlugin>()`).
#[derive(Clone, Copy, Debug, Default)]
pub struct GilrsPlugin;
impl Plugin for GilrsPlugin {
    fn build(&self, _app: &mut App) {}
}

/// Runner con finestra nativa (`winit 0.30`, X11/Wayland/Windows/macOS).
#[derive(Clone, Copy, Debug, Default)]
pub struct WinitPlugin;

impl Plugin for WinitPlugin {
    fn build(&self, app: &mut App) {
        app.set_runner(run_winit_loop);
    }
}

struct WinitAppHandler {
    app: App,
    window: Option<Arc<winit::window::Window>>,
    win_entity: Entity,
    modifiers: winit::keyboard::ModifiersState,
    applied_mode: WindowMode,
    applied_grab: CursorGrabMode,
    applied_visible: bool,
    exit_code: Option<AppExit>,
}

impl WinitAppHandler {
    fn sync_window_settings(&mut self) {
        let Some(ref winit_win) = self.window else {
            return;
        };
        let mut q = self
            .app
            .world_mut()
            .query_filtered::<(&mut Window, &CursorOptions), With<PrimaryWindow>>();
        let Ok((mut win, cursor)) = q.single_mut(self.app.world_mut()) else {
            return;
        };

        if win.mode != self.applied_mode {
            self.applied_mode = win.mode;
            match win.mode {
                WindowMode::Windowed => winit_win.set_fullscreen(None),
                WindowMode::BorderlessFullscreen(_) | WindowMode::Fullscreen(_, _) => {
                    winit_win.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
                }
            }
        }

        if cursor.visible != self.applied_visible {
            self.applied_visible = cursor.visible;
            winit_win.set_cursor_visible(cursor.visible);
        }

        if cursor.grab_mode != self.applied_grab {
            self.applied_grab = cursor.grab_mode;
            let grab = match cursor.grab_mode {
                CursorGrabMode::None => winit::window::CursorGrabMode::None,
                CursorGrabMode::Confined => winit::window::CursorGrabMode::Confined,
                CursorGrabMode::Locked => winit::window::CursorGrabMode::Locked,
            };
            if winit_win.set_cursor_grab(grab).is_err()
                && cursor.grab_mode == CursorGrabMode::Locked
            {
                let _ = winit_win.set_cursor_grab(winit::window::CursorGrabMode::Confined);
            }
        }

        if let Some(logical_pos) = win.internal.pending_cursor_warp.take() {
            let sf = win.scale_factor();
            let _ = winit_win.set_cursor_position(winit::dpi::PhysicalPosition::new(
                (logical_pos.x * sf) as f64,
                (logical_pos.y * sf) as f64,
            ));
        }
    }
}

impl winit::application::ApplicationHandler for WinitAppHandler {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (title, phys_w, phys_h, mode, resizable) = {
            let q = self
                .app
                .world_mut()
                .query_filtered::<(Entity, &Window), With<PrimaryWindow>>();
            if let Ok((e, w)) = q.single(self.app.world()) {
                self.win_entity = e;
                (
                    w.title.clone(),
                    w.physical_width(),
                    w.physical_height(),
                    w.mode,
                    w.resizable,
                )
            } else {
                let e = self
                    .app
                    .world_mut()
                    .spawn((Window::default(), PrimaryWindow, CursorOptions::default()))
                    .id();
                self.win_entity = e;
                (
                    "OneEngine App".to_string(),
                    1280,
                    720,
                    WindowMode::Windowed,
                    true,
                )
            }
        };

        let mut attrs = winit::window::Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::PhysicalSize::new(phys_w, phys_h))
            .with_resizable(resizable);
        if !matches!(mode, WindowMode::Windowed) {
            attrs = attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
            self.applied_mode = mode;
        }

        match event_loop.create_window(attrs) {
            Ok(win) => {
                let sf = win.scale_factor() as f32;
                let sz = win.inner_size();
                if let Some(mut w) = self.app.world_mut().get_mut::<Window>(self.win_entity) {
                    w.resolution.set_scale_factor(sf);
                    w.resolution
                        .set_physical_resolution(sz.width.max(1), sz.height.max(1));
                }
                let arc_win = Arc::new(win);
                crate::render::init_windowed_renderer(&mut self.app, Arc::clone(&arc_win));
                self.window = Some(arc_win);
            }
            Err(e) => {
                tracing::error!("[WINDOW] impossibile creare la finestra winit: {e}");
                self.exit_code = Some(AppExit::error());
                event_loop.exit();
            }
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        if let winit::event::DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            let d = Vec2::new(dx as f32, dy as f32);
            if d != Vec2::ZERO {
                self.app.world_mut().write_message(MouseMotion { delta: d });
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        use winit::event::{ElementState, MouseScrollDelta, WindowEvent};

        match event {
            WindowEvent::CloseRequested => {
                let win_e = self.win_entity;
                self.app
                    .world_mut()
                    .write_message(WindowCloseRequested { window: win_e });
                self.app.world_mut().write_message(AppExit::Success);
                self.exit_code = Some(AppExit::Success);
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    let (w_log, h_log) = if let Some(mut w) =
                        self.app.world_mut().get_mut::<Window>(self.win_entity)
                    {
                        w.resolution
                            .set_physical_resolution(new_size.width, new_size.height);
                        (w.width(), w.height())
                    } else {
                        (new_size.width as f32, new_size.height as f32)
                    };
                    crate::render::resize_window_renderer(
                        &mut self.app,
                        new_size.width,
                        new_size.height,
                    );
                    let win_e = self.win_entity;
                    self.app.world_mut().write_message(WindowResized {
                        window: win_e,
                        width: w_log,
                        height: h_log,
                    });
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(mut w) = self.app.world_mut().get_mut::<Window>(self.win_entity) {
                    w.resolution.set_scale_factor(scale_factor as f32);
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                crate::ui::feed_egui_modifiers(self.app.world_mut(), self.modifiers);
            }
            WindowEvent::Focused(focused) => {
                if let Some(mut w) = self.app.world_mut().get_mut::<Window>(self.win_entity) {
                    w.focused = focused;
                }
                if !focused {
                    if let Some(mut kb) = self
                        .app
                        .world_mut()
                        .get_resource_mut::<ButtonInput<KeyCode>>()
                    {
                        kb.release_all();
                    }
                    if let Some(mut mb) = self
                        .app
                        .world_mut()
                        .get_resource_mut::<ButtonInput<MouseButton>>()
                    {
                        mb.release_all();
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let sf = self
                    .app
                    .world()
                    .get::<Window>(self.win_entity)
                    .map_or(1.0, Window::scale_factor);
                let logical = Vec2::new(position.x as f32 / sf, position.y as f32 / sf);
                let prev = self
                    .app
                    .world()
                    .get::<Window>(self.win_entity)
                    .and_then(Window::cursor_position);
                if let Some(mut w) = self.app.world_mut().get_mut::<Window>(self.win_entity) {
                    w.internal.cursor_position = Some(logical);
                }
                crate::ui::feed_egui_pointer_moved(self.app.world_mut(), logical);
                let win_e = self.win_entity;
                self.app.world_mut().write_message(CursorMoved {
                    window: win_e,
                    position: logical,
                    delta: prev.map(|p| logical - p),
                });
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let btn = match button {
                    winit::event::MouseButton::Left => MouseButton::Left,
                    winit::event::MouseButton::Right => MouseButton::Right,
                    winit::event::MouseButton::Middle => MouseButton::Middle,
                    winit::event::MouseButton::Back => MouseButton::Back,
                    winit::event::MouseButton::Forward => MouseButton::Forward,
                    winit::event::MouseButton::Other(n) => MouseButton::Other(n),
                };
                let pressed = state == ElementState::Pressed;
                let pos = self
                    .app
                    .world()
                    .get::<Window>(self.win_entity)
                    .and_then(Window::cursor_position)
                    .unwrap_or(Vec2::ZERO);
                crate::ui::feed_egui_mouse_button(
                    self.app.world_mut(),
                    btn,
                    pressed,
                    pos,
                    self.modifiers,
                );
                if let Some(mut mb) = self
                    .app
                    .world_mut()
                    .get_resource_mut::<ButtonInput<MouseButton>>()
                {
                    if pressed {
                        mb.press(btn);
                    } else {
                        mb.release(btn);
                    }
                }
                let win_e = self.win_entity;
                self.app.world_mut().write_message(MouseButtonInput {
                    button: btn,
                    state: if pressed {
                        ButtonState::Pressed
                    } else {
                        ButtonState::Released
                    },
                    window: win_e,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (unit, x, y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (MouseScrollUnit::Line, x, y),
                    MouseScrollDelta::PixelDelta(p) => {
                        (MouseScrollUnit::Pixel, p.x as f32, p.y as f32)
                    }
                };
                crate::ui::feed_egui_scroll(self.app.world_mut(), unit, Vec2::new(x, y));
                let win_e = self.win_entity;
                self.app.world_mut().write_message(MouseWheel {
                    unit,
                    x,
                    y,
                    window: win_e,
                });
            }
            WindowEvent::KeyboardInput { event: kev, .. } => {
                let code = KeyCode::from_winit(kev.physical_key);
                let pressed = kev.state == ElementState::Pressed;
                let logical_key = map_winit_logical_key(&kev.logical_key);
                let text = kev.text.as_ref().map(|s| s.to_string());

                crate::ui::feed_egui_keyboard(
                    self.app.world_mut(),
                    code,
                    &kev.logical_key,
                    text.as_deref(),
                    pressed,
                    kev.repeat,
                    self.modifiers,
                );

                if code != KeyCode::Unidentified
                    && let Some(mut kb) = self
                        .app
                        .world_mut()
                        .get_resource_mut::<ButtonInput<KeyCode>>()
                {
                    if pressed {
                        if !kev.repeat {
                            kb.press(code);
                        }
                    } else {
                        kb.release(code);
                    }
                }
                let win_e = self.win_entity;
                self.app.world_mut().write_message(KeyboardInput {
                    key_code: code,
                    logical_key,
                    state: if pressed {
                        ButtonState::Pressed
                    } else {
                        ButtonState::Released
                    },
                    text,
                    repeat: kev.repeat,
                    window: win_e,
                });
            }
            WindowEvent::RedrawRequested => {
                self.app.update();
                self.sync_window_settings();
                crate::render::render_frame(&mut self.app);
                if let Some(exit) = self.app.should_exit() {
                    self.exit_code = Some(exit);
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &winit::event_loop::ActiveEventLoop) {
        if let Some(ref win) = self.window {
            win.request_redraw();
        }
    }
}

fn map_winit_logical_key(k: &winit::keyboard::Key) -> Key {
    use winit::keyboard::{Key as WK, NamedKey as NK};
    match k {
        WK::Character(s) => Key::Character(s.to_string()),
        WK::Named(NK::Enter) => Key::Enter,
        WK::Named(NK::Tab) => Key::Tab,
        WK::Named(NK::Space) => Key::Space,
        WK::Named(NK::Backspace) => Key::Backspace,
        WK::Named(NK::Escape) => Key::Escape,
        WK::Named(NK::Delete) => Key::Delete,
        WK::Named(NK::ArrowUp) => Key::ArrowUp,
        WK::Named(NK::ArrowDown) => Key::ArrowDown,
        WK::Named(NK::ArrowLeft) => Key::ArrowLeft,
        WK::Named(NK::ArrowRight) => Key::ArrowRight,
        WK::Named(NK::Home) => Key::Home,
        WK::Named(NK::End) => Key::End,
        WK::Named(NK::PageUp) => Key::PageUp,
        WK::Named(NK::PageDown) => Key::PageDown,
        _ => Key::Unidentified,
    }
}

fn run_winit_loop(mut app: App) -> AppExit {
    let event_loop = match winit::event_loop::EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            tracing::error!("[WINDOW] impossibile avviare l'event loop grafico: {e}");
            return AppExit::error();
        }
    };
    event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
    let mut handler = WinitAppHandler {
        app: std::mem::take(&mut app),
        window: None,
        win_entity: Entity::PLACEHOLDER,
        modifiers: winit::keyboard::ModifiersState::empty(),
        applied_mode: WindowMode::Windowed,
        applied_grab: CursorGrabMode::None,
        applied_visible: true,
        exit_code: None,
    };
    let _ = event_loop.run_app(&mut handler);
    handler.app.cleanup();
    handler.exit_code.unwrap_or(AppExit::Success)
}
