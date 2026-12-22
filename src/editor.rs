/*

THE WINDOW

a column for each sound: a pad to hear it, lit when it plays, over its knobs.

*/
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use egui::{Align2, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::{ResizeHint, SizeConstraints};
use nice_plug::editor::dpi::{LogicalSize, PhysicalSize};
use nice_plug::prelude::*;
use nice_plug_egui::{
	EguiEditor, EguiEditorState, EguiNiceSettings, Frame, KeyCapture, NiceEguiApp, RepaintNotifier, baseview,
	create_egui_editor,
};
use crate::Pads;
use crate::kit::{ALL, SOUNDS, Sound};
use crate::params::BoxerParams;
use crate::look::{self, LookMenu};
use crate::{about, theme, widgets};

const SIZE:   (f32, f32) = (1240.0, 680.0);
const SMALLEST: f32 = 0.5;	// of that
const REDRAW: Duration = Duration::from_millis(33);		// for the lit pads and automation
const BAR:    f32 = 60.0;
const GAP:    f32 = 12.0;
const PAD:    f32 = 84.0;
const KNOBS:  f32 = 5.0;	// in the fullest column
const END:    f32 = 17.0;	// under a column's last knob
const FADE:   f32 = 0.08;	// of a pad's light, each frame

pub struct BoxerApp {
	params:  Arc<BoxerParams>,
	pads:    Arc<Pads>,
	fonts:   egui::FontDefinitions,
	context: Option<GuiContext>,	// from build() on
	lights:  [f32; SOUNDS],
	look:    LookMenu,
	is_sized: bool,				// the window's size is known
	wanted:  Option<(f32, f32)>,	// the size it is to have, until that is asked for
}

#[cfg(windows)]
fn system_dpi() -> u32 {
	#[link(name = "user32")]
	unsafe extern "system" {
		safe fn GetDpiForSystem() -> u32;
	}
	GetDpiForSystem()
}

#[cfg(target_os = "linux")]
fn system_dpi() -> u32 {
	let setting = || {
		let (display, _) = x11rb::connect(None).ok()?;
		x11rb::resource_manager::new_from_default(&display).ok()?.get_value("Xft.dpi", "").ok()?
	};
	setting().unwrap_or(96)
}

// in pixels: the DAW asks for the size before there is a window to know its display's scale
fn first_size() -> PhysicalSize<u32> { LogicalSize::new(SIZE.0, SIZE.1).to_physical(system_dpi() as f64 / 96.0) }

pub fn create(params: Arc<BoxerParams>, pads: Arc<Pads>) -> Option<EguiEditor<BoxerApp>> {
	let app = BoxerApp::new(params, pads, look::file())?;
	let min_size = Some(LogicalSize::new(SIZE.0 * SMALLEST, SIZE.1 * SMALLEST));
	let resize = ResizeHint {
		can_resize: true,
		can_resize_horizontally: true,
		can_resize_vertically: true,
		size_constraints: SizeConstraints::Logical { min_size, max_size: None },
		..ResizeHint::default()
	};
	let settings = EguiNiceSettings::new().with_tile("Glottis Boxer").with_resize_hint(resize);
	create_egui_editor(EguiEditorState::from_size(first_size(), 1.0), RepaintNotifier::new(), settings, app)
}

impl NiceEguiApp for BoxerApp {
	fn build(
		&mut self, ctx: egui::Context, context: GuiContext, _frame: &mut Frame
	) -> Result<(), baseview::HandlerError> {
		ctx.set_fonts(self.fonts.clone());
		self.look.load(&ctx);
		self.is_sized = false;
		self.wanted = *self.params.window.lock().unwrap();
		self.context = Some(context);
		Ok(())
	}

	fn resized(&mut self, size: baseview::WindowSize) {
		// not the size it opens at, before it gets the saved one
		if !self.is_sized || self.wanted.is_some() { return; }
		let (now, first) = (size.physical.cast::<f32>(), first_size().cast::<f32>());
		*self.params.window.lock().unwrap() = Some((now.width / first.width, now.height / first.height));
	}

	fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
		let Some(context) = self.context.clone() else { return };
		if self.fill_window(ui.ctx()) { self.draw(ui, &context.param_setter()); }
		frame.set_key_capture(KeyCapture::IgnoreAll);
		ui.ctx().request_repaint_after(REDRAW);
	}
}

fn keys_of(sound: Sound) -> &'static str {
	match sound {
		Sound::Kick => "36",
		Sound::Kh => "38",
		Sound::Pff => "40",
		Sound::Closed => "42, 44",
		Sound::Open => "46",
		Sound::Pop => "37, 39",
		Sound::Tom => "41 43 45 47",
		Sound::LipRoll => "33, hold",
		Sound::TongueRoll => "34, hold",
		Sound::Byah => "48 and up",
	}
}

impl BoxerApp {
	fn new(params: Arc<BoxerParams>, pads: Arc<Pads>, look_file: Option<PathBuf>) -> Option<BoxerApp> {
		let look = LookMenu::new(look_file);
		Some(BoxerApp { params, pads, fonts: theme::fonts()?, context: None, lights: [0.0; SOUNDS], look, is_sized: false, wanted: None })
	}

	// scale everything to the window, whatever size it has: the person's, or one a DAW holds it to.
	// false in the first frame, which doesn't know the window's size yet
	fn fill_window(&mut self, ctx: &egui::Context) -> bool {
		if !std::mem::replace(&mut self.is_sized, true) { return false; }
		// the DAW opens the window at the size it had before the project was loaded: ask for the one saved with it
		if let Some((width, height)) = self.wanted.take() {
			let size = first_size().cast::<f32>();
			let size = vec2(size.width * width, size.height * height) / ctx.pixels_per_point();
			ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
		}
		let size = ctx.content_rect().size();
		let fit = (size.x / SIZE.0).min(size.y / SIZE.1);
		if fit > 0.0 && (fit - 1.0).abs() > 0.0005 { ctx.set_zoom_factor(ctx.zoom_factor() * fit); }
		true
	}

	fn draw(&mut self, ui: &mut Ui, setter: &ParamSetter) {
		let played = self.pads.played.swap(0, Ordering::Relaxed);
		for (i, light) in self.lights.iter_mut().enumerate() {
			*light = if played & 1 << i != 0 { 1.0 } else { (*light - FADE).max(0.0) };
		}
		let all = ui.ctx().content_rect();
		ui.painter().rect_filled(all, 0.0, theme::colors(ui).background);
		self.draw_top(ui, all.with_max_y(all.top() + BAR), setter);
		let body = all.with_min_y(all.top() + BAR).shrink(GAP);
		let width = (body.width() + GAP) / SOUNDS as f32;
		for (i, sound) in ALL.into_iter().enumerate() {
			let corner = pos2(body.left() + i as f32 * width, body.top());
			self.draw_sound(ui, Rect::from_min_size(corner, vec2(width - GAP, body.height())), sound, setter);
		}
	}

	fn draw_top(&mut self, ui: &mut Ui, rect: Rect, setter: &ParamSetter) {
		let colors = theme::colors(ui);
		ui.painter().rect_filled(rect, 0.0, colors.bar);
		ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, colors.border));
		let middle = rect.center().y;
		about::button(ui, rect);
		let place = |right: f32, width: f32| Rect::from_center_size(
			pos2(right - width / 2.0, middle), vec2(width, widgets::CONTROL_HEIGHT)
		);
		let look = place(rect.right() - 20.0, look::BUTTON_WIDTH);
		self.look.button(ui, look);
		let mut right = look.left() - 24.0;
		for (name, param) in [("OUT", &self.params.volume), ("HUMANIZE", &self.params.humanize)] {
			let slider = place(right, 130.0);
			widgets::small_slider(ui, slider, setter, param, param.default_plain_value());
			let caption = widgets::caption(ui, pos2(slider.left() - 8.0, middle), Align2::RIGHT_CENTER, name);
			right = caption.left() - 24.0;
		}
		widgets::switch(ui, place(right, 210.0), setter, &self.params.one_mouth, ["Overlap", "One mouth"])
			.on_hover_text("With one mouth, only one sound plays at a time. Of keys struck together the lowest wins");
	}

	fn draw_sound(&self, ui: &Ui, rect: Rect, sound: Sound, setter: &ParamSetter) {
		let colors = theme::colors(ui);
		let params = self.params.sound(sound);
		let length = if sound.roll_speed().is_some() { "Speed" } else { "Decay" };
		let mut knobs = vec![("Level", &params.level), (length, &params.decay), ("Bright", &params.bright)];
		if sound.has_pitch() { knobs.extend([("Tune", &params.tune), ("Weight", &params.weight)]); }
		// a tall window has more room between the knobs. the column ends under its last one
		let step = (rect.height() - PAD - END) / KNOBS;
		let rect = rect.with_max_y(rect.top() + PAD + knobs.len() as f32 * step + END);
		ui.painter().rect(rect, 10.0, colors.panel, Stroke::new(1.0, colors.border), StrokeKind::Inside);
		self.draw_pad(ui, rect.with_max_y(rect.top() + PAD).shrink(8.0), sound);
		let mut y = rect.top() + PAD + 6.0;
		for (label, param) in knobs {
			let place = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), widgets::KNOB_HEIGHT));
			widgets::knob(ui, place, setter, param, label);
			y += step;
		}
	}

	fn draw_pad(&self, ui: &Ui, rect: Rect, sound: Sound) {
		let colors = theme::colors(ui);
		let r = ui.interact(rect, ui.id().with(sound.name()), Sense::click_and_drag());
		r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, sound.name()));
		// at the press, not at the release: it is a drum
		let is_struck = r.hovered() && ui.input(|i| i.pointer.primary_pressed());
		if is_struck { self.pads.tapped.fetch_or(1 << sound as usize, Ordering::Relaxed); }
		let light = self.lights[sound as usize];
		let fill = colors.control.lerp_to_gamma(colors.accent, light);
		let edge = if r.hovered() { colors.accent } else { colors.edge };
		ui.painter().rect(rect, 8.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
		let (ink, small) = if light > 0.5 { (colors.on_accent, colors.on_accent) } else { (colors.text, colors.muted) };
		let center = rect.center();
		ui.painter().text(center - vec2(0.0, 9.0), Align2::CENTER_CENTER, sound.name(), theme::bold(14.0), ink);
		ui.painter().text(center + vec2(0.0, 13.0), Align2::CENTER_CENTER, keys_of(sound), theme::mono(11.0), small);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::test_host::TestHost;
	use crate::test_screen::Screen;

	fn app() -> BoxerApp { BoxerApp::new(Arc::default(), Arc::default(), None).unwrap() }

	#[test]
	fn a_pad_plays_its_sound_and_lights_up() {
		let (mut app, host) = (app(), TestHost::new());
		let mut screen = Screen::new(SIZE.0, SIZE.1, 1.5);
		screen.click(pos2(70.0, 110.0), &mut |ui| app.draw(ui, &ParamSetter::new(&*host)));
		assert_eq!(app.pads.tapped.swap(0, Ordering::Relaxed), 1 << Sound::Kick as usize);
		app.pads.played.store(1 << Sound::Kick as usize, Ordering::Relaxed);
		screen.frame(vec![], &mut |ui| app.draw(ui, &ParamSetter::new(&*host)));
		assert_eq!(app.lights[Sound::Kick as usize], 1.0);
		screen.save(std::path::Path::new("target/window.ppm"));
	}

	#[test]
	fn the_emblem_opens_the_credits_and_their_link() {
		let (mut app, host) = (app(), TestHost::new());
		let mut screen = Screen::new(SIZE.0, SIZE.1, 2.0);
		let draw: &mut dyn FnMut(&mut Ui) = &mut |ui| app.draw(ui, &ParamSetter::new(&*host));
		screen.frame(vec![], draw);
		assert!(screen.place_of("Source on GitHub").is_none());
		screen.click(pos2(38.0, 30.0), draw);
		// the box fades in
		for _ in 0..30 { screen.frame(vec![], draw); }
		screen.save(std::path::Path::new("target/window_about.ppm"));
		let link = screen.place_of("Source on GitHub").unwrap();
		// the link opens as the button comes up, so look at that frame
		screen.press(link, true, draw);
		screen.press(link, false, draw);
		assert_eq!(screen.opened().as_deref(), Some(env!("CARGO_PKG_REPOSITORY")));
	}

	#[test]
	fn the_whole_window_turns_light() {
		let (mut app, host) = (app(), TestHost::new());
		let mut screen = Screen::new(SIZE.0, SIZE.1, 1.5);
		let draw: &mut dyn FnMut(&mut Ui) = &mut |ui| app.draw(ui, &ParamSetter::new(&*host));
		screen.click(pos2(1198.0, 30.0), draw);
		screen.click(screen.place_of("Light").unwrap(), draw);
		// the menu fades in
		for _ in 0..30 { screen.frame(vec![], draw); }
		screen.save(std::path::Path::new("target/window_light.ppm"));
		let mut background = None;
		screen.frame(vec![], &mut |ui| background = Some(theme::colors(ui).background));
		assert_eq!(background, Some(theme::Look { is_light: true, accent: None }.colors().background));
	}

	#[test]
	fn a_knob_turns_and_a_double_click_puts_it_back() {
		let (mut app, host) = (app(), TestHost::new());
		let mut screen = Screen::new(SIZE.0, SIZE.1, 1.0);
		let at = pos2(70.0, 195.0);
		screen.drag(at, at - vec2(0.0, 40.0), &mut |ui| app.draw(ui, &ParamSetter::new(&*host)));
		assert!(app.params.kick.level.value() > 5.0, "{}", app.params.kick.level.value());
		screen.double_click(at, &mut |ui| app.draw(ui, &ParamSetter::new(&*host)));
		assert_eq!(app.params.kick.level.value(), 0.0);
	}
}
