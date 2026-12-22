/*

THE ABOUT BOX

the emblem and name at the top left of the window. a click on them opens a box
saying what the plugin is, who made it and where its source is. all of that
comes from Cargo.toml.

*/
use egui::{Align2, Id, Popup, PopupCloseBehavior, Rect, RichText, Sense, Ui, pos2, vec2};
use crate::{emblem, theme};

const EMBLEM:     f32 = 44.0;
const BIG_EMBLEM: f32 = 72.0;
const BOX_WIDTH:  f32 = 280.0;

// the emblem and the name, with the box under them. rect is the bar they sit in
pub fn button(ui: &Ui, rect: Rect) {
	let colors = theme::colors(ui);
	let middle = rect.center().y;
	let mark = Rect::from_center_size(pos2(rect.left() + 38.0, middle), vec2(EMBLEM, EMBLEM));
	emblem::draw(ui.painter(), mark, colors.text, colors.bar);
	let name = pos2(mark.right() + 12.0, middle);
	let name = ui.painter().text(name, Align2::LEFT_CENTER, "GLOTTIS BOXER", theme::bold(20.0), colors.text);
	let r = ui.interact(mark.union(name), Id::new("about button"), Sense::click());
	Popup::menu(&r)
		.id(Id::new("about"))
		.close_behavior(PopupCloseBehavior::CloseOnClickOutside)
		.width(BOX_WIDTH)
		.show(contents);
	r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("About");
}

fn contents(ui: &mut Ui) {
	let colors = theme::colors(ui);
	ui.horizontal(|ui| {
		let (_, place) = ui.allocate_space(vec2(BIG_EMBLEM, BIG_EMBLEM));
		emblem::draw(ui.painter(), place, colors.text, colors.panel);
		ui.vertical(|ui| {
			ui.add_space(14.0);
			ui.label(RichText::new("Glottis Boxer").font(theme::bold(18.0)));
			ui.label(RichText::new(concat!("version ", env!("CARGO_PKG_VERSION"))).color(colors.muted));
		});
	});
	ui.add_space(6.0);
	ui.label(concat!(env!("CARGO_PKG_DESCRIPTION"), "."));
	ui.label(concat!("Made by ", env!("CARGO_PKG_AUTHORS"), "."));
	ui.label(RichText::new(concat!("Licensed under ", env!("CARGO_PKG_LICENSE"))).color(colors.muted));
	ui.add_space(6.0);
	ui.hyperlink_to("Source on GitHub", env!("CARGO_PKG_REPOSITORY"));
}
