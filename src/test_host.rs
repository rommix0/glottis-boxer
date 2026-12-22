/*

A HOST FOR TESTS

takes what the window does to the parameters, as a DAW would, and writes it
down.

*/
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use nice_plug::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
	Begin,
	Set,
	End,
}

#[derive(Default)]
pub struct TestHost {
	pub gestures: Mutex<Vec<(ParamPtr, Gesture)>>,
	pub is_late:  AtomicBool,	// the parameters don't have the new values yet, as while a large block plays
	pub asked:    Mutex<f32>,	// the last value set, normalized
}
impl TestHost {
	pub fn new() -> Arc<TestHost> { Arc::default() }

	fn note(&self, param: ParamPtr, gesture: Gesture) { self.gestures.lock().unwrap().push((param, gesture)); }
}

impl GuiContextInner for TestHost {
	fn plugin_api(&self) -> PluginApi { PluginApi::Clap }
	unsafe fn raw_begin_set_parameter(&self, param: ParamPtr) { self.note(param, Gesture::Begin); }
	unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
		self.note(param, Gesture::Set);
		*self.asked.lock().unwrap() = normalized;
		if self.is_late.load(Ordering::Relaxed) { return; }
		// SAFETY: the tests keep the parameters alive for as long as the host
		unsafe { param._internal_set_normalized_value(normalized) };
	}
	unsafe fn raw_end_set_parameter(&self, param: ParamPtr) { self.note(param, Gesture::End); }
	fn get_state(&self) -> PluginState { unimplemented!() }
	fn set_state(&self, _state: PluginState) { unimplemented!() }
	fn request_restart(&self) {}
}
