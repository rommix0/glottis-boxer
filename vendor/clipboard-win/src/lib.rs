/*

CLIPBOARD STAND-IN

reads and sets the clipboard's text, all the window asks of the crate of this
name.

*/
#![cfg(windows)]
use std::io;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
	CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};

const UNICODE_TEXT: u32 = 13;		// CF_UNICODETEXT

// the open clipboard, closed again when this goes
struct Clipboard;

impl Clipboard {
	fn open() -> io::Result<Clipboard> {
		// SAFETY: no pointers are passed
		unsafe { OpenClipboard(None)? };
		Ok(Clipboard)
	}
}

impl Drop for Clipboard {
	fn drop(&mut self) {
		// SAFETY: it was opened by this thread. nothing is left to do if closing fails
		let _ = unsafe { CloseClipboard() };
	}
}

/// The clipboard's text.
pub fn get_clipboard_string() -> io::Result<String> {
	let _open = Clipboard::open()?;
	// SAFETY: the clipboard is open, and the block is only read before it closes
	unsafe {
		let block = HGLOBAL(GetClipboardData(UNICODE_TEXT)?.0);
		let text = GlobalLock(block) as *const u16;
		if text.is_null() { return Err(io::Error::last_os_error()); }
		let units = std::slice::from_raw_parts(text, GlobalSize(block) / 2);
		let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
		let s = String::from_utf16_lossy(&units[..end]);
		// it reports an error when the lock count reaches 0, which is the aim
		let _ = GlobalUnlock(block);
		Ok(s)
	}
}

/// Put text on the clipboard in place of what is there.
pub fn set_clipboard_string(s: &str) -> io::Result<()> {
	let units: Vec<u16> = s.encode_utf16().chain([0]).collect();
	let _open = Clipboard::open()?;
	// SAFETY: the block has room for every unit, and belongs to the clipboard once SetClipboardData takes it
	unsafe {
		EmptyClipboard()?;
		let block = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)?;
		let to = GlobalLock(block) as *mut u16;
		if to.is_null() {
			let _ = GlobalFree(Some(block));
			return Err(io::Error::last_os_error());
		}
		std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
		let _ = GlobalUnlock(block);
		if let Err(e) = SetClipboardData(UNICODE_TEXT, Some(HANDLE(block.0))) {
			let _ = GlobalFree(Some(block));
			return Err(e.into());
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	// replaces what is on the clipboard: cargo test -- --ignored
	#[test]
	#[ignore]
	fn the_clipboard_gives_back_what_it_was_given() {
		let text = "héllo – la\r\n";
		set_clipboard_string(text).unwrap();
		assert_eq!(get_clipboard_string().unwrap(), text);
	}
}
