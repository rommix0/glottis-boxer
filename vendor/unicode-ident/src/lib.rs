/*

IDENTIFIER STAND-IN

which characters may be in a Rust name, for the macros that run while the
plugin is built. close to the real rule, and the same for ASCII.

*/
#![no_std]

pub fn is_xid_start(c: char) -> bool { c.is_alphabetic() }

pub fn is_xid_continue(c: char) -> bool { c.is_alphanumeric() || c == '_' }

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_start_with_a_letter() {
		assert!(is_xid_start('f') && is_xid_start('é'));
		assert!(!is_xid_start('1') && !is_xid_start('_') && !is_xid_start('-'));
		assert!(is_xid_continue('1') && is_xid_continue('_') && !is_xid_continue('-'));
	}
}
