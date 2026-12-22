/*

THE LOOK

the window's colours and fonts, dark or light, with the controls in a colour of
the person's choice. the fonts are the system's own.

*/
use egui::{
	Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Id, Rgba, Stroke, Theme, Ui, Visuals,
};
#[cfg(target_os = "linux")]
use egui::epaint::text::VariationCoords;
use serde::{Deserialize, Serialize};

const fn rgb(hex: u32) -> Color32 { Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8) }

const TEXT_CONTRAST: f32 = 4.5;		// the least between text and what it is on

// how the person wants the window to look
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
	pub is_light: bool,
	pub accent:   Option<[u8; 3]>,	// the controls' colour, None for the mode's own
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
	pub background: Color32,
	pub bar:        Color32,
	pub panel:      Color32,
	pub control:    Color32,
	pub border:     Color32,
	pub edge:       Color32,	// a stronger border
	pub track:      Color32,
	pub text:       Color32,
	pub text_2:     Color32,
	pub muted:      Color32,
	pub warning:    Color32,
	pub roll:       Color32,
	pub black_row:  Color32,
	pub white_key:  Color32,
	pub black_key:  Color32,
	pub row_line:   Color32,
	pub beat_line:  Color32,
	pub bar_line:   Color32,
	pub note:       Color32,
	pub note_edge:  Color32,
	pub playhead:   Color32,
	pub knob:       Color32,
	pub knob_edge:  Color32,
	pub pointer:    Color32,
	pub accent:     Color32,
	// made from the accent
	pub accent_text: Color32,	// readable on a control
	pub accent_tint: Color32,	// behind what is picked
	pub on_accent:   Color32,
	pub selected_edge: Color32,
	pub frame:       Color32,
}

const DARK: Colors = Colors {
	background: rgb(0x101116),
	bar:        rgb(0x14161d),
	panel:      rgb(0x181a22),
	control:    rgb(0x1d1f27),
	border:     rgb(0x272a35),
	edge:       rgb(0x2d3140),
	track:      rgb(0x2a2e3b),
	text:       rgb(0xe8e9ee),
	text_2:     rgb(0xc9cdd9),
	muted:      rgb(0x9aa0b2),
	warning:    rgb(0xff7a70),
	roll:       rgb(0x13151b),
	black_row:  rgb(0x101218),
	white_key:  rgb(0x2a2e3b),
	black_key:  rgb(0x1d1f27),
	row_line:   rgb(0x20232c),
	beat_line:  rgb(0x2a2e3b),
	bar_line:   rgb(0x454b60),
	note:       rgb(0x343a52),
	note_edge:  rgb(0x4a5173),
	playhead:   rgb(0x4fd1c5),
	knob:       rgb(0x232632),
	knob_edge:  rgb(0x343949),
	pointer:    rgb(0xf3f4f8),
	accent:     rgb(0xffb347),
	accent_text: rgb(0xffb347),
	accent_tint: rgb(0x2a2112),
	on_accent:   rgb(0x1a1204),
	selected_edge: rgb(0xffd08a),
	frame:       Color32::from_rgba_premultiplied(0x26, 0x1b, 0x0b, 0x26),
};

const LIGHT: Colors = Colors {
	background: rgb(0xe6e8ee),
	bar:        rgb(0xf4f5f8),
	panel:      rgb(0xfafbfc),
	control:    rgb(0xffffff),
	border:     rgb(0xd3d7e0),
	edge:       rgb(0xbfc5d2),
	track:      rgb(0xd5d9e3),
	text:       rgb(0x1b1e27),
	text_2:     rgb(0x3a4050),
	muted:      rgb(0x5b6273),
	warning:    rgb(0xc2271b),
	roll:       rgb(0xffffff),
	black_row:  rgb(0xf0f2f6),
	white_key:  rgb(0xffffff),
	black_key:  rgb(0xc3c8d4),
	row_line:   rgb(0xe4e7ee),
	beat_line:  rgb(0xcfd4de),
	bar_line:   rgb(0x98a0b3),
	note:       rgb(0xc9d3ef),
	note_edge:  rgb(0x8a99c9),
	playhead:   rgb(0x0f8f83),
	knob:       rgb(0xf0f2f6),
	knob_edge:  rgb(0xbfc5d2),
	pointer:    rgb(0x1b1e27),
	accent:     rgb(0xd97706),
	..DARK
};

impl Look {
	pub fn colors(&self) -> Colors {
		let mut colors = if self.is_light { LIGHT } else { DARK };
		if !self.is_light && self.accent.is_none() { return colors; }
		if let Some([r, g, b]) = self.accent { colors.accent = Color32::from_rgb(r, g, b); }
		let accent = colors.accent;
		colors.accent_tint = colors.control.lerp_to_gamma(accent, 0.1);
		colors.accent_text = readable(accent, colors.accent_tint, colors.text);
		let is_dark_better = contrast(Color32::BLACK, accent) > contrast(Color32::WHITE, accent);
		colors.on_accent = if is_dark_better { Color32::BLACK } else { Color32::WHITE };
		colors.selected_edge = accent.lerp_to_gamma(colors.text, 0.4);
		colors.frame = accent.gamma_multiply(0.15);
		colors
	}
}

// the contrast ratio of two colours, from 1 to 21
fn contrast(a: Color32, b: Color32) -> f32 {
	let light = |c: Color32| {
		let c = Rgba::from(c);
		0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
	};
	let (a, b) = (light(a), light(b));
	a.max(b) / a.min(b)
}

// a colour moved towards the text's until it can be read
fn readable(color: Color32, on: Color32, text: Color32) -> Color32 {
	const STEPS: i32 = 20;
	for i in 0..STEPS {
		let mixed = color.lerp_to_gamma(text, i as f32 / STEPS as f32);
		if contrast(mixed, on) >= TEXT_CONTRAST { return mixed; }
	}
	text
}

// the window's colours
pub fn colors(ui: &Ui) -> Colors { ui.data(|d| d.get_temp(Id::NULL)).unwrap_or(DARK) }

const BOLD: &str = "bold";

pub fn plain(size: f32) -> FontId { FontId::new(size, FontFamily::Proportional) }

pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name(BOLD.into())) }

pub fn mono(size: f32) -> FontId { FontId::new(size, FontFamily::Monospace) }

// the fonts' files, in Windows' own folder
#[cfg(windows)]
const FONTS: [&str; 3] = ["segoeui.ttf", "consola.ttf", "seguisb.ttf"];
// the fonts as fontconfig is asked for them
#[cfg(target_os = "linux")]
const FONTS: [&str; 3] = ["sans-serif", "monospace", "sans-serif:bold"];

#[cfg(windows)]
fn load_font(file: &str) -> Option<FontData> {
	let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
	let data = std::fs::read(std::path::PathBuf::from(windows).join("Fonts").join(file)).ok()?;
	Some(FontData::from_owned(data))
}

#[cfg(target_os = "linux")]
fn load_font(pattern: &str) -> Option<FontData> {
	let command = std::process::Command::new("fc-match").args(["--format=%{index} %{file}", pattern]).output().ok()?;
	let answer = String::from_utf8(command.stdout).ok()?;
	let (index, file) = answer.split_once(' ')?;
	let mut font = FontData::from_owned(std::fs::read(file).ok()?);
	// the upper half numbers the styles of a font that has them all in one
	font.index = index.parse::<u32>().ok()? & 0xFFFF;
	if pattern.ends_with(":bold") { font.tweak.coords = VariationCoords::new([(b"wght", 700.0)]); }
	Some(font)
}

// the fonts, None if the system has neither the plain nor the fixed-width one
pub fn fonts() -> Option<FontDefinitions> {
	let [plain, mono, bold] = FONTS;
	let mut fonts = FontDefinitions::empty();
	let families = [
		(FontFamily::Proportional, [plain, mono]),
		(FontFamily::Monospace, [mono, plain]),
		(FontFamily::Name(BOLD.into()), [bold, plain]),
	];
	for (family, names) in families {
		let mut found = Vec::new();
		for name in names {
			if !fonts.font_data.contains_key(name) {
				let Some(font) = load_font(name) else { continue };
				fonts.font_data.insert(name.into(), font.into());
			}
			found.push(name.to_string());
		}
		if found.is_empty() { return None; }
		fonts.families.insert(family, found);
	}
	Some(fonts)
}

pub fn apply(ctx: &Context, look: &Look) {
	let colors = look.colors();
	ctx.data_mut(|d| d.insert_temp(Id::NULL, colors));
	let (theme, mut visuals) =
		if look.is_light { (Theme::Light, Visuals::light()) } else { (Theme::Dark, Visuals::dark()) };
	visuals.panel_fill = colors.background;
	visuals.window_fill = colors.panel;
	visuals.window_stroke = Stroke::new(1.0, colors.edge);
	visuals.override_text_color = Some(colors.text);
	visuals.selection.bg_fill = colors.accent.gamma_multiply(0.35);
	visuals.selection.stroke = Stroke::new(1.0, colors.accent_text);
	visuals.hyperlink_color = colors.accent_text;
	ctx.set_theme(theme);
	ctx.set_visuals_of(theme, visuals);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn any_accent_leaves_its_text_readable() {
		for is_light in [false, true] {
			for accent in [None, Some([0, 0, 0]), Some([255; 3]), Some([128; 3]), Some([0, 0, 255]), Some([255, 255, 0])] {
				let c = Look { is_light, accent }.colors();
				for on in [c.accent_tint, c.panel, c.control] {
					assert!(contrast(c.accent_text, on) > 4.0, "{} {:?} {:?}", is_light, accent, on);
				}
				assert!(contrast(c.on_accent, c.accent) >= 4.5);
			}
		}
	}

	#[test]
	fn both_modes_have_readable_text() {
		for is_light in [false, true] {
			let c = Look { is_light, accent: None }.colors();
			for ink in [c.text, c.text_2, c.muted, c.warning] {
				for on in [c.background, c.bar, c.panel, c.control, c.roll] {
					assert!(contrast(ink, on) >= 4.5, "light {} {:?} on {:?}", is_light, ink, on);
				}
			}
			assert!(contrast(c.text, c.note) >= 4.5 && contrast(c.text_2, c.white_key) >= 4.5);
		}
	}
}
