/*

THE LOOK MENU

dark or light, and the colour of the controls. it belongs to the person and
not to the project, so it is kept in a file of their own and each window reads
it as it opens.

*/
use std::path::{Path, PathBuf};
use egui::color_picker::{Alpha, color_picker_color32};
use egui::{Id, Popup, PopupCloseBehavior, Rect, Stroke, Ui, vec2};
use crate::theme::Look;
use crate::{theme, widgets};

pub const BUTTON_WIDTH: f32 = widgets::CONTROL_HEIGHT;
const MENU_WIDTH: f32 = 230.0;

#[derive(Default)]
pub struct LookMenu {
	look:  Look,
	saved: Look,				// as it is in the file
	file:  Option<PathBuf>,
}
impl LookMenu {
	pub fn new(file: Option<PathBuf>) -> LookMenu { LookMenu { file, ..LookMenu::default() } }

	// read the look again, for a window that opens
	pub fn load(&mut self, ctx: &egui::Context) {
		if let Some(look) = self.file.as_deref().and_then(read) { (self.look, self.saved) = (look, look); }
		theme::apply(ctx, &self.look);
	}

	pub fn button(&mut self, ui: &Ui, rect: Rect) {
		let colors = theme::colors(ui);
		let r = widgets::plate(ui, rect, "Colors", false);
		ui.painter().circle(rect.center(), 9.0, colors.accent, Stroke::new(2.0, colors.text_2));
		let before = self.look;
		Popup::menu(&r)
			.id(Id::new("look"))
			.close_behavior(PopupCloseBehavior::CloseOnClickOutside)
			.width(MENU_WIDTH)
			.show(|ui| self.menu(ui));
		r.on_hover_text("Colors");
		if self.look != before { theme::apply(ui.ctx(), &self.look); }
		// a drag over the picker is one change
		if self.look != self.saved && !ui.input(|i| i.pointer.any_down()) { self.save(); }
	}

	fn menu(&mut self, ui: &mut Ui) {
		ui.horizontal(|ui| {
			for (name, is_light) in [("Dark", false), ("Light", true)] {
				let (_, place) = ui.allocate_space(vec2(80.0, 32.0));
				if widgets::button(ui, place, name, self.look.is_light == is_light).clicked() { self.look.is_light = is_light; }
			}
		});
		ui.add_space(6.0);
		ui.label("Color of the controls");
		// which is also how large the picker is
		ui.spacing_mut().slider_width = MENU_WIDTH - 20.0;
		let mut accent = self.look.colors().accent;
		if color_picker_color32(ui, &mut accent, Alpha::Opaque) {
			self.look.accent = Some([accent.r(), accent.g(), accent.b()]);
		}
		ui.add_space(6.0);
		let (_, place) = ui.allocate_space(vec2(168.0, 32.0));
		if widgets::button(ui, place, "Default color", false).clicked() { self.look.accent = None; }
	}

	// one try: the window looks right without the file
	fn save(&mut self) {
		self.saved = self.look;
		if let Some(file) = &self.file { let _ = write(file, &self.look); }
	}
}

// where the person's look is kept
pub fn file() -> Option<PathBuf> { Some(settings_folder()?.join("Glottis Boxer").join("look.json")) }

#[cfg(windows)]
fn settings_folder() -> Option<PathBuf> { std::env::var_os("APPDATA").map(PathBuf::from) }

#[cfg(target_os = "linux")]
fn settings_folder() -> Option<PathBuf> {
	// a relative path here is to be ignored
	let set = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
	set.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
}

fn read(file: &Path) -> Option<Look> { serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok() }

fn write(file: &Path, look: &Look) -> std::io::Result<()> {
	if let Some(folder) = file.parent() { std::fs::create_dir_all(folder)?; }
	std::fs::write(file, serde_json::to_string(look)?)
}

#[cfg(test)]
mod tests {
	use super::*;
	use egui::pos2;
	use crate::test_screen::Screen;

	const BUTTON: Rect = Rect::from_min_max(pos2(10.0, 10.0), pos2(54.0, 54.0));

	fn test_file(name: &str) -> PathBuf {
		let file = std::env::temp_dir().join(format!("boxer_look_{}_{}", name, std::process::id())).join("look.json");
		let _ = std::fs::remove_file(&file);
		file
	}

	#[test]
	fn the_light_mode_is_picked_and_kept() {
		let file = test_file("light");
		let mut menu = LookMenu::new(Some(file.clone()));
		let mut screen = Screen::new(400.0, 600.0, 1.0);
		screen.click(BUTTON.center(), &mut |ui| menu.button(ui, BUTTON));
		let light = screen.place_of("Light").expect("the menu is not open");
		screen.click(light, &mut |ui| menu.button(ui, BUTTON));
		assert!(menu.look.is_light);
		let mut shown = None;
		screen.frame(vec![], &mut |ui| shown = Some(theme::colors(ui)));
		assert_eq!(shown, Some(Look { is_light: true, accent: None }.colors()));
		// and another window opens with it
		let mut other = LookMenu::new(Some(file));
		other.load(&egui::Context::default());
		assert_eq!(other.look, menu.look);
	}

	#[test]
	fn a_picked_color_goes_back_to_the_default() {
		let mut menu = LookMenu { look: Look { is_light: false, accent: Some([1, 2, 3]) }, ..LookMenu::default() };
		let mut screen = Screen::new(400.0, 600.0, 1.0);
		screen.click(BUTTON.center(), &mut |ui| menu.button(ui, BUTTON));
		let default = screen.place_of("Default color").expect("the menu is not open");
		screen.click(default, &mut |ui| menu.button(ui, BUTTON));
		assert_eq!(menu.look, Look::default());
	}

	#[test]
	fn a_spoiled_file_is_the_default_look() {
		let file = test_file("spoiled");
		std::fs::create_dir_all(file.parent().unwrap()).unwrap();
		std::fs::write(&file, "{nope").unwrap();
		let mut menu = LookMenu::new(Some(file));
		menu.load(&egui::Context::default());
		assert_eq!(menu.look, Look::default());
	}
}
