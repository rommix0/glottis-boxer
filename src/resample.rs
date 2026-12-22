/*

RESAMPLER

the engine plays at 44100 Hz; this reads it at any other rate, through a
windowed sinc. at 44100 Hz the samples pass untouched, as late as at any other.

*/

use std::f64::consts::PI;
use crate::filter::ENGINE_RATE;

const TAPS:    usize = 32;
const BEFORE: usize = TAPS / 2 - 1;	// samples read before the one wanted
pub const DELAY: usize = TAPS - 1 - BEFORE;	// samples in that a sample out is behind
const PHASES:  usize = 256;			// rows between two samples, read between the two nearest
const CUTOFF:  f64 = 0.92;			// of half the lower rate: the window's slope ends where the images start
const KAISER_BETA: f64 = 8.0;		// images 80 dB down

// the window's Bessel function
fn bessel_i0(x: f64) -> f64 {
	let mut term = 1.0;
	let mut sum = 1.0;
	for k in 1..30 {
		term *= (x / (2.0 * k as f64)).powi(2);
		sum += term;
	}
	sum
}

// the weights for a point this far (0 to 1) past the sample it is after
fn row(past: f64, cutoff: f64) -> [f32; TAPS] {
	let mut weights = [0.0; TAPS];
	for (i, w) in weights.iter_mut().enumerate() {
		let x = i as f64 - BEFORE as f64 - past;
		let sinc = if x == 0.0 { 1.0 } else { (PI * cutoff * x).sin() / (PI * cutoff * x) };
		let edge = (2.0 * x / TAPS as f64).powi(2).min(1.0);
		*w = sinc * bessel_i0(KAISER_BETA * (1.0 - edge).sqrt());
	}
	let sum: f64 = weights.iter().sum();
	weights.map(|w| (w / sum) as f32)
}

pub struct Resampler {
	rows:    Vec<[f32; TAPS]>,	// none when the rates are the same
	step:    f64,				// samples in per sample out
	at:      f64,				// the next sample's place in the ones in
	history: [f32; 2 * TAPS],	// the samples around it, written twice so any TAPS of them are in one piece
	newest:  usize,
}
impl Resampler {
	pub fn new(out_rate: f64) -> Resampler {
		let cutoff = CUTOFF * (out_rate / ENGINE_RATE).min(1.0);
		let rows = if out_rate == ENGINE_RATE {
			Vec::new()
		} else {
			(0..=PHASES).map(|i| row(i as f64 / PHASES as f64, cutoff)).collect()
		};
		Resampler { rows, step: ENGINE_RATE / out_rate, at: 0.0, history: [0.0; 2 * TAPS], newest: 0 }
	}

	// forget what was played
	pub fn clear(&mut self) { self.history.fill(0.0); }

	fn push(&mut self, x: f32) {
		self.newest = (self.newest + 1) % TAPS;
		self.history[self.newest] = x;
		self.history[self.newest + TAPS] = x;
	}

	// the next sample out, taking in what the one after needs
	pub fn next(&mut self, next: &mut impl FnMut() -> f32) -> f32 {
		let around = &self.history[self.newest + 1..=self.newest + TAPS];
		let whole = self.at.floor();
		let y = if self.rows.is_empty() { around[BEFORE] } else { self.between(around, self.at - whole) };
		self.at += self.step;
		for _ in 0..(self.at.floor() - whole) as usize { self.push(next()); }
		// only the place between two samples matters: kept small, it stays exact however long it plays
		self.at = self.at.fract();
		y
	}

	fn between(&self, around: &[f32], past: f64) -> f32 {
		let phase = past * PHASES as f64;
		let k = (phase as usize).min(PHASES - 1);
		let part = (phase - k as f64) as f32;
		let mut y = 0.0;
		for ((x, a), b) in around.iter().zip(&self.rows[k]).zip(&self.rows[k + 1]) { y += x * (a + part * (b - a)); }
		y
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::f64::consts::TAU;

	#[test]
	fn a_tone_survives_resampling() {
		for rate in [ENGINE_RATE, 48000.0, 96000.0] {
			let mut resampler = Resampler::new(rate);
			let mut fed = 0;
			let mut next = || {
				fed += 1;
				(TAU * 1000.0 * fed as f64 / ENGINE_RATE).sin() as f32
			};
			let mut error = 0.0;
			for i in 0..9600 {
				let y = resampler.next(&mut next) as f64;
				if i < 200 { continue; }
				let late = DELAY as f64 / ENGINE_RATE;
				error += (y - (TAU * 1000.0 * (i as f64 / rate - late)).sin()).powi(2);
			}
			let db = 10.0 * (error / 9400.0 / 0.5).log10();
			assert!(db < -60.0, "{} dB of error at {}", db, rate);
		}
	}
}
