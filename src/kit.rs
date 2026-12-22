/*

THE KIT

every sound's recipe: this is the file to tune the sounds in, and mouth.rs the
one for the mouth's shapes. the kick and the pop are fitted to a real
beatboxer, and the rest is by ear. times are in ms. decays are bell-shaped: a
hit holds, then stops short.

*/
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

// how the mouth moves during a sound, stored in movements.bin in this order
pub const MOVES: usize = 7;
#[derive(Clone, Copy)]
pub enum Move {
	Lips,		// "p", and shut
	Teeth,		// "s", held
	Kh,
	Pff,
	Tip,		// "t" into "sh"
	Byah,
	Closing,	// where the mouth goes when a byah is let go
}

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
	pub mouth: Move,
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
	mouth: Move::Lips,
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
			mouth: Move::Lips,
			burst: air(5.0, 0.0, 0.2, 9.0),
			hiss:  air(1.5, 4.0, 4.0, 45.0),
			voice: voice(0.85, 234.0, 89.0, 13.0, 88.0),
			sub:   (0.95, 160.0),
			rough: (3.0, 350.0),
			shelf: 1000.0,
			..PLAIN
		},
		Sound::Pop => Recipe {
			mouth: Move::Lips,
			burst: air(5.0, 0.0, 0.2, 9.0),
			hiss:  air(1.5, 4.0, 4.0, 50.0),
			voice: voice(0.9, 330.0, 225.0, 22.0, 68.0),
			sub:   (0.2, 75.0),
			shelf: 1000.0,
			..PLAIN
		},
		Sound::Closed => Recipe {
			mouth: Move::Teeth,
			hiss:  air(1.7, 0.0, 0.2, 48.0),
			loose: 1.0,
			shelf: 8000.0,
			..PLAIN
		},
		Sound::Open => Recipe {
			mouth: Move::Teeth,
			hiss:  air(1.4, 0.0, 0.2, 130.0),
			loose: 1.0,
			shelf: 8000.0,
			..PLAIN
		},
		Sound::Kh => Recipe {
			mouth: Move::Kh,
			burst: air(2.4, 0.0, 0.2, 10.0),
			hiss:  air(2.8, 8.0, 5.0, 58.0),
			voice: voice(1.1, 330.0, 185.0, 11.0, 40.0),
			sub:   (0.24, 60.0),
			body:  (0.35, 28.0),
			snap:  (12.0, 16.0),
			..PLAIN
		},
		Sound::Pff => Recipe {
			mouth: Move::Pff,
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
			mouth: Move::Lips,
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
			mouth: Move::Lips,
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
			mouth: Move::Tip,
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
			mouth: Move::Lips,
			burst: air(4.0, 0.0, 0.2, 8.0),
			sub:   (0.2, 1.0),
			shelf: 1500.0,
			..PLAIN
		},
	}
}
