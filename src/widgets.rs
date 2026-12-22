/*

WIDGETS

the sliders, knobs and buttons of the window. a drag, a step of the wheel and
a double click (back to where it started) each reach the DAW as one
change. shift makes a drag or step finer.

*/
use std::f32::consts::TAU;
use nice_plug::prelude::*;
use egui::{
	Align2, Event, Pos2, Rangef, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use egui::text::{LayoutJob, TextFormat};
use crate::theme;

pub const CONTROL_HEIGHT: f32 = 44.0;
pub const KNOB_HEIGHT:    f32 = 94.0;
const KNOB_TRAVEL: f32 = 200.0;		// points of dragging over a knob's whole range
const WHEEL_STEP:  f32 = 0.02;		// of the range
const FINE:        f32 = 0.1;
const CORNER:      f32 = 8.0;

// what a drag of a control follows
enum Travel {
	Along(Rangef),		// the pointer, along a slider's rail
	UpDown,
}

// let the mouse change a parameter. home is where a double click puts it
fn adjust(ui: &Ui, r: &Response, setter: &ParamSetter, param: &FloatParam, home: f32, travel: Travel) {
	let now = param.unmodulated_normalized_value();
	let is_fine = ui.input(|i| i.modifiers.shift);
	let speed = if is_fine { FINE } else { 1.0 };
	let at_pointer = match &travel {
		Travel::Along(rail) if !is_fine => r.interact_pointer_pos().map(|p| (p.x - rail.min) / rail.span()),
		_ => None,
	};
	let set_once = |value: f32| {
		let value = value.clamp(0.0, 1.0);
		setter.begin_set_parameter(param);
		if value != now { setter.set_parameter_normalized(param, value); }
		setter.end_set_parameter(param);
	};
	if r.double_clicked() { return set_once(param.preview_normalized(home)); }
	if r.clicked() { return at_pointer.map_or((), set_once); }
	if r.drag_started() {
		setter.begin_set_parameter(param);
		ui.data_mut(|d| d.insert_temp(r.id, now));
	}
	if r.dragged() {
		// the parameter can be a few frames late: the DAW hands it the new value with its next block
		let last = ui.data(|d| d.get_temp(r.id)).unwrap_or(now);
		let moved = match &travel {
			Travel::Along(rail) => r.drag_delta().x / rail.span(),
			Travel::UpDown => -r.drag_delta().y / KNOB_TRAVEL,
		};
		let value = at_pointer.unwrap_or(last + moved * speed).clamp(0.0, 1.0);
		if value != last { setter.set_parameter_normalized(param, value); }
		ui.data_mut(|d| d.insert_temp(r.id, value));
	}
	if r.drag_stopped() { setter.end_set_parameter(param); }
	let wheel = if r.hovered() && !r.dragged() { wheel_steps(ui) } else { 0.0 };
	if wheel != 0.0 { set_once(now + wheel * WHEEL_STEP * speed); }
}

fn wheel_steps(ui: &Ui) -> f32 {
	ui.input(|i| {
		let mut steps = 0.0;
		for event in &i.events {
			// with shift held the wheel can arrive as sideways
			if let Event::MouseWheel { delta, .. } = event { steps += (delta.x + delta.y).clamp(-1.0, 1.0); }
		}
		steps
	})
}

fn describe(r: &Response, param: &FloatParam) {
	r.widget_info(|| WidgetInfo::slider(true, param.value() as f64, param.name()));
}

// the rail of a slider, filled from its left end, with its handle
fn rail(ui: &Ui, line: Rect, part: f32, is_hot: bool) {
	let colors = theme::colors(ui);
	let x = line.left() + line.width() * part;
	ui.painter().rect_filled(line, 2.0, colors.track);
	ui.painter().rect_filled(line.with_max_x(x), 2.0, colors.accent);
	ui.painter().circle_filled(pos2(x, line.center().y), if is_hot { 8.0 } else { 7.0 }, colors.accent);
}

// a bare slider for a bar
pub fn small_slider(ui: &Ui, rect: Rect, setter: &ParamSetter, param: &FloatParam, home: f32) {
	let r = ui.interact(rect, ui.id().with(param.name()), Sense::click_and_drag());
	describe(&r, param);
	let line = Rect::from_center_size(rect.center(), vec2(rect.width() - 14.0, 4.0));
	adjust(ui, &r, setter, param, home, Travel::Along(line.x_range()));
	rail(ui, line, param.unmodulated_normalized_value(), r.hovered() || r.dragged());
	r.on_hover_text(param.to_string());
}

// a knob with its label and value, KNOB_HEIGHT tall
pub fn knob(ui: &Ui, rect: Rect, setter: &ParamSetter, param: &FloatParam, label: &str) {
	let colors = theme::colors(ui);
	const RADIUS: f32 = 24.0;
	const START: f32 = 0.375;		// of a turn, clockwise from the right
	const SWEEP: f32 = 0.75;
	let r = ui.interact(rect, ui.id().with(param.name()), Sense::click_and_drag());
	describe(&r, param);
	adjust(ui, &r, setter, param, param.default_plain_value(), Travel::UpDown);
	let center = pos2(rect.center().x, rect.top() + 30.0);
	let part = param.unmodulated_normalized_value();
	let at = |part: f32, radius: f32| {
		let (sin, cos) = ((START + SWEEP * part) * TAU).sin_cos();
		center + radius * vec2(cos, sin)
	};
	let arc = |to: f32| -> Vec<Pos2> { (0..=40).map(|i| at(to * i as f32 / 40.0, RADIUS)).collect() };
	ui.painter().line(arc(1.0), Stroke::new(5.0, colors.track));
	ui.painter().line(arc(part), Stroke::new(5.0, colors.accent));
	let edge = if r.hovered() || r.dragged() { colors.accent } else { colors.knob_edge };
	ui.painter().circle(center, 15.0, colors.knob, Stroke::new(1.0, edge));
	ui.painter().line_segment([at(part, 7.0), at(part, 14.0)], Stroke::new(2.5, colors.pointer));
	let x = rect.center().x;
	ui.painter().text(pos2(x, rect.top() + 60.0), Align2::CENTER_TOP, label, theme::plain(12.0), colors.text_2);
	ui.painter().text(pos2(x, rect.top() + 77.0), Align2::CENTER_TOP, param, theme::mono(12.0), colors.accent_text);
}

// a button's plate. is_on marks a choice that is made
pub fn plate(ui: &Ui, rect: Rect, name: &str, is_on: bool) -> Response {
	let colors = theme::colors(ui);
	let r = ui.interact(rect, ui.id().with(name), Sense::click());
	r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, is_on, name));
	let fill = if is_on { colors.accent_tint } else { colors.control };
	let edge = if is_on {
		colors.accent
	} else if r.hovered() || r.has_focus() {
		colors.muted
	} else {
		colors.edge
	};
	ui.painter().rect(rect, CORNER, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
	r
}

pub fn button(ui: &Ui, rect: Rect, name: &str, is_on: bool) -> Response {
	let colors = theme::colors(ui);
	let r = plate(ui, rect, name, is_on);
	let ink = if is_on { colors.accent_text } else { colors.text };
	ui.painter().text(rect.center(), Align2::CENTER_CENTER, name, theme::plain(13.0), ink);
	r
}

// a parameter that is off or on, as two buttons side by side: names[0] for off, names[1] for on
pub fn switch(ui: &mut Ui, rect: Rect, setter: &ParamSetter, param: &BoolParam, names: [&str; 2]) -> Response {
	let (response, clicked) = buttons(ui, rect, param.name(), &names, param.value() as usize);
	if let Some(i) = clicked { set(setter, param, i == 1); }
	response
}

// buttons side by side, the one at `on` lit. returns which was clicked, if it wasn't lit already
fn buttons(ui: &mut Ui, rect: Rect, group: &str, names: &[&str], on: usize) -> (Response, Option<usize>) {
	let width = (rect.width() + 4.0) / names.len() as f32;
	let mut response = ui.interact(rect, ui.id().with(group), Sense::hover());
	let mut clicked = None;
	for (i, name) in names.iter().enumerate() {
		let left = rect.left() + i as f32 * width;
		let place = Rect::from_min_max(pos2(left, rect.top()), pos2(left + width - 4.0, rect.bottom()));
		// two groups can have a button of the same name
		let pressed = ui.push_id(group, |ui| button(ui, place, name, i == on)).inner;
		if pressed.clicked() && i != on { clicked = Some(i); }
		response = response.union(pressed);
	}
	(response, clicked)
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
	setter.begin_set_parameter(param);
	setter.set_parameter(param, value);
	setter.end_set_parameter(param);
}

// small spaced capitals over a group of controls
pub fn caption(ui: &Ui, at: Pos2, anchor: Align2, text: &str) -> Rect {
	let colors = theme::colors(ui);
	let format = TextFormat { extra_letter_spacing: 1.3, ..TextFormat::simple(theme::bold(11.0), colors.muted) };
	let galley = ui.painter().layout_job(LayoutJob::single_section(text.to_string(), format));
	let rect = anchor.anchor_size(at, galley.size());
	ui.painter().galley(rect.min, galley, colors.muted);
	rect
}
