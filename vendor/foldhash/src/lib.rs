/*

HASHER STAND-IN

what hash maps ask of the crate of this name, over core's own hasher. the
keys are the window's own, so no random seed is needed.

*/
#![no_std]
#![allow(deprecated)]

pub mod fast {
	use core::hash::{BuildHasher, SipHasher};

	#[derive(Clone, Copy, Debug, Default)]
	pub struct RandomState;

	impl BuildHasher for RandomState {
		type Hasher = SipHasher;
		fn build_hasher(&self) -> SipHasher { SipHasher::new() }
	}
}

#[cfg(test)]
mod tests {
	use super::fast::RandomState;
	use core::hash::BuildHasher;

	#[test]
	fn equal_keys_hash_the_same() {
		let (a, b) = (RandomState, RandomState);
		assert_eq!(a.hash_one("la"), b.hash_one("la"));
		assert_ne!(a.hash_one("la"), b.hash_one("lo"));
	}
}
