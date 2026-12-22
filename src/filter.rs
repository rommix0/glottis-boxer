/*

THE MOUTH'S FILTER

seven two-pole sections in a row, a lowpass and six peaks. how each mouth moves
is worked out beforehand, in mouth.rs, and stored here as the filter's finished
settings: the plugin only plays them back, with a straight line in between.

*/
use crate::kit::{MOVES, Move};

pub const ENGINE_RATE: f64 = 44100.0;
pub const SECTIONS: usize = 7;
pub const STEP: usize = 16;			// samples between two looks at a movement
const NUMBERS: usize = SECTIONS * 5 + 1;	// in a Coefs
static STORED: &[u8] = include_bytes!("movements.bin");

#[derive(Clone, Copy)]
pub struct Coefs {
	pub sections: [[f64; 4]; SECTIONS],	// of the poles, then of the zeros
	pub gains:    [f64; SECTIONS + 1],	// into each section and out of the last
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

// what the filter is set to at some of a movement's steps
pub struct Movement {
	keys: Vec<(usize, Coefs)>,
}
impl Movement {
	pub fn at(&self, step: usize) -> Coefs {
		let after = self.keys.iter().position(|key| key.0 > step).unwrap_or(self.keys.len());
		let (from, a) = &self.keys[after - 1];
		let Some((to, b)) = self.keys.get(after) else { return *a };
		a.mix(b, (step - from) as f64 / (to - from) as f64)
	}

	// the step at which it has arrived
	pub fn end(&self) -> usize { self.keys[self.keys.len() - 1].0 }
}

// for each, how many keys, and then their steps and numbers
pub struct Movements([Movement; MOVES]);
impl Movements {
	pub fn new() -> Movements {
		let mut words = STORED.as_chunks::<4>().0.iter().copied();
		let mut word = || words.next().expect("a movement is cut short");
		Movements(std::array::from_fn(|_| {
			let count = u32::from_le_bytes(word());
			let key = |_| {
				let step = u32::from_le_bytes(word()) as usize;
				let numbers: [f64; NUMBERS] = std::array::from_fn(|_| f32::from_le_bytes(word()) as f64);
				let sections = std::array::from_fn(|s| std::array::from_fn(|i| numbers[s * 4 + i]));
				(step, Coefs { sections, gains: std::array::from_fn(|i| numbers[SECTIONS * 4 + i]) })
			};
			Movement { keys: (0..count).map(key).collect() }
		}))
	}

	pub fn of(&self, which: Move) -> &Movement { &self.0[which as usize] }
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
