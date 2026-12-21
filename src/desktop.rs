//! An event-driven, single-window frontend. Present directly into a Win32 bitmap.
use crate::{tray, ui};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Icon, Theme, Window, WindowId},
};

struct Desktop {
    window: Arc<Window>,
    gui: ui::Hub,
    ctx: egui::Context,
    input: egui_winit::State,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    renderer: EguiSoftwareRender,
    wake: Option<Instant>,
    rescan: Option<Instant>,
}
type Error = Box<dyn std::error::Error>;
impl Desktop {
    fn open(events: &ActiveEventLoop) -> Result<Self, Error> {
        let data = ui::icon();
        let start_hidden = std::env::args_os().nth(1).is_some_and(|s| s == "--tray");
        let attributes = Window::default_attributes()
            .with_visible(!start_hidden)
            .with_title("R HUB")
            .with_inner_size(LogicalSize::new(1040., 720.))
            .with_min_inner_size(LogicalSize::new(880., 520.))
            .with_theme(Some(Theme::Dark))
            .with_window_icon(Some(Icon::from_rgba(data.rgba, data.width, data.height)?));
        let window = Arc::new(events.create_window(attributes)?);
        let display = softbuffer::Context::new(window.clone())?;
        let surface = softbuffer::Surface::new(&display, window.clone())?;
        let ctx = egui::Context::default();
        let input = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let gui = ui::Hub::start(&ctx, window.clone());
        crate::diagnostics::event(if start_hidden && gui.has_tray() {
            "window: tray start"
        } else {
            "window: open"
        });
        if start_hidden && !gui.has_tray() {
            window.set_visible(true);
        }
        let renderer = EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false);
        window.request_redraw();
        Ok(Self {
            window,
            gui,
            ctx,
            input,
            surface,
            renderer,
            wake: None,
            rescan: None,
        })
    }
    fn visible(&self) -> bool {
        self.window.is_visible() != Some(false) && self.window.is_minimized() != Some(true)
    }
    fn draw(&mut self) -> Result<(), Error> {
        self.wake = None;
        if !self.visible() {
            return Ok(());
        }
        let size = self.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        self.surface.resize(w, h)?;
        let raw = self.input.take_egui_input(&self.window);
        let out = self.ctx.run(raw, |ctx| self.gui.update(ctx));
        self.input
            .handle_platform_output(&self.window, out.platform_output);
        let shapes = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let mut buffer = self.surface.buffer_mut()?;
        let mut dst = BufferMutRef::new(
            bytemuck::cast_slice_mut(&mut buffer),
            size.width as usize,
            size.height as usize,
        );
        self.renderer
            .render(&mut dst, &shapes, &out.textures_delta, out.pixels_per_point);
        buffer.present()?;
        if let Some(viewport) = out.viewport_output.get(&egui::ViewportId::ROOT) {
            let delay = viewport.repaint_delay;
            if delay < Duration::from_secs(60) {
                self.wake = Instant::now().checked_add(delay.max(Duration::from_millis(12)));
            }
        }
        Ok(())
    }
}
#[derive(Default)]
struct App(Option<Desktop>);
impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.0.is_none() {
            match Desktop::open(events) {
                Ok(d) => self.0 = Some(d),
                Err(e) => {
                    crate::diagnostics::event("window: creation failed");
                    tray::notice(&e.to_string());
                    events.exit()
                }
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(d) = self.0.as_mut() else { return };
        let response = d.input.on_window_event(&d.window, &event);
        match event {
            WindowEvent::CloseRequested => {
                if tray::quitting() || !d.gui.close_to_tray() {
                    crate::diagnostics::event("window: quit requested");
                    events.exit()
                }
            }
            WindowEvent::Destroyed => events.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = d.draw() {
                    crate::diagnostics::event("window: drawing failed");
                    tray::notice(&tr_format!(
                        "Не удалось отрисовать окно. {e}",
                        "Could not draw the window. {e}"
                    ));
                    events.exit()
                }
            }
            _ if response.repaint && d.visible() => d.window.request_redraw(),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(d) = self.0.as_mut() else { return };
        let now = Instant::now();
        if tray::take_refresh() {
            d.gui.refresh()
        }
        if tray::take_device_change() {
            d.rescan = Some(now + Duration::from_millis(850));
        }
        if d.rescan.is_some_and(|t| t <= now) {
            d.rescan = None;
            d.gui.connection_changed();
        }
        if d.wake.is_some_and(|t| t <= now) {
            d.wake = None;
            d.window.request_redraw();
        }
        let next = d.wake.into_iter().chain(d.rescan).min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut d) = self.0.take() {
            d.gui.on_exit()
        }
    }
}
pub fn run() -> Result<(), Error> {
    let events = EventLoop::new()?;
    events.run_app(&mut App::default())?;
    Ok(())
}
