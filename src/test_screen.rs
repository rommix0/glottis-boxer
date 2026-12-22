/*

A SCREEN FOR TESTS

runs a piece of the window with made-up mouse and keyboard input, and paints
what it draws into an image.

*/
use std::path::Path;
use egui::{Color32, Event, Modifiers, PointerButton, Pos2, Rect, Ui, Vec2, pos2};
use crate::theme;

pub struct Screen {
	ctx:   egui::Context,
	size:  Vec2,
	ppp:   f32,		// pixels per point
	time:  f64,
	modifiers: Modifiers,
	atlas: egui::ColorImage,
	last:  Option<egui::FullOutput>,
}
impl Screen {
	pub fn new(width: f32, height: f32, ppp: f32) -> Screen {
		let ctx = egui::Context::default();
		ctx.set_fonts(theme::fonts().expect("no fonts"));
		theme::apply(&ctx, &theme::Look::default());
		Screen {
			ctx,
			size: Vec2::new(width, height),
			ppp,
			time: 0.0,
			modifiers: Modifiers::NONE,
			atlas: egui::ColorImage::filled([1, 1], Color32::WHITE),
			last: None,
		}
	}

	// one frame with these events
	pub fn frame(&mut self, mut events: Vec<Event>, draw: &mut dyn FnMut(&mut Ui)) {
		events.insert(0, Event::ModifiersChanged(self.modifiers));
		let mut input = egui::RawInput {
			screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
			time: Some(self.time),
			events,
			..Default::default()
		};
		input.viewports.entry(input.viewport_id).or_default().native_pixels_per_point = Some(self.ppp);
		self.time += 1.0 / 60.0;
		let mut output = self.ctx.run_ui(input, |ui| draw(ui));
		for (_, delta) in &output.textures_delta.set { delta.iter().for_each(|d| self.load(d)); }
		output.textures_delta.clear();
		self.last = Some(output);
	}

	fn load(&mut self, delta: &egui::epaint::ImageDelta) {
		let egui::ImageData::Color(image) = &delta.image;
		let Some([left, top]) = delta.pos else {
			self.atlas = (**image).clone();
			return;
		};
		let [width, height] = image.size;
		for y in 0..height {
			for x in 0..width { self.atlas[(left + x, top + y)] = image[(x, y)]; }
		}
	}

	fn button(&self, pos: Pos2, pressed: bool) -> Event {
		Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: self.modifiers }
	}

	pub fn click(&mut self, at: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
		self.frame(vec![Event::PointerMoved(at)], draw);
		self.frame(vec![self.button(at, true)], draw);
		self.frame(vec![self.button(at, false)], draw);
		self.frame(vec![], draw);
	}

	pub fn double_click(&mut self, at: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
		self.click(at, draw);
		self.click(at, draw);
	}

	// press or let go of the button
	pub fn press(&mut self, at: Pos2, pressed: bool, draw: &mut dyn FnMut(&mut Ui)) {
		self.frame(vec![Event::PointerMoved(at), self.button(at, pressed)], draw);
	}

	pub fn drag(&mut self, from: Pos2, to: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
		self.drag_with(PointerButton::Primary, from, to, draw);
	}

	fn drag_with(&mut self, button: PointerButton, from: Pos2, to: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
		const STEPS: i32 = 8;
		let modifiers = self.modifiers;
		let press = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers };
		self.frame(vec![Event::PointerMoved(from)], draw);
		self.frame(vec![press(from, true)], draw);
		for i in 1..=STEPS {
			self.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / STEPS as f32))], draw);
		}
		self.frame(vec![press(to, false)], draw);
		self.frame(vec![], draw);
		// far enough apart not to make a double click of two drags
		self.time += 1.0;
	}

	// the middle of the last piece of text that says this
	pub fn place_of(&self, text: &str) -> Option<Pos2> {
		self.placed_texts().iter().rev().find(|(found, _)| found == text).map(|(_, place)| place.center())
	}

	fn placed_texts(&self) -> Vec<(String, Rect)> {
		fn collect(shape: &egui::Shape, into: &mut Vec<(String, Rect)>) {
			match shape {
				egui::Shape::Text(text) => into.push((text.galley.text().to_string(), text.visual_bounding_rect())),
				egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, into)),
				_ => (),
			}
		}
		let mut texts = Vec::new();
		if let Some(output) = &self.last { output.shapes.iter().for_each(|s| collect(&s.shape, &mut texts)); }
		texts
	}

	// the link the last frame opened
	pub fn opened(&self) -> Option<String> {
		self.last.as_ref()?.platform_output.commands.iter().find_map(|command| match command {
			egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
			_ => None,
		})
	}

	// paint the last frame to a PPM image
	pub fn save(&self, path: &Path) {
		let (width, height) = ((self.size.x * self.ppp) as usize, (self.size.y * self.ppp) as usize);
		let mut pixels = vec![Color32::BLACK; width * height];
		let output = self.last.as_ref().expect("no frame yet");
		for piece in self.ctx.tessellate(output.shapes.clone(), output.pixels_per_point) {
			let egui::epaint::Primitive::Mesh(mesh) = piece.primitive else { continue };
			let clip = piece.clip_rect * self.ppp;
			for corners in mesh.indices.chunks_exact(3) {
				let corners = [0, 1, 2].map(|i| mesh.vertices[corners[i] as usize]);
				self.triangle(corners, clip, &mut pixels, width, height);
			}
		}
		let mut file = format!("P6 {} {} 255\n", width, height).into_bytes();
		for p in pixels { file.extend([p.r(), p.g(), p.b()]); }
		std::fs::write(path, file).unwrap();
	}

	fn triangle(
		&self, corners: [egui::epaint::Vertex; 3], clip: Rect, pixels: &mut [Color32], width: usize, height: usize
	) {
		let p = corners.map(|v| pos2(v.pos.x * self.ppp, v.pos.y * self.ppp));
		let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
		let area = cross(p[0], p[1], p[2]);
		if area == 0.0 { return; }
		let bounds = Rect::from_points(&p).intersect(clip);
		for y in bounds.top().max(0.0) as usize..(bounds.bottom().max(0.0).ceil() as usize).min(height) {
			for x in bounds.left().max(0.0) as usize..(bounds.right().max(0.0).ceil() as usize).min(width) {
				let at = pos2(x as f32 + 0.5, y as f32 + 0.5);
				let w = [cross(p[1], p[2], at), cross(p[2], p[0], at), cross(p[0], p[1], at)].map(|w| w / area);
				if w.iter().any(|&w| w < 0.0) || !clip.contains(at) { continue; }
				let mut uv = Vec2::ZERO;
				let mut color = [0.0; 4];
				for (v, w) in corners.iter().zip(w) {
					uv += v.uv.to_vec2() * w;
					for (c, part) in color.iter_mut().zip(v.color.to_array()) { *c += part as f32 * w; }
				}
				let texel = self.texel(uv);
				let [r, g, b, a] = [0, 1, 2, 3].map(|i| color[i] * texel[i] / 255.0);
				let under = &mut pixels[y * width + x];
				let mix = |over: f32, under: u8| (over + under as f32 * (1.0 - a / 255.0)).round() as u8;
				*under = Color32::from_rgb(mix(r, under.r()), mix(g, under.g()), mix(b, under.b()));
			}
		}
	}

	fn texel(&self, uv: Vec2) -> [f32; 4] {
		let [width, height] = self.atlas.size;
		let x = ((uv.x * width as f32) as usize).min(width - 1);
		let y = ((uv.y * height as f32) as usize).min(height - 1);
		self.atlas[(x, y)].to_array().map(f32::from)
	}
}
