/*

GLOTTIS BOXER

a beatboxer to play from a keyboard, as VST3 and CLAP. the keys are those of a
drum kit, and from C2 (key 48) up it says "byah" on the note.

*/
pub mod engine;
pub mod filter;
pub mod kit;
mod about;
mod editor;
mod emblem;
mod look;
mod params;
mod resample;
mod sound;
mod theme;
mod widgets;
#[cfg(test)]
mod mouth;
#[cfg(test)]
mod test_host;
#[cfg(test)]
mod test_screen;

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use nice_plug::midi::Key;
use nice_plug::prelude::*;
use nice_plug_egui::EguiEditor;
use editor::BoxerApp;
use engine::Engine;
use filter::ENGINE_RATE;
use params::{BoxerParams, gain};
use resample::Resampler;

const BEND_ST: f32 = 2.0;		// either way
const HEADROOM: f32 = 0.7;

// between the window and the sound, a bit for each sound
#[derive(Default)]
pub struct Pads {
	pub tapped: AtomicU16,		// in the window, and not played yet
	pub played: AtomicU16,		// and not lit up in the window yet
}

pub struct GlottisBoxer {
	params:    Arc<BoxerParams>,
	pads:      Arc<Pads>,
	engine:    Engine,
	resampler: Resampler,
	rate:      f64,
	bend:      f64,		// semitones
}

impl Default for GlottisBoxer {
	fn default() -> Self {
		GlottisBoxer {
			params: Arc::default(),
			pads: Arc::default(),
			engine: Engine::default(),
			resampler: Resampler::new(ENGINE_RATE),
			rate: ENGINE_RATE,
			bend: 0.0,
		}
	}
}

impl GlottisBoxer {
	fn take(&mut self, event: NoteEvent<()>) {
		match event {
			NoteEvent::NoteOn { key, velocity, .. } => {
				let Some(sound) = number(key).and_then(|key| self.engine.press(key, velocity as f64)) else { return };
				self.pads.played.fetch_or(1 << sound as usize, Ordering::Relaxed);
			}
			NoteEvent::NoteOff { key, .. } | NoteEvent::Choke { key, .. } => {
				if let Some(key) = number(key) { self.engine.let_go(key); }
			}
			NoteEvent::MidiPitchBend { value, .. } => {
				self.bend = ((value * 2.0 - 1.0) * BEND_ST) as f64;
				self.engine.settings.bend = self.bend;
			}
			_ => (),
		}
	}

	fn play_taps(&mut self) {
		let tapped = self.pads.tapped.swap(0, Ordering::Relaxed);
		for sound in kit::ALL {
			if tapped & 1 << sound as usize != 0 { self.engine.tap(sound); }
		}
		self.pads.played.fetch_or(tapped, Ordering::Relaxed);
	}
}

impl Plugin for GlottisBoxer {
	const NAME: &'static str = "Glottis Boxer";
	const VENDOR: &'static str = env!("CARGO_PKG_AUTHORS");
	const URL: &'static str = env!("CARGO_PKG_REPOSITORY");
	const EMAIL: &'static str = "";
	const VERSION: &'static str = env!("CARGO_PKG_VERSION");
	const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
		AudioIOLayout {
			main_input_channels: None,
			main_output_channels: NonZeroU32::new(2),
			..AudioIOLayout::const_default()
		},
	];
	const SAMPLE_ACCURATE_AUTOMATION: bool = true;
	// for the pitch wheel
	const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;

	type Editor = EguiEditor<BoxerApp>;
	type SysExMessage = ();
	type BackgroundTask = ();

	fn params(&self) -> Arc<dyn Params> { self.params.clone() }

	fn editor(&mut self, _executor: AsyncExecutor<Self>) -> Option<EguiEditor<BoxerApp>> {
		editor::create(self.params.clone(), self.pads.clone())
	}

	fn activate(
		&mut self, _layout: &AudioIOLayout, config: &BufferConfig, context: &mut impl ActivateContext<Self>
	) -> bool {
		self.rate = config.sample_rate as f64;
		self.resampler = Resampler::new(self.rate);
		context.set_latency_samples((resample::DELAY as f64 * self.rate / ENGINE_RATE).round() as u32);
		true
	}

	fn reset(&mut self) {
		self.engine.reset();
		self.resampler.clear();
	}

	fn process(
		&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>
	) -> ProcessStatus {
		self.engine.settings = self.params.settings(self.bend);
		self.play_taps();
		let mut next_event = context.next_event();
		for (i, channels) in buffer.iter_samples().enumerate() {
			while let Some(event) = next_event.take_if(|event| event.timing() as usize <= i) {
				self.take(event);
				next_event = context.next_event();
			}
			let y = self.resampler.next(&mut || self.engine.step());
			let y = y * HEADROOM * gain(self.params.volume.smoothed.next());
			for channel in channels { *channel = y; }
		}
		ProcessStatus::KeepAlive
	}
}

// the MIDI number of an event's key
fn number(key: Key) -> Option<u8> {
	match key {
		Key::Number(key) => Some(key),
		_ => None,
	}
}

impl ClapPlugin for GlottisBoxer {
	const CLAP_ID: &'static str = "com.glottis.boxer";
	const CLAP_DESCRIPTION: Option<&'static str> = Some(env!("CARGO_PKG_DESCRIPTION"));
	const CLAP_MANUAL_URL: Option<&'static str> = None;
	const CLAP_SUPPORT_URL: Option<&'static str> = None;
	const CLAP_FEATURES: &'static [ClapFeature] =
		&[ClapFeature::Instrument, ClapFeature::Drum, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

impl Vst3Plugin for GlottisBoxer {
	const VST3_CLASS_ID: [u8; 16] = *b"GlottisBoxerV1__";
	const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
		&[Vst3SubCategory::Instrument, Vst3SubCategory::Drum, Vst3SubCategory::Synth];
}

nice_export_clap!(GlottisBoxer);
nice_export_vst3!(GlottisBoxer);
