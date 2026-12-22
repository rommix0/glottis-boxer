/*

THE BEATBOXER

plays the kit live. every hit has a mouth of its own, already in shape when it
starts, so nothing has to know what comes next. what sounds of the hit before
is cut short: there is only one mouth.

*/
use std::f64::consts::{PI, TAU};
use crate::filter::{Coefs, ENGINE_RATE, Filter, Shape};
use crate::kit::{Air, Recipe, SOUNDS, Shapes, Sound, Tail, recipe};
use crate::sound::{BUZZES, Noise, Shelf, follow};

const HITS: usize = 8;				// that can sound at once
const PER_MS: f64 = ENGINE_RATE / 1000.0;
const COEF_STEP: usize = 16;		// samples between two looks at the mouth's path
const TOGETHER_MS: f64 = 10.0;		// of keys this close, one mouth plays the lowest: a kick and not its hat
const CUT_MS: f64 = 5.0;
const CUT_LOWS_MS: f64 = 25.0;		// slow enough not to click
const TAPPED_ROLL_MS: f64 = 600.0;
const SHORTEST_ROLL: u32 = 3;		// taps
const NOISE: f64 = 0.35;
const ROOF: f64 = 1.1;				// the tallest peaks are rounded off under this
const QUIET: f64 = 3.5;				// decays after which nothing is heard
const SHORTEST_BYAH_MS: f64 = 130.0;
const TAPPED_BYAH_MS: f64 = 350.0;
const CLOSING_MS: f64 = 130.0;		// how long the mouth takes to shut on a byah

// how a sound is set
#[derive(Clone, Copy, Debug)]
pub struct Setting {
	pub level:  f64,	// gains, as factors
	pub tune:   f64,	// semitones
	pub decay:  f64,	// factor. a roll's speed instead: its taps cut each other short anyway
	pub bright: f64,	// gain over the sound's shelf
	pub weight: f64,	// factor for the sub
}
pub const NEUTRAL: Setting = Setting { level: 1.0, tune: 0.0, decay: 1.0, bright: 1.0, weight: 1.0 };

#[derive(Clone, Copy, Debug)]
pub struct Settings {
	pub sounds:    [Setting; SOUNDS],	// by Sound
	pub humanize:  f64,					// 1 for a person, 0 for a machine
	pub one_mouth: bool,
	pub bend:      f64,					// semitones, for the byah
}
impl Default for Settings {
	fn default() -> Settings {
		Settings { sounds: [NEUTRAL; SOUNDS], humanize: 1.0, one_mouth: true, bend: 0.0 }
	}
}

// the voiced part of a byah: its false vocal folds close every second cycle
struct Throat {
	filter:  Filter,
	from:    Coefs,
	to:      Coefs,
	hz:      f64,
	effort:  f64,
	phase:   f64,		// cycles
	waver:   f64,		// where its slow waver starts
	drift:   f64,		// how unlike the last cycle this one is
	level:   f64,		// of this cycle
	loose:   f64,
	release: Option<f64>,		// ms from the start
	closing: f64,		// ms
}
impl Throat {
	fn new(hz: f64, velocity: f64, closing: f64, loose: f64, shapes: &Shapes, noise: &mut Noise) -> Throat {
		let start = shapes.throat[0].1.coefs();
		Throat {
			filter: Filter::default(),
			from: start,
			to: start,
			hz: hz * (loose * 0.15 * noise.normal() / 12.0).exp2(),
			effort: 0.7 + 0.3 * velocity,
			phase: 0.0,
			waver: noise.even(),
			drift: 0.0,
			level: 1.0,
			loose,
			release: None,
			closing,
		}
	}

	// how far the mouth has shut, 0 to 1
	fn shut(&self, ms: f64) -> f64 {
		self.release.map_or(0.0, |at| ((ms - at) / self.closing).clamp(0.0, 1.0))
	}

	fn shape(&self, ms: f64, shapes: &Shapes) -> Shape {
		let path = &shapes.throat;
		let after = path.iter().position(|p| p.0 > ms).unwrap_or(path.len());
		let shape = if after == path.len() {
			path[after - 1].1
		} else {
			let ((t0, a), (t1, b)) = (&path[after - 1], &path[after]);
			a.mix(b, (ms - t0) / (t1 - t0))
		};
		shape.mix(&shapes.closing, self.shut(ms))
	}

	fn step(&mut self, age: usize, bend: f64, weight: f64, shapes: &Shapes, noise: &mut Noise) -> f64 {
		let ms = age as f64 / PER_MS;
		if age % COEF_STEP == 0 {
			self.from = self.to;
			self.to = self.shape(ms + COEF_STEP as f64 / PER_MS, shapes).coefs();
		}
		let shut = self.shut(ms);
		// scoop up, peak early, settle on the note, and fall away at the end
		let waver = 0.25 * (TAU * (5.1 * ms / 1000.0 + self.waver)).sin();
		let peak = 2.5 * (-((ms - 130.0) / 90.0).powi(2)).exp();
		let bend = bend - 5.0 * (-ms / 45.0).exp() + peak - 4.0 * shut.powf(1.7) + waver;
		let hz = self.hz * (bend / 12.0).exp2() * (1.0 + self.drift);
		let cycle = self.phase.floor();
		self.phase += hz / ENGINE_RATE;
		if self.phase.floor() != cycle {
			self.drift = self.loose * 0.009 * noise.normal().clamp(-3.0, 3.0);
			self.level = 10f64.powf(self.loose * 0.5 * noise.normal() / 20.0);
		}
		let ending = |held: f64, end: f64| held + shut * (end - held);
		// louder is also brighter. the growl bites, eases, and creaks at the end
		let effort = self.effort * ending(follow(&[(0.0, 0.5), (60.0, 1.0), (180.0, 0.8), (600.0, 0.65)], ms), 0.15);
		let growl = ending(follow(&[(0.0, 0.25), (75.0, 0.65), (250.0, 0.4)], ms), 0.75);
		let level = (ms / 12.0).min(1.0) * ending(follow(&[(150.0, 1.0), (600.0, 0.85)], ms), 0.0);
		let buzz = effort * BUZZES.loud.at(self.phase, hz) + (1.0 - effort) * BUZZES.gentle.at(self.phase, hz);
		let breath = 0.05 * noise.normal() * (1.0 + (TAU * self.phase).cos()) * (1.3 - effort);
		let folds = 1.0 + growl * (PI * self.phase).cos();
		let coefs = self.from.mix(&self.to, (age % COEF_STEP) as f64 / COEF_STEP as f64);
		let voice = self.filter.step(1.6 * (buzz * folds * self.level + breath) * level, &coefs);
		1.8 * (voice + weight * (PI * self.phase).sin() * level)
	}
}

struct Hit {
	key:     Option<u8>,		// None when tapped in the window
	sound:   Sound,
	recipe:  Recipe,
	age:     usize,				// samples
	length:  f64,				// ms, for all but a byah
	level:   f64,				// into the mouth
	after:   f64,				// gain after it
	setting: Setting,
	stretch: f64,				// of the hiss
	pitch:   f64,				// factor
	phase:   f64,				// cycles of the voice
	human:   f64,				// how uneven it is, 1 for a person
	astray:  f64,				// semitones off its pitch now, and
	stray_to: f64,				// where it is going
	filter:  Filter,
	from:    Coefs,
	to:      Coefs,
	shelf:   Shelf,
	throat:  Option<Throat>,
	cut:     Option<usize>,		// the age at which another hit took the mouth
}

fn bell(ms: f64, decay: f64) -> f64 { (-(ms / decay).powi(2)).exp() }

fn breath(air: Option<Air>, ms: f64, stretch: f64) -> f64 {
	let Some(air) = air else { return 0.0 };
	if ms < air.start { return 0.0; }
	let since = ms - air.start;
	air.level * (since / air.rise).min(1.0) * bell(since, air.decay * stretch)
}

impl Hit {
	fn shape(&self, ms: f64, shapes: &Shapes) -> Shape {
		let path = self.recipe.mouth;
		let after = path.iter().position(|p| p.0 > ms).unwrap_or(path.len());
		if after == path.len() { return *shapes.mouth(path[after - 1].1); }
		let ((t0, a), (t1, b)) = (path[after - 1], path[after]);
		shapes.mouth(a).mix(shapes.mouth(b), (ms - t0) / (t1 - t0))
	}

	// a sine round the mouth
	fn round(&self, (level, decay): Tail, octave: f64, rise: f64, ms: f64) -> f64 {
		if level == 0.0 { return 0.0; }
		level * (octave * PI * self.phase).sin() * (ms / rise).min(1.0) * bell(ms, decay * self.setting.decay)
	}

	fn step(&mut self, bend: f64, shapes: &Shapes, noise: &mut Noise) -> f64 {
		let ms = self.age as f64 / PER_MS;
		let into = self.age % COEF_STEP;
		// once the mouth has arrived it stays
		let is_moving = self.recipe.mouth.last().is_some_and(|last| ms < last.0 + 1.0);
		if into == 0 {
			self.from = self.to;
			if is_moving { self.to = self.shape(ms + COEF_STEP as f64 / PER_MS, shapes).coefs(); }
		}
		let recipe = &self.recipe;
		let decay = self.setting.decay;
		let mut x = NOISE * noise.normal();
		x *= breath(recipe.burst, ms, 1.0) + breath(recipe.hiss, ms, self.stretch * decay);
		let mut lows = 0.0;
		if let Some(voice) = recipe.voice {
			// lips flap unevenly: the pitch is always on its way to somewhere else
			let (semitones, speed) = self.recipe.rough;
			let stay = (ENGINE_RATE / speed) as usize;
			if semitones > 0.0 && self.age % stay == 0 {
				self.stray_to = self.human * semitones * noise.normal().clamp(-2.5, 2.5);
			}
			self.astray += (self.stray_to - self.astray) * 3.0 / stay as f64;
			let pitch = self.pitch * (self.astray / 12.0).exp2();
			let hz = pitch * (voice.to + (voice.from - voice.to) * (-ms / voice.fall).exp());
			self.phase += hz / ENGINE_RATE;
			x += voice.level * BUZZES.lips.at(self.phase, hz) * (ms / 1.5).min(1.0) * bell(ms, voice.decay * decay);
			lows = self.setting.weight * self.round(recipe.sub, 1.0, 8.0, ms) + self.round(recipe.body, 2.0, 1.0, ms);
		}
		let coefs = if is_moving { self.from.mix(&self.to, into as f64 / COEF_STEP as f64) } else { self.to };
		let snap = 10f64.powf(recipe.snap.0 / 20.0 * bell(ms, recipe.snap.1));
		let mut y = self.filter.step(x * self.level, &coefs) * snap;
		if let Some(throat) = &mut self.throat {
			y += self.level * throat.step(self.age, bend, recipe.sub.0 * self.setting.weight, shapes, noise);
		}
		y = self.shelf.step(y);
		lows *= self.level;
		if let Some(cut) = self.cut {
			let since = (self.age - cut) as f64 / PER_MS;
			y *= (1.0 - since / CUT_MS).max(0.0);
			lows *= 0.5 + 0.5 * (PI * (since / CUT_LOWS_MS).min(1.0)).cos();
		}
		self.age += 1;
		(y + lows) * self.after
	}

	fn is_over(&self) -> bool {
		let ms = self.age as f64 / PER_MS;
		if self.cut.is_some_and(|cut| (self.age - cut) as f64 > CUT_LOWS_MS * PER_MS) { return true; }
		match &self.throat {
			Some(throat) => throat.release.is_some_and(|at| ms > at + throat.closing + 20.0),
			None => ms > self.length,
		}
	}

	fn let_go(&mut self) {
		let ms = self.age as f64 / PER_MS;
		let Some(throat) = &mut self.throat else { return };
		if throat.release.is_none() { throat.release = Some(ms.max(SHORTEST_BYAH_MS)); }
	}
}

// a trill: a hit struck again and again
struct Roll {
	sound:    Sound,
	pitch:    f64,
	velocity: f64,
	key:      Option<u8>,		// None when tapped in the window
	age:      usize,			// samples
	wait:     f64,				// samples until the next tap
	taps:     u32,				// so far
	end:      Option<usize>,	// the age at which it stops
}

pub struct Engine {
	pub settings: Settings,
	shapes: Shapes,
	noise:  Noise,
	hits:   [Option<Hit>; HITS],
	rolls:  [Option<Roll>; 2],		// the lips can roll and the tongue
	last:   Option<(u8, usize)>,	// the key that last struck, and how many samples ago
}
impl Default for Engine {
	fn default() -> Engine {
		// made here, and not in the middle of the first hit
		std::sync::LazyLock::force(&BUZZES);
		Engine {
			settings: Settings::default(),
			shapes: Shapes::new(),
			noise: Noise::new(),
			hits: [const { None }; HITS],
			rolls: [const { None }; 2],
			last: None,
		}
	}
}
impl Engine {
	// silent, and about to play the same takes again
	pub fn reset(&mut self) {
		self.noise = Noise::new();
		self.hits = [const { None }; HITS];
		self.rolls = [const { None }; 2];
		self.last = None;
	}

	// a key goes down. returns the sound it plays, if it does. velocity is 0 to 1
	pub fn press(&mut self, key: u8, velocity: f64) -> Option<Sound> {
		let (sound, pitch) = Sound::on_key(key)?;
		let is_beaten = |(last, age): (u8, usize)| last < key && age as f64 <= TOGETHER_MS * PER_MS;
		if self.settings.one_mouth && self.last.is_some_and(is_beaten) { return None; }
		self.last = Some((key, 0));
		self.start(sound, pitch, velocity, Some(key));
		Some(sound)
	}

	pub fn let_go(&mut self, key: u8) {
		for hit in self.hits.iter_mut().flatten() {
			if hit.key == Some(key) { hit.let_go(); }
		}
		for roll in self.rolls.iter_mut().flatten() {
			if roll.key == Some(key) { roll.end = Some(roll.age); }
		}
	}

	// a sound by itself, at its own pitch
	pub fn tap(&mut self, sound: Sound) {
		const A2: f64 = -24.0;
		let pitch = if sound == Sound::Byah { A2 } else { 0.0 };
		self.start(sound, pitch, 0.8, None);
		for hit in self.hits.iter_mut().flatten() {
			let Some(throat) = &mut hit.throat else { continue };
			if hit.key.is_none() && hit.age == 0 { throat.release = Some(TAPPED_BYAH_MS); }
		}
		for roll in self.rolls.iter_mut().flatten() {
			if roll.key.is_none() && roll.age == 0 { roll.end = Some((TAPPED_ROLL_MS * PER_MS) as usize); }
		}
	}

	fn start(&mut self, sound: Sound, pitch: f64, velocity: f64, key: Option<u8>) {
		if self.settings.one_mouth {
			self.cut(|_| true);
			self.rolls = [const { None }; 2];
		}
		if sound.roll_speed().is_none() { return self.strike(sound, pitch, velocity, key); }
		let place = (sound == Sound::TongueRoll) as usize;
		self.rolls[place] = Some(Roll { sound, pitch, velocity, key, age: 0, wait: 0.0, taps: 0, end: None });
	}

	fn cut(&mut self, is_cut: impl Fn(&Hit) -> bool) {
		for place in &mut self.hits {
			let Some(hit) = place else { continue };
			if hit.cut.is_some() || !is_cut(hit) { continue; }
			hit.cut = Some(hit.age);
			// it has not made a sound yet
			if hit.age == 0 { *place = None; }
		}
	}

	// strike the taps that are due
	fn roll(&mut self) {
		for place in 0..self.rolls.len() {
			let Some(mut roll) = self.rolls[place].take() else { continue };
			if roll.end.is_some_and(|end| roll.age >= end) && roll.taps >= SHORTEST_ROLL { continue; }
			if roll.wait <= 0.0 {
				// it starts with an accent, and every second tap is weaker, as with two sticks
				let accent = match roll.taps {
					0 => 1.15,
					taps if taps % 2 == 0 => 0.95,
					_ => 0.8,
				};
				self.cut(|hit| hit.sound == roll.sound);
				self.strike(roll.sound, roll.pitch, roll.velocity * accent, roll.key);
				let speed = roll.sound.roll_speed().unwrap_or(1.0) * self.settings.sounds[roll.sound as usize].decay;
				let uneven = 0.07 * self.settings.humanize * self.noise.normal().clamp(-2.5, 2.5);
				roll.wait += ENGINE_RATE / speed * (1.0 + uneven);
				roll.taps += 1;
			}
			roll.wait -= 1.0;
			roll.age += 1;
			self.rolls[place] = Some(roll);
		}
	}

	fn strike(&mut self, sound: Sound, pitch: f64, velocity: f64, key: Option<u8>) {
		let hit = self.new_hit(sound, pitch, velocity.clamp(0.0, 1.0), key);
		let age = |hit: &Option<Hit>| hit.as_ref().map_or(usize::MAX, |hit| hit.age);
		// a free place, or else the oldest hit's
		let i = (0..HITS).max_by_key(|&i| age(&self.hits[i])).unwrap_or(0);
		self.hits[i] = Some(hit);
	}

	fn new_hit(&mut self, sound: Sound, pitch: f64, velocity: f64, key: Option<u8>) -> Hit {
		let recipe = recipe(sound);
		let mut setting = self.settings.sounds[sound as usize];
		if sound.roll_speed().is_some() { setting.decay = 1.0; }
		let human = self.settings.humanize;
		let noise = &mut self.noise;
		let loose = human * recipe.loose;
		let level = 10f64.powf(human * noise.normal().clamp(-3.0, 3.0) / 20.0);
		let uneven = 10f64.powf(loose * (1.5 * noise.normal()).clamp(-4.0, 1.5) / 20.0);
		let stretch = (loose * 0.15 * noise.normal().clamp(-3.0, 3.0)).exp();
		let factor = ((pitch + setting.tune) / 12.0).exp2();
		let throat = (sound == Sound::Byah)
			.then(|| Throat::new(440.0 * factor, velocity, CLOSING_MS * setting.decay, human, &self.shapes, noise));
		let tail = |tail: Tail| if tail.0 == 0.0 { 0.0 } else { tail.1 };
		let longest = recipe.voice.map_or(0.0, |voice| voice.decay)
			.max(recipe.hiss.map_or(0.0, |air| air.decay * stretch))
			.max(tail(recipe.sub))
			.max(tail(recipe.body));
		let start = self.shapes.mouth(recipe.mouth[0].1).coefs();
		Hit {
			key,
			sound,
			age: 0,
			length: QUIET * longest * setting.decay + 60.0,
			level,
			// 100 of 127 is the level it was tuned at
			after: uneven * setting.level * (velocity * 1.27).powf(1.5),
			setting,
			stretch,
			pitch: factor,
			phase: 0.0,
			human,
			astray: 0.0,
			stray_to: 0.0,
			filter: Filter::default(),
			from: start,
			to: start,
			shelf: Shelf::new(recipe.shelf, setting.bright),
			throat,
			cut: None,
			recipe,
		}
	}

	// the next sample, at ENGINE_RATE
	pub fn step(&mut self) -> f32 {
		self.roll();
		if let Some((_, age)) = &mut self.last { *age += 1; }
		let mut y = 0.0;
		for place in &mut self.hits {
			let Some(hit) = place else { continue };
			y += hit.step(self.settings.bend, &self.shapes, &mut self.noise);
			if hit.is_over() { *place = None; }
		}
		(y / (1.0 + (y / ROOF).powi(4)).powf(0.25)) as f32
	}
}


#[cfg(test)]
mod tests {
	use super::*;
	use crate::kit::ALL;

	fn play(engine: &mut Engine, ms: f64) -> Vec<f32> { (0..(ms * PER_MS) as usize).map(|_| engine.step()).collect() }

	fn level(x: &[f32]) -> f32 { (x.iter().map(|y| y * y).sum::<f32>() / x.len() as f32).sqrt() }

	#[test]
	fn every_sound_speaks_at_once_and_then_ends() {
		for sound in ALL {
			let mut engine = Engine::default();
			engine.tap(sound);
			let start = play(&mut engine, 30.0);
			assert!(level(&start) > 0.05, "{:?} {}", sound, level(&start));
			play(&mut engine, 1500.0);
			assert!(engine.hits.iter().all(|hit| hit.is_none()), "{:?}", sound);
			assert_eq!(engine.step(), 0.0);
		}
	}

	#[test]
	fn nothing_gets_past_the_roof_at_any_setting() {
		for (decay, bright, tune) in [(0.3, 0.25, -12.0), (3.0, 4.0, 12.0)] {
			let mut engine = Engine::default();
			engine.settings.one_mouth = false;
			engine.settings.humanize = 2.0;
			engine.settings.sounds = [Setting { level: 4.0, tune, decay, bright, weight: 2.0 }; SOUNDS];
			for round in 0..40u32 {
				engine.press((35 + round * 7 % 60) as u8, 1.0);
				for y in play(&mut engine, 60.0) { assert!(y.is_finite() && y.abs() <= ROOF as f32); }
			}
		}
	}

	#[test]
	fn a_kick_cuts_an_open_hat() {
		let after_kick = |one_mouth| {
			let mut engine = Engine::default();
			engine.settings.one_mouth = one_mouth;
			engine.press(46, 0.8);
			play(&mut engine, 60.0);
			engine.press(36, 0.8);
			play(&mut engine, 30.0);
			let x = play(&mut engine, 30.0);
			// what changes from one sample to the next is nearly all hat
			level(&x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>())
		};
		assert!(after_kick(true) < 0.2 * after_kick(false), "{} {}", after_kick(true), after_kick(false));
	}

	#[test]
	fn a_roll_lasts_as_long_as_its_key() {
		for key in [33, 34] {
			let mut engine = Engine::default();
			engine.press(key, 0.8);
			let held = play(&mut engine, 1000.0);
			let taps = engine.rolls.iter().flatten().next().unwrap().taps;
			assert!((18..32).contains(&taps), "{}", taps);
			assert!(level(&held[30000..]) > 0.05);
			engine.let_go(key);
			play(&mut engine, 300.0);
			assert!(engine.rolls.iter().all(|roll| roll.is_none()) && engine.hits.iter().all(|hit| hit.is_none()));
		}
	}

	#[test]
	fn another_hit_stops_a_roll_only_with_one_mouth() {
		for one_mouth in [true, false] {
			let mut engine = Engine::default();
			engine.settings.one_mouth = one_mouth;
			engine.press(34, 0.8);
			play(&mut engine, 200.0);
			engine.press(36, 0.8);
			assert_eq!(engine.rolls.iter().all(|roll| roll.is_none()), one_mouth);
		}
	}

	#[test]
	fn one_mouth_makes_one_sound_at_a_time() {
		const KEYS: [u8; 13] = [33, 34, 36, 37, 38, 40, 41, 42, 45, 46, 47, 50, 60];
		let try_after = |first: u8| {
			for second in KEYS {
				// from the same moment to long after, and at every point of a roll's tap
				for gap in [0.0, 1.0, 3.0, 9.0, 11.0, 30.0, 47.0, 52.0, 93.0, 140.0, 300.0] {
					let mut engine = Engine::default();
					engine.press(first, 0.8);
					play(&mut engine, gap);
					engine.press(second, 0.8);
					play(&mut engine, CUT_LOWS_MS + 2.0);
					let keys: Vec<_> = engine.hits.iter().flatten().filter(|hit| hit.cut.is_none()).map(|hit| hit.key).collect();
					let sounding = engine.hits.iter().flatten().filter(|hit| hit.key != keys[0]).count();
					assert_eq!((keys.len(), sounding), (1, 0), "{} then {} after {} ms: {:?}", first, second, gap, keys);
					assert!(engine.rolls.iter().flatten().all(|roll| roll.key == keys[0]));
				}
			}
		};
		std::thread::scope(|scope| for first in KEYS { scope.spawn(move || try_after(first)); });
	}

	#[test]
	fn a_kick_and_a_hat_on_one_step_are_a_kick() {
		for keys in [[36, 42], [42, 36]] {
			let mut engine = Engine::default();
			let lit = keys.map(|key| engine.press(key, 0.8));
			assert_eq!(engine.hits.iter().flatten().map(|hit| hit.sound).collect::<Vec<_>>(), [Sound::Kick]);
			assert!(lit.contains(&Some(Sound::Kick)));
			engine.settings.one_mouth = false;
			engine.reset();
			for key in keys { engine.press(key, 0.8); }
			assert_eq!(engine.hits.iter().flatten().filter(|hit| hit.cut.is_none()).count(), 2);
		}
	}

	#[test]
	fn a_held_byah_stays_on_its_note_until_let_go() {
		for key in [50, 57, 64] {
			let mut engine = Engine::default();
			engine.settings.humanize = 0.0;
			engine.press(key, 0.8);
			play(&mut engine, 500.0);
			let phase = |engine: &Engine| engine.hits.iter().flatten().next().unwrap().throat.as_ref().unwrap().phase;
			let before = phase(&engine);
			let held = play(&mut engine, 1960.0);		// ten turns of the slow waver
			let hz = (phase(&engine) - before) / 1.96;
			let wanted = 440.0 * ((key as f64 - 12.0 - 69.0) / 12.0).exp2();
			assert!((12.0 * (hz / wanted).log2()).abs() < 0.1, "{} Hz for {}", hz, wanted);
			assert!(level(&held) > 0.1);
			engine.let_go(key);
			play(&mut engine, 200.0);
			assert!(engine.hits.iter().all(|hit| hit.is_none()));
		}
	}

	#[test]
	fn a_kick_can_be_tuned() {
		// by its voice's phase: it is over in too few cycles to count them in the sound
		let settled = |tune| {
			let mut engine = Engine::default();
			engine.settings.humanize = 0.0;
			engine.settings.sounds[Sound::Kick as usize].tune = tune;
			engine.press(36, 0.8);
			play(&mut engine, 80.0);
			let phase = |engine: &Engine| engine.hits.iter().flatten().next().unwrap().phase;
			let before = phase(&engine);
			play(&mut engine, 100.0);
			(phase(&engine) - before) / 0.1
		};
		assert!((settled(12.0) / settled(0.0) - 2.0).abs() < 0.01, "{} {}", settled(12.0), settled(0.0));
	}

	#[test]
	fn a_kick_strays_from_its_pitch_but_not_on_average() {
		let mut engine = Engine::default();
		let mut pitches = Vec::new();
		for _ in 0..200 {
			engine.press(36, 0.8);
			play(&mut engine, 70.0);
			let phase = |engine: &Engine| engine.hits.iter().flatten().find(|hit| hit.cut.is_none()).unwrap().phase;
			for _ in 0..8 {
				let before = phase(&engine);
				play(&mut engine, 10.0);
				pitches.push(12.0 * ((phase(&engine) - before) / 0.01 / 89.0).log2());
			}
		}
		let mean = pitches.iter().sum::<f64>() / pitches.len() as f64;
		let spread = (pitches.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / pitches.len() as f64).sqrt();
		assert!(mean.abs() < 0.3 && (0.5..2.0).contains(&spread), "{} {}", mean, spread);
	}

	#[test]
	fn softer_is_quieter() {
		let loudness = |velocity| {
			let mut engine = Engine::default();
			engine.press(38, velocity);
			level(&play(&mut engine, 60.0))
		};
		assert!(loudness(0.3) < 0.4 * loudness(0.8) && loudness(0.3) > 0.0);
	}

	#[test]
	fn a_reset_brings_the_same_takes_back() {
		let mut engine = Engine::default();
		let mut take = || {
			engine.reset();
			engine.press(42, 0.8);
			play(&mut engine, 50.0)
		};
		assert_eq!(take(), take());
	}
}
