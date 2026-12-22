/*

THE MOUTH'S SHAPES

works out how the mouth moves for each sound and stores it, for the plugin to
play back. this is a tool that runs as a test: none of it is in the plugin.
after a change here, store the movements with

	cargo test --lib store_movements -- --ignored

the shapes are fitted to average consonants of recorded speech. a shape is kept
as log-coded coefficients, and moving between two shapes moves the codes in a
straight line: that keeps every shape on the way stable and natural.

*/
use std::f64::consts::{PI, TAU};
use crate::filter::{Coefs, ENGINE_RATE, Filter, SECTIONS, STEP};
use crate::kit::MOVES;

const OCTAVES: f64 = 16.0;			// that a code spans
const CLOSE_ENOUGH: f64 = 0.0005;	// how far a stored movement may be off, as a part
type Peak = (f64, f64, f64);		// Hz, Q before the boost, boost in dB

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
struct Shape {
	codes: [[f64; 4]; SECTIONS],	// poles, then zeros
	gains: [f64; SECTIONS + 1],		// log2, into each section and out of the last
}
impl Shape {
	fn new(lowpass: (f64, f64), peaks: [Peak; SECTIONS - 1]) -> Shape {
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
	fn mix(&self, other: &Shape, part: f64) -> Shape {
		let mut mixed = *self;
		for (row, to) in mixed.codes.iter_mut().zip(&other.codes) {
			for (x, y) in row.iter_mut().zip(to) { *x += part * (y - *x); }
		}
		for (x, y) in mixed.gains.iter_mut().zip(&other.gains) { *x += part * (y - *x); }
		mixed
	}

	fn coefs(&self) -> Coefs {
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
enum Mouth {
	Lips,
	Puff,		// "p"
	Back,		// "k"
	Eff,		// "f"
	Sh,
	Teeth,		// "s"
	Tip,		// "t"
}

type Frame = ((f64, f64), [Peak; 6]);
// in the order of Mouth
const FRAMES: [Frame; 7] = [
	((17000.0, 1.21), [(80.0, 0.4, 3.0), (250.0, 0.4, 18.0), (1430.0, 0.4, -7.0), (5620.0, 0.4, -18.0),
		(14000.0, 1.3, -12.0), (14000.0, 1.3, -12.0)]),
	((17000.0, 2.0), [(110.0, 0.4, -8.0), (440.0, 1.0, 15.0), (1600.0, 1.2, 9.0), (2920.0, 1.7, 4.0),
		(8300.0, 0.4, -25.0), (14000.0, 1.8, -14.0)]),
	((17000.0, 2.2), [(110.0, 0.4, -10.0), (440.0, 1.5, 8.0), (1820.0, 0.9, 13.0), (4340.0, 4.0, 6.0),
		(7010.0, 0.5, -26.0), (14000.0, 1.6, -14.0)]),
	((17000.0, 1.8), [(110.0, 0.4, -8.0), (470.0, 1.0, 8.0), (670.0, 0.4, -10.0), (1500.0, 1.2, 6.0),
		(6640.0, 0.4, -23.0), (13670.0, 1.4, -17.0)]),
	((17000.0, 1.7), [(190.0, 0.4, -13.0), (800.0, 2.4, -8.0), (1200.0, 1.4, -13.0), (3130.0, 1.1, 15.0),
		(6790.0, 4.0, 5.0), (12380.0, 1.0, -18.0)]),
	((17000.0, 1.5), [(100.0, 0.4, -12.0), (260.0, 1.8, -6.0), (900.0, 0.7, -11.0), (2370.0, 0.8, -17.0),
		(3650.0, 2.1, -5.0), (14000.0, 1.4, -16.0)]),
	((17000.0, 1.9), [(100.0, 0.4, -10.0), (300.0, 0.4, -7.0), (1700.0, 2.0, 5.0), (3040.0, 3.6, 3.0),
		(4330.0, 2.3, 7.0), (12400.0, 1.0, -17.0)]),
];

fn vowel(formants: [f64; 4]) -> Shape {
	let [f1, f2, f3, f4] = formants;
	Shape::new((3800.0, 0.7), [(90.0, 0.8, 8.0), (f1, 2.2, 26.0), (f2, 4.5, 26.0), (f3, 6.0, 20.0), (f4, 7.0, 14.0),
		(7000.0, 2.0, -12.0)])
}

// the shapes each movement goes through, by ms from its start, in the order of Move
fn movements() -> [Vec<(f64, Shape)>; MOVES] {
	let at = |ms: f64, mouth: Mouth| {
		let (lowpass, peaks) = FRAMES[mouth as usize];
		(ms, Shape::new(lowpass, peaks))
	};
	let [b, y, uh, ah] = [
		vowel([260.0, 900.0, 2200.0, 3300.0]),
		vowel([290.0, 2200.0, 2850.0, 3600.0]),
		vowel([600.0, 1250.0, 2450.0, 3400.0]),
		vowel([780.0, 1350.0, 2500.0, 3500.0]),
	];
	// how open the jaw is, and how far forward the tongue
	let throat = |jaw: f64, tongue: f64| b.mix(&y, tongue).mix(&uh.mix(&ah, tongue), jaw);
	[
		vec![at(0.0, Mouth::Puff), at(5.0, Mouth::Lips)],
		vec![at(0.0, Mouth::Teeth)],
		vec![at(0.0, Mouth::Back), at(10.0, Mouth::Back), at(26.0, Mouth::Sh)],
		vec![at(0.0, Mouth::Puff), at(4.0, Mouth::Puff), at(14.0, Mouth::Eff)],
		vec![at(0.0, Mouth::Tip), at(4.0, Mouth::Tip), at(12.0, Mouth::Sh)],
		// "b", "y", "ah" and a slow sag
		vec![
			(0.0, throat(0.0, 0.0)),
			(12.0, throat(0.0, 0.15)),
			(42.0, throat(0.05, 1.0)),
			(115.0, throat(1.0, 1.0)),
			(300.0, throat(1.0, 1.0)),
			(900.0, throat(1.0, 0.7)),
		],
		vec![(0.0, throat(0.7, 0.3))],
	]
}

fn shape_at(path: &[(f64, Shape)], ms: f64) -> Shape {
	let after = path.iter().position(|p| p.0 > ms).unwrap_or(path.len());
	if after == path.len() { return path[after - 1].1; }
	let ((t0, a), (t1, b)) = (&path[after - 1], &path[after]);
	a.mix(b, (ms - t0) / (t1 - t0))
}

fn numbers(coefs: &Coefs) -> impl Iterator<Item = f64> { coefs.sections.into_iter().flatten().chain(coefs.gains) }

// every step of a movement, thinned out to those that a straight line doesn't come close to
fn keys(path: &[(f64, Shape)]) -> Vec<(usize, Coefs)> {
	let ms_per_step = STEP as f64 * 1000.0 / ENGINE_RATE;
	let last = (path[path.len() - 1].0 / ms_per_step).ceil() as usize;
	let steps: Vec<Coefs> = (0..=last).map(|i| shape_at(path, i as f64 * ms_per_step).coefs()).collect();
	let is_straight = |from: usize, to: usize| {
		(from + 1..to).all(|i| {
			let line = steps[from].mix(&steps[to], (i - from) as f64 / (to - from) as f64);
			numbers(&line).zip(numbers(&steps[i])).all(|(x, y)| (x - y).abs() <= CLOSE_ENOUGH * y.abs() + 1e-9)
		})
	};
	let mut keys = vec![0];
	for i in 1..=last {
		if i == last || !is_straight(keys[keys.len() - 1], i + 1) { keys.push(i); }
	}
	keys.into_iter().map(|i| (i, steps[i])).collect()
}

fn to_store() -> Vec<u8> {
	let mut bytes = Vec::new();
	for path in movements() {
		let keys = keys(&path);
		bytes.extend((keys.len() as u32).to_le_bytes());
		for (step, coefs) in keys {
			bytes.extend((step as u32).to_le_bytes());
			for x in numbers(&coefs) { bytes.extend((x as f32).to_le_bytes()); }
		}
	}
	bytes
}

#[test]
#[ignore = "writes src/movements.bin"]
fn store_movements() {
	std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/movements.bin"), to_store()).expect("could not write");
}

// but for the last digits, which differ from system to system
#[test]
fn the_stored_movements_are_up_to_date() {
	let (stored, now) = (include_bytes!("movements.bin"), to_store());
	assert_eq!(stored.len(), now.len());
	for (a, b) in stored.as_chunks::<4>().0.iter().zip(now.as_chunks::<4>().0) {
		let (x, y) = (f32::from_le_bytes(*a), f32::from_le_bytes(*b));
		assert!(a == b || (x - y).abs() <= 1e-5 * y.abs(), "{} {}: store them again", x, y);
	}
}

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
