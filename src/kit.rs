/*

THE KIT

every sound's recipe: this is the file to tune the sounds in. the mouth shapes
are fitted to average consonants of recorded speech, the kick and the pop to a
real beatboxer, and the rest is by ear. times are in ms. decays are
bell-shaped: a hit holds, then stops short.

*/
use crate::filter::{Peak, Shape};

pub const SOUNDS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(usize)]
pub enum Sound {
	Kick,
	Pop,
	Closed,
	Open,
	Kh,
	Pff,
	Byah,
	Tom,
	LipRoll,
	TongueRoll,
}
// as the window shows them
pub const ALL: [Sound; SOUNDS] = [
	Sound::Kick, Sound::Kh, Sound::Pff, Sound::Closed, Sound::Open, Sound::Pop, Sound::Tom, Sound::LipRoll,
	Sound::TongueRoll, Sound::Byah,
];

const FIRST_BYAH: u8 = 48;
const BYAH_DOWN: f64 = 12.0;	// it sounds an octave under its keys

impl Sound {
	// the sound on a key, and how far from its own pitch it plays there, in semitones
	pub fn on_key(key: u8) -> Option<(Sound, f64)> {
		match key {
			33 => Some((Sound::LipRoll, 0.0)),
			34 => Some((Sound::TongueRoll, 0.0)),
			35 | 36 => Some((Sound::Kick, 0.0)),
			38 => Some((Sound::Kh, 0.0)),
			40 => Some((Sound::Pff, 0.0)),
			42 | 44 => Some((Sound::Closed, 0.0)),
			46 => Some((Sound::Open, 0.0)),
			37 => Some((Sound::Pop, 0.0)),
			39 => Some((Sound::Pop, 4.0)),
			41 => Some((Sound::Tom, -7.0)),
			43 => Some((Sound::Tom, -4.0)),
			45 => Some((Sound::Tom, 0.0)),
			47 => Some((Sound::Tom, 4.0)),
			FIRST_BYAH..=96 => Some((Sound::Byah, key as f64 - BYAH_DOWN - 69.0)),	// from A440
			_ => None,
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Sound::Kick => "Kick",
			Sound::Pop => "Pop",
			Sound::Closed => "Closed hat",
			Sound::Open => "Open hat",
			Sound::Kh => "Kh snare",
			Sound::Pff => "Pff snare",
			Sound::Byah => "Byah",
			Sound::Tom => "Tom",
			Sound::LipRoll => "Lip roll",
			Sound::TongueRoll => "Tongue roll",
		}
	}

	// taps a second, for a sound that rolls as long as its key is held
	pub fn roll_speed(self) -> Option<f64> {
		match self {
			Sound::LipRoll => Some(22.0),
			Sound::TongueRoll => Some(26.0),
			_ => None,
		}
	}

	pub fn has_pitch(self) -> bool { !matches!(self, Sound::Closed | Sound::Open) }
}

#[derive(Clone, Copy)]
pub enum Mouth {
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

#[derive(Clone, Copy)]
pub struct Air {
	pub level: f64,
	pub start: f64,
	pub rise:  f64,
	pub decay: f64,
}

#[derive(Clone, Copy)]
pub struct Voice {
	pub level:  f64,
	pub from:   f64,		// Hz
	pub to:     f64,
	pub fall:   f64,		// how long it takes to fall
	pub decay:  f64,
}

// a level and a decay
pub type Tail = (f64, f64);

pub struct Recipe {
	pub mouth: &'static [(f64, Mouth)],
	pub burst: Option<Air>,		// where the mouth opens
	pub hiss:  Option<Air>,		// what it opens into
	pub voice: Option<Voice>,
	pub sub:   Tail,			// a sine an octave under the voice, for weight. it and body go round the mouth
	pub body:  Tail,			// a sine at the voice's pitch, for punch
	pub snap:  Tail,			// dB of extra level at the start
	pub rough: (f64, f64),		// semitones the voice's pitch strays, and how many times a second
	pub loose: f64,				// 1 for sounds that vary more from hit to hit
	pub shelf: f64,				// Hz, where its Bright control starts
}

const PLAIN: Recipe = Recipe {
	mouth: &[],
	burst: None,
	hiss:  None,
	voice: None,
	sub:   (0.0, 1.0),
	body:  (0.0, 1.0),
	snap:  (0.0, 1.0),
	rough: (0.0, 1.0),
	loose: 0.0,
	shelf: 3000.0,
};

const fn air(level: f64, start: f64, rise: f64, decay: f64) -> Option<Air> { Some(Air { level, start, rise, decay }) }

const fn voice(level: f64, from: f64, to: f64, fall: f64, decay: f64) -> Option<Voice> {
	Some(Voice { level, from, to, fall, decay })
}

pub const fn recipe(sound: Sound) -> Recipe {
	match sound {
		Sound::Kick => Recipe {
			mouth: &[(0.0, Mouth::Puff), (5.0, Mouth::Lips)],
			burst: air(5.0, 0.0, 0.2, 9.0),
			hiss:  air(1.5, 4.0, 4.0, 45.0),
			voice: voice(0.85, 234.0, 89.0, 13.0, 88.0),
			sub:   (0.95, 160.0),
			rough: (3.0, 350.0),
			shelf: 1000.0,
			..PLAIN
		},
		Sound::Pop => Recipe {
			mouth: &[(0.0, Mouth::Puff), (5.0, Mouth::Lips)],
			burst: air(5.0, 0.0, 0.2, 9.0),
			hiss:  air(1.5, 4.0, 4.0, 50.0),
			voice: voice(0.9, 330.0, 225.0, 22.0, 68.0),
			sub:   (0.2, 75.0),
			shelf: 1000.0,
			..PLAIN
		},
		Sound::Closed => Recipe {
			mouth: &[(0.0, Mouth::Teeth)],
			hiss:  air(1.7, 0.0, 0.2, 48.0),
			loose: 1.0,
			shelf: 8000.0,
			..PLAIN
		},
		Sound::Open => Recipe {
			mouth: &[(0.0, Mouth::Teeth)],
			hiss:  air(1.4, 0.0, 0.2, 130.0),
			loose: 1.0,
			shelf: 8000.0,
			..PLAIN
		},
		Sound::Kh => Recipe {
			mouth: &[(0.0, Mouth::Back), (10.0, Mouth::Back), (26.0, Mouth::Sh)],
			burst: air(2.4, 0.0, 0.2, 10.0),
			hiss:  air(2.8, 8.0, 5.0, 58.0),
			voice: voice(1.1, 330.0, 185.0, 11.0, 40.0),
			sub:   (0.24, 60.0),
			body:  (0.35, 28.0),
			snap:  (12.0, 16.0),
			..PLAIN
		},
		Sound::Pff => Recipe {
			mouth: &[(0.0, Mouth::Puff), (4.0, Mouth::Puff), (14.0, Mouth::Eff)],
			burst: air(2.6, 0.0, 0.2, 9.0),
			hiss:  air(1.5, 4.0, 4.0, 55.0),
			voice: voice(1.0, 300.0, 165.0, 12.0, 40.0),
			sub:   (0.24, 65.0),
			body:  (0.45, 28.0),
			snap:  (12.0, 16.0),
			..PLAIN
		},
		// a skin struck by the lips. the voice is gone early and the pitch never settles: held, it would be a vowel
		Sound::Tom => Recipe {
			mouth: &[(0.0, Mouth::Puff), (5.0, Mouth::Lips)],
			burst: air(5.0, 0.0, 0.2, 8.0),
			hiss:  air(1.2, 4.0, 4.0, 35.0),
			voice: voice(0.8, 255.0, 122.0, 48.0, 65.0),
			sub:   (0.25, 130.0),
			body:  (0.6, 135.0),
			snap:  (6.0, 14.0),
			rough: (1.0, 350.0),
			shelf: 1000.0,
			..PLAIN
		},
		// one flap of the lips
		Sound::LipRoll => Recipe {
			mouth: &[(0.0, Mouth::Puff), (5.0, Mouth::Lips)],
			burst: air(3.5, 0.0, 0.2, 6.0),
			hiss:  air(1.0, 3.0, 3.0, 18.0),
			voice: voice(0.9, 200.0, 98.0, 9.0, 32.0),
			sub:   (0.6, 36.0),
			rough: (2.0, 350.0),
			shelf: 1000.0,
			..PLAIN
		},
		// one tap of the tongue
		Sound::TongueRoll => Recipe {
			mouth: &[(0.0, Mouth::Tip), (4.0, Mouth::Tip), (12.0, Mouth::Sh)],
			burst: air(2.6, 0.0, 0.2, 7.0),
			hiss:  air(2.0, 5.0, 4.0, 20.0),
			voice: voice(0.9, 300.0, 190.0, 8.0, 22.0),
			sub:   (0.15, 24.0),
			body:  (0.35, 18.0),
			snap:  (8.0, 9.0),
			loose: 0.7,
			..PLAIN
		},
		// the lips only: the throat adds the voice
		Sound::Byah => Recipe {
			mouth: &[(0.0, Mouth::Puff), (5.0, Mouth::Lips)],
			burst: air(4.0, 0.0, 0.2, 8.0),
			sub:   (0.2, 1.0),
			shelf: 1500.0,
			..PLAIN
		},
	}
}

// what stays the same between hits, worked out once
pub struct Shapes {
	mouths:    [Shape; FRAMES.len()],
	pub throat: Vec<(f64, Shape)>,	// "b", "y", "ah" and a slow sag, by ms from the start
	pub closing: Shape,				// where the mouth goes when the key is let go
}
impl Shapes {
	pub fn new() -> Shapes {
		let [b, y, uh, ah] = [
			vowel([260.0, 900.0, 2200.0, 3300.0]),
			vowel([290.0, 2200.0, 2850.0, 3600.0]),
			vowel([600.0, 1250.0, 2450.0, 3400.0]),
			vowel([780.0, 1350.0, 2500.0, 3500.0]),
		];
		// how open the jaw is, and how far forward the tongue
		let at = |jaw: f64, tongue: f64| b.mix(&y, tongue).mix(&uh.mix(&ah, tongue), jaw);
		Shapes {
			mouths: FRAMES.map(|(lowpass, peaks)| Shape::new(lowpass, peaks)),
			throat: vec![
				(0.0, at(0.0, 0.0)),
				(12.0, at(0.0, 0.15)),
				(42.0, at(0.05, 1.0)),
				(115.0, at(1.0, 1.0)),
				(300.0, at(1.0, 1.0)),
				(900.0, at(1.0, 0.7)),
			],
			closing: at(0.7, 0.3),
		}
	}

	pub fn mouth(&self, mouth: Mouth) -> &Shape { &self.mouths[mouth as usize] }
}

fn vowel(formants: [f64; 4]) -> Shape {
	let [f1, f2, f3, f4] = formants;
	Shape::new((3800.0, 0.7), [(90.0, 0.8, 8.0), (f1, 2.2, 26.0), (f2, 4.5, 26.0), (f3, 6.0, 20.0), (f4, 7.0, 14.0),
		(7000.0, 2.0, -12.0)])
}
