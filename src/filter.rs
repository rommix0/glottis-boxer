/*

THE MOUTH'S FILTER

seven two-pole sections in a row, a lowpass and six peaks. a mouth shape is
stored as log-coded coefficients, and moving between two shapes moves the codes
in a straight line: that keeps every shape on the way stable and natural.

*/
use std::f64::consts::{PI, TAU};

pub const ENGINE_RATE: f64 = 44100.0;
const SECTIONS: usize = 7;
const OCTAVES: f64 = 16.0;			// that a code spans

pub type Peak = (f64, f64, f64);	// Hz, Q before the boost, boost in dB

// a piecewise-linear log of v, 0 to full, as 0 to 1
fn encode(v: f64, full: f64) -> f64 {
	let u = (v / full).clamp(0.0, 1.0);
	let octave = (u.max(1e-30).log2().floor() + OCTAVES).clamp(0.0, OCTAVES - 1.0);
	let part = if octave > 0.0 { u * (OCTAVES - octave).exp2() - 1.0 } else { u * (OCTAVES - 1.0).exp2() };
	(octave + part) / OCTAVES
}

fn decode(code: f64, full: f64) -> f64 {
	let code = code * OCTAVES;
	let octave = code.floor().clamp(0.0, OCTAVES - 1.0);
	let part = code - octave;
	let power = |exponent: i32| f64::from_bits(((1023 + exponent) as u64) << 52);
	full * if octave > 0.0 { (1.0 + part) * power(octave as i32 - 16) } else { part * power(-15) }
}

// a pair of poles or zeros: squared distance from z = 1, and 1 - radius squared
fn pair(hz: f64, radius: f64) -> [f64; 2] {
	let angle = TAU * hz / ENGINE_RATE;
	[1.0 - 2.0 * radius * angle.cos() + radius * radius, 1.0 - radius * radius]
}

// |1 + a/z + b/z^2| on the unit circle, for a pair
fn magnitude(pair: [f64; 2], angle: f64) -> f64 {
	let (a, b) = (pair[0] + pair[1] - 2.0, 1.0 - pair[1]);
	let re = 1.0 + a * angle.cos() + b * (2.0 * angle).cos();
	let im = a * angle.sin() + b * (2.0 * angle).sin();
	re.hypot(im)
}

#[derive(Clone, Copy)]
pub struct Shape {
	codes: [[f64; 4]; SECTIONS],	// poles, then zeros
	gains: [f64; SECTIONS + 1],		// log2, into each section and out of the last
}
impl Shape {
	pub fn new(lowpass: (f64, f64), peaks: [Peak; SECTIONS - 1]) -> Shape {
		let mut sections = [[0.0; 4]; SECTIONS];
		let [d, c] = pair(lowpass.0, (-PI * lowpass.0 / lowpass.1 / ENGINE_RATE).exp());
		sections[0] = [d, c, 4.0, 0.0];		// both zeros at half the rate
		for (section, (hz, q, db)) in sections[1..].iter_mut().zip(peaks) {
			let width = PI * hz / q / ENGINE_RATE;
			let boost = 10f64.powf(db / 40.0);
			let poles = pair(hz, (-width / boost).exp());
			let zeros = pair(hz, (-width * boost).exp());
			*section = [poles[0], poles[1], zeros[0], zeros[1]];
		}
		let codes = sections.map(|s| [encode(s[0], 4.0), encode(s[1], 1.0), encode(s[2], 4.0), encode(s[3], 1.0)]);
		Shape { codes, gains: balance(&codes) }
	}

	// part of the way from one shape to another
	pub fn mix(&self, other: &Shape, part: f64) -> Shape {
		let mut mixed = *self;
		for (row, to) in mixed.codes.iter_mut().zip(&other.codes) {
			for (x, y) in row.iter_mut().zip(to) { *x += part * (y - *x); }
		}
		for (x, y) in mixed.gains.iter_mut().zip(&other.gains) { *x += part * (y - *x); }
		mixed
	}

	pub fn coefs(&self) -> Coefs {
		Coefs { sections: self.codes.map(linear), gains: self.gains.map(f64::exp2) }
	}
}

fn linear(code: [f64; 4]) -> [f64; 4] {
	[decode(code[0], 4.0), decode(code[1], 1.0), decode(code[2], 4.0), decode(code[3], 1.0)]
}

// gains that bring the loudest frequency to 0 dB inside every section and out of the last
fn balance(codes: &[[f64; 4]; SECTIONS]) -> [f64; SECTIONS + 1] {
	const POINTS: usize = 2000;
	let mut peaks = [0f64; SECTIONS + 1];
	for i in 0..POINTS {
		let hz = 20.0 * (ENGINE_RATE / 2.01 / 20.0).powf(i as f64 / (POINTS - 1) as f64);
		let angle = TAU * hz / ENGINE_RATE;
		let mut level = 1.0;
		for (s, code) in codes.iter().enumerate() {
			let [d, c, zero_d, zero_c] = linear(*code);
			let state = if s == 0 { d } else { 1.0 } / magnitude([d, c], angle);
			peaks[s] = peaks[s].max(level * state);
			level *= state * magnitude([zero_d, zero_c], angle);
		}
		peaks[SECTIONS] = peaks[SECTIONS].max(level);
	}
	let mut gains = [0.0; SECTIONS + 1];
	let mut before = 0.0;
	for (gain, peak) in gains.iter_mut().zip(peaks) {
		let total = -peak.log2();
		*gain = total - before;
		before = total;
	}
	gains
}

#[derive(Clone, Copy)]
pub struct Coefs {
	sections: [[f64; 4]; SECTIONS],
	gains:    [f64; SECTIONS + 1],
}
impl Coefs {
	// a straight line between two stable filters is stable all the way
	pub fn mix(&self, other: &Coefs, part: f64) -> Coefs {
		let mut mixed = *self;
		for (row, to) in mixed.sections.iter_mut().zip(&other.sections) {
			for (x, y) in row.iter_mut().zip(to) { *x += part * (y - *x); }
		}
		for (x, y) in mixed.gains.iter_mut().zip(&other.gains) { *x += part * (y - *x); }
		mixed
	}
}

#[derive(Clone, Copy, Default)]
pub struct Filter {
	memory: [[f64; 2]; SECTIONS],
}
impl Filter {
	pub fn step(&mut self, x: f64, k: &Coefs) -> f64 {
		let mut x = x;
		for (s, ([d, c, zero_d, zero_c], [z1, z2])) in k.sections.iter().zip(&mut self.memory).enumerate() {
			let input = x * k.gains[s];
			// the lowpass is built to pass 0 Hz at full level
			let (direct, p1, p2) = if s == 0 { (0.0, *z1 - input, *z2 - input) } else { (input, *z1, *z2) };
			let v = direct - (d + c) * p1 + c * p2;
			x = v + (zero_d + zero_c) * *z1 - zero_c * *z2;
			// overloading rounds off in the memory, as a hard hit in a small mouth does
			(*z1, *z2) = ((v + 2.0 * *z1 - *z2).clamp(-1.0, 1.0), *z1);
		}
		x * k.gains[SECTIONS]
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn codes_survive_the_round_trip() {
		for v in [0.0, 1e-5, 0.001, 0.3, 1.0, 3.999, 4.0] {
			assert!((decode(encode(v, 4.0), 4.0) - v).abs() < 1e-12, "{}", v);
		}
	}

	#[test]
	fn a_peak_is_where_it_was_asked_for() {
		let flat = (5000.0, 1.0, 0.0);
		let shape = Shape::new((17000.0, 0.8), [(1000.0, 3.0, 24.0), flat, flat, flat, flat, flat]);
		let coefs = shape.coefs();
		let level = |hz: f64| {
			let mut filter = Filter::default();
			let mut sum = 0.0;
			for i in 0..20000 {
				let y = filter.step(0.1 * (TAU * hz * i as f64 / ENGINE_RATE).sin(), &coefs);
				if i >= 10000 { sum += y * y; }
			}
			(sum / 10000.0 * 2.0).sqrt() / 0.1
		};
		assert!((level(1000.0) - 1.0).abs() < 0.05, "{}", level(1000.0));
		assert!(level(200.0) < 0.15 && level(5000.0) < 0.15);
	}
}
