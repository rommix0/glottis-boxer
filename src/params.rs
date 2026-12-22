/*

THE PARAMETERS

the same five controls for every sound, and a few for all of them. a hit takes
its sound's settings as it starts.

*/
use std::sync::Mutex;
use nice_plug::prelude::*;
use crate::engine::{Setting, Settings};
use crate::kit::Sound;

const SMOOTH_MS: f32 = 10.0;
const MIN_DB:    f32 = -40.0;	// and silence from here down

#[derive(Params)]
pub struct SoundParams {
	#[id = "level"]
	pub level:  FloatParam,
	#[id = "tune"]
	pub tune:   FloatParam,
	#[id = "decay"]
	pub decay:  FloatParam,
	#[id = "bright"]
	pub bright: FloatParam,
	#[id = "weight"]
	pub weight: FloatParam,
}

fn control(name: String, default: f32, min: f32, max: f32, unit: &'static str, digits: usize) -> FloatParam {
	FloatParam::new(name, default, FloatRange::Linear { min, max })
		.with_unit(unit)
		.with_value_to_string(formatters::v2s_f32_rounded(digits))
}

impl SoundParams {
	fn new(sound: Sound) -> SoundParams {
		let name = |control: &str| format!("{} {}", sound.name(), control);
		let mut tune = control(name("tune"), 0.0, -12.0, 12.0, " st", 1);
		// the taps of a roll cut each other short, so it has a speed in place of a decay
		let length = if sound.roll_speed().is_some() { "speed" } else { "decay" };
		let mut weight = control(name("weight"), 100.0, 0.0, 200.0, " %", 0);
		// a hat is all hiss
		if !sound.has_pitch() { (tune, weight) = (tune.hide().non_automatable(), weight.hide().non_automatable()); }
		SoundParams {
			level: control(name("level"), 0.0, MIN_DB, 12.0, " dB", 1),
			tune,
			decay: control(name(length), 100.0, 30.0, 300.0, " %", 0),
			bright: control(name("bright"), 0.0, -12.0, 12.0, " dB", 1),
			weight,
		}
	}

	fn setting(&self) -> Setting {
		Setting {
			level: gain(self.level.value()) as f64,
			tune: self.tune.value() as f64,
			decay: self.decay.value() as f64 / 100.0,
			bright: util::db_to_gain(self.bright.value()) as f64,
			weight: self.weight.value() as f64 / 100.0,
		}
	}
}

#[derive(Params)]
pub struct BoxerParams {
	#[persist = "window"]
	pub window: Mutex<Option<(f32, f32)>>,	// the window's width and height as it was left, 1 for as it first opens
	#[nested(id_prefix = "kick", group = "Kick")]
	pub kick:   SoundParams,
	#[nested(id_prefix = "pop", group = "Pop")]
	pub pop:    SoundParams,
	#[nested(id_prefix = "closed", group = "Closed hat")]
	pub closed: SoundParams,
	#[nested(id_prefix = "open", group = "Open hat")]
	pub open:   SoundParams,
	#[nested(id_prefix = "kh", group = "Kh snare")]
	pub kh:     SoundParams,
	#[nested(id_prefix = "pff", group = "Pff snare")]
	pub pff:    SoundParams,
	#[nested(id_prefix = "byah", group = "Byah")]
	pub byah:   SoundParams,
	#[nested(id_prefix = "tom", group = "Tom")]
	pub tom:    SoundParams,
	#[nested(id_prefix = "lip_roll", group = "Lip roll")]
	pub lip_roll:    SoundParams,
	#[nested(id_prefix = "tongue_roll", group = "Tongue roll")]
	pub tongue_roll: SoundParams,
	#[id = "humanize"]
	pub humanize:  FloatParam,	// how much hits differ
	#[id = "one_mouth"]
	pub one_mouth: BoolParam,	// a hit cuts the one before it
	#[id = "volume"]
	pub volume:    FloatParam,
}

impl Default for BoxerParams {
	fn default() -> BoxerParams {
		BoxerParams {
			window: Mutex::new(None),
			kick:   SoundParams::new(Sound::Kick),
			pop:    SoundParams::new(Sound::Pop),
			closed: SoundParams::new(Sound::Closed),
			open:   SoundParams::new(Sound::Open),
			kh:     SoundParams::new(Sound::Kh),
			pff:    SoundParams::new(Sound::Pff),
			byah:   SoundParams::new(Sound::Byah),
			tom:    SoundParams::new(Sound::Tom),
			lip_roll:    SoundParams::new(Sound::LipRoll),
			tongue_roll: SoundParams::new(Sound::TongueRoll),
			humanize:  control("Humanize".into(), 100.0, 0.0, 200.0, " %", 0),
			one_mouth: BoolParam::new("One mouth", true),
			volume: control("Out volume".into(), 0.0, MIN_DB, 6.0, " dB", 1)
				.with_smoother(SmoothingStyle::Linear(SMOOTH_MS)),
		}
	}
}

impl BoxerParams {
	pub fn sound(&self, sound: Sound) -> &SoundParams {
		match sound {
			Sound::Kick => &self.kick,
			Sound::Pop => &self.pop,
			Sound::Closed => &self.closed,
			Sound::Open => &self.open,
			Sound::Kh => &self.kh,
			Sound::Pff => &self.pff,
			Sound::Byah => &self.byah,
			Sound::Tom => &self.tom,
			Sound::LipRoll => &self.lip_roll,
			Sound::TongueRoll => &self.tongue_roll,
		}
	}

	pub fn settings(&self, bend: f64) -> Settings {
		let mut settings = Settings {
			humanize: self.humanize.value() as f64 / 100.0,
			one_mouth: self.one_mouth.value(),
			bend,
			..Settings::default()
		};
		for sound in crate::kit::ALL { settings.sounds[sound as usize] = self.sound(sound).setting(); }
		settings
	}
}

pub fn gain(db: f32) -> f32 { if db <= MIN_DB { 0.0 } else { util::db_to_gain(db) } }

#[cfg(test)]
mod tests {
	use super::*;
	use crate::engine::NEUTRAL;
	use crate::kit::SOUNDS;

	#[test]
	fn the_defaults_leave_every_sound_as_it_was_tuned() {
		let settings = BoxerParams::default().settings(0.0);
		for setting in settings.sounds { assert_eq!(format!("{:?}", setting), format!("{:?}", NEUTRAL)); }
	}

	#[test]
	fn every_parameter_has_its_own_id_and_name() {
		let params = BoxerParams::default();
		let map = params.param_map();
		let ids: std::collections::HashSet<_> = map.iter().map(|(id, _, _)| id.clone()).collect();
		// SAFETY: params is alive
		let names: std::collections::HashSet<_> = map.iter().map(|(_, p, _)| unsafe { p.name() }.to_string()).collect();
		assert_eq!((ids.len(), names.len()), (5 * SOUNDS + 3, 5 * SOUNDS + 3));
	}
}
