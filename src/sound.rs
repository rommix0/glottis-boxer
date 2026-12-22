/*

RAW SOUND

what goes into the mouth: noise for breath, and a buzz whose harmonics stop
short of half the rate.

*/
use std::f64::consts::TAU;
use std::sync::LazyLock;
use crate::filter::ENGINE_RATE;

#[derive(Clone)]
pub struct Noise {
	state: u64,
}
impl Noise {
	pub fn new() -> Noise { Noise { state: 0x9e37_79b9_7f4a_7c15 } }

	// 0 to 1, never 0
	pub fn even(&mut self) -> f64 {
		self.state ^= self.state << 13;
		self.state ^= self.state >> 7;
		self.state ^= self.state << 17;
		((self.state >> 11) + 1) as f64 / (1u64 << 53) as f64
	}

	// bell-shaped, one standard deviation wide
	pub fn normal(&mut self) -> f64 { (-2.0 * self.even().ln()).sqrt() * (TAU * self.even()).cos() }
}

const TABLE: usize = 8192;
const TOP_HZ: f64 = 18000.0;
const HARMONICS: [usize; 11] = [8, 11, 16, 23, 32, 45, 64, 91, 128, 181, 256];

// one cycle at each number of harmonics, harmonic k at k^-tilt
pub struct Buzz {
	cycles: Vec<Vec<f32>>,
}
impl Buzz {
	fn new(tilt: f64) -> Buzz {
		let sine: Vec<f64> = (0..TABLE).map(|i| (TAU * i as f64 / TABLE as f64).sin()).collect();
		let mut sum = vec![0.0; TABLE];
		let mut cycles = Vec::new();
		let mut done = 0;
		for count in HARMONICS {
			for k in done + 1..=count {
				let level = (k as f64).powf(-tilt);
				for (i, x) in sum.iter_mut().enumerate() { *x += level * sine[i * k % TABLE]; }
			}
			done = count;
			cycles.push(sum.iter().chain(&sum[..1]).map(|&x| x as f32).collect());
		}
		Buzz { cycles }
	}

	// the value this far into the cycle, for a buzz of this pitch
	pub fn at(&self, phase: f64, hz: f64) -> f64 {
		let fits = HARMONICS.iter().rposition(|&count| count as f64 * hz <= TOP_HZ).unwrap_or(0);
		let place = phase.fract() * TABLE as f64;
		let i = (place as usize).min(TABLE - 1);
		let (a, b) = (self.cycles[fits][i] as f64, self.cycles[fits][i + 1] as f64);
		a + (place - i as f64) * (b - a)
	}
}

pub struct Buzzes {
	pub lips:   Buzz,
	pub loud:   Buzz,		// a throat pushed hard, and
	pub gentle: Buzz,		// one at ease
}
pub static BUZZES: LazyLock<Buzzes> =
	LazyLock::new(|| Buzzes { lips: Buzz::new(1.2), loud: Buzz::new(0.7), gentle: Buzz::new(1.5) });

// raises or lowers everything above a frequency
#[derive(Clone, Copy)]
pub struct Shelf {
	pull: f64,
	gain: f64,
	low:  f64,
}
impl Shelf {
	pub fn new(hz: f64, gain: f64) -> Shelf { Shelf { pull: 1.0 - (-TAU * hz / ENGINE_RATE).exp(), gain, low: 0.0 } }

	pub fn step(&mut self, x: f64) -> f64 {
		self.low += self.pull * (x - self.low);
		self.low + self.gain * (x - self.low)
	}
}

// a line through (x, y) points, level outside them
pub fn follow(points: &[(f64, f64)], x: f64) -> f64 {
	let after = points.iter().position(|p| p.0 > x).unwrap_or(points.len());
	if after == 0 { return points[0].1; }
	if after == points.len() { return points[after - 1].1; }
	let ((x0, y0), (x1, y1)) = (points[after - 1], points[after]);
	y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}
