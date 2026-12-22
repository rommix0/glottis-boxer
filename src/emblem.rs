/*

THE EMBLEM

a head in profile inside a diamond, with a microphone at its mouth that breaks
through the frame, all in the text's colour. the head and frame are Glottis
Singer's.
it is drawn from shapes on a 220 by 220 grid, so it is sharp at any scale.
every piece is convex, and pieces overlap so that no seam shows between them.
the frame's stripes are left out: at the window's size they are thinner than a
pixel and only grey the frame.

*/
use egui::{Color32, Painter, Rect, Shape, Stroke, vec2};

type Point = (f32, f32);

const GRID:  f32 = 220.0;
const HALF:  f32 = GRID / 2.0;
const FIELD: f32 = 96.0;		// how far the head reaches: well under the frame, so no seam shows
const FRAME: f32 = 14.0;		// the frame's thickness

// left, top, right, bottom. the head faces right, its steps are the nose, mouth and chin
const HEAD: [[f32; 4]; 6] = [
	[0.0, 0.0, 104.0, 220.0],
	[100.0, 0.0, 120.0, 124.0],
	[115.0, 88.0, 138.0, 114.0],
	[115.0, 110.0, 122.0, 124.0],
	[100.0, 146.0, 124.0, 164.0],
	[100.0, 146.0, 106.0, 220.0],
];
const EYE:   [f32; 4] = [94.0, 56.0, 106.0, 78.0];
const BALL:  Point = (146.0, 136.0);		// the microphone's, the handle points down and right from it
const GAP:   f32 = 6.0;			// kept clear around the microphone

// the emblem, as large as fits in the rect and centred in it. the eye and the gap round the
// microphone are filled with what is under it
pub fn draw(painter: &Painter, rect: Rect, ink: Color32, under: Color32) {
	let scale = rect.width().min(rect.height()) / GRID;
	let place = |points: Vec<Point>| -> Vec<egui::Pos2> {
		points.iter().map(|&(x, y)| rect.center() + vec2(x - HALF, y - HALF) * scale).collect()
	};
	let fill = |points: Vec<Point>, color: Color32| {
		painter.add(Shape::convex_polygon(place(points), color, Stroke::NONE));
	};

	for piece in HEAD {
		fill(within(corners(piece), FIELD), ink);
	}
	fill(corners(EYE), under);
	// the frame, as a line along its middle
	let middle = diamond(HALF - FRAME / 2.0 * std::f32::consts::SQRT_2);
	painter.add(Shape::closed_line(place(middle), Stroke::new(FRAME * scale, ink)));
	for (color, gap) in [(under, GAP), (ink, 0.0)] {
		fill(ball(15.0 + gap), color);
		fill(handle(gap), color);
	}
}

fn ball(radius: f32) -> Vec<Point> {
	let (x, y) = BALL;
	let half = radius * 0.58;
	[(-half, -radius), (half, -radius), (radius, -half), (radius, half), (half, radius), (-half, radius),
		(-radius, half), (-radius, -half)].map(|(dx, dy)| (x + dx, y + dy)).to_vec()
}

// a handle that narrows towards its end, with a gap to each side
fn handle(gap: f32) -> Vec<Point> {
	// so far along it from the ball's middle, and so far to its side
	let at = |along: f32, side: f32| {
		let half_root = std::f32::consts::FRAC_1_SQRT_2;
		(BALL.0 + (along + side) * half_root, BALL.1 + (along - side) * half_root)
	};
	vec![at(19.0, 11.0 + gap), at(62.0, 7.0 + gap), at(62.0, -7.0 - gap), at(19.0, -11.0 - gap)]
}

fn diamond(half: f32) -> Vec<Point> {
	vec![(HALF, HALF - half), (HALF + half, HALF), (HALF, HALF + half), (HALF - half, HALF)]
}

fn corners([left, top, right, bottom]: [f32; 4]) -> Vec<Point> {
	vec![(left, top), (right, top), (right, bottom), (left, bottom)]
}

// the part of a convex polygon inside the diamond, cut off one side at a time
fn within(points: Vec<Point>, half: f32) -> Vec<Point> {
	let mut kept = points;
	for (sx, sy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
		// how far inside this side a point is
		let inside = |(x, y): Point| half - sx * (x - HALF) - sy * (y - HALF);
		let mut cut = Vec::new();
		for i in 0..kept.len() {
			let a = kept[i];
			let b = kept[(i + 1) % kept.len()];
			let (da, db) = (inside(a), inside(b));
			if da >= 0.0 { cut.push(a); }
			// a point on the side is kept above, not cut again
			if da * db < 0.0 {
				let t = da / (da - db);
				cut.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
			}
		}
		kept = cut;
	}
	kept
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_piece_is_cut_to_the_diamond() {
		let inner = corners([100.0, 100.0, 120.0, 120.0]);
		assert_eq!(within(inner.clone(), FIELD), inner);
		// the top left corner of the grid lies outside: the cut runs along the diamond's upper left side
		let cut = within(corners([0.0, 0.0, 110.0, 110.0]), 100.0);
		assert_eq!(cut, vec![(110.0, 10.0), (110.0, 110.0), (10.0, 110.0)]);
	}
}
