// writes a pattern to a wav: cargo run --release --example render -- out.wav "B.t.K.t." [bpm] [humanize]
// one character per 16th: B kick, K and P snares, t and s hats, a comma a soft t, d pop, 1 to 4 toms,
// u, v and w byahs going up, r tongue roll and b lip roll (- holds these), . rest
use glottis_boxer::engine::Engine;

fn key_of(sound: char) -> Option<u8> {
	Some(match sound {
		'B' => 36,
		'K' => 38,
		'P' => 40,
		't' | ',' => 42,
		's' => 46,
		'd' => 37,
		'1' => 41,
		'2' => 43,
		'3' => 45,
		'4' => 47,
		'b' => 33,
		'r' => 34,
		'u' => 52,
		'v' => 55,
		'w' => 57,
		_ => return None,
	})
}

fn main() {
	let args: Vec<String> = std::env::args().collect();
	let number = |i: usize, default: f64| args.get(i).map_or(default, |x| x.parse().expect("not a number"));
	let (path, pattern) = (args.get(1).expect("out.wav"), args.get(2).expect("a pattern"));
	let step = (44100.0 * 15.0 / number(3, 96.0)) as usize;
	let mut engine = Engine::default();
	engine.settings.humanize = number(4, 1.0);
	let mut samples = Vec::new();
	let mut held = None;
	let steps = pattern.chars().filter(|c| !c.is_whitespace() && *c != '|').chain("....".chars());
	for c in steps {
		if c != '-' { held.take().inspect(|&key| engine.let_go(key)); }
		if let Some(key) = key_of(c) {
			engine.press(key, if c == ',' { 0.4 } else { 100.0 / 127.0 });
			held = Some(key);
		}
		samples.extend((0..step).map(|_| engine.step()));
	}
	let bytes: Vec<u8> = samples.iter().flat_map(|x| ((x * 0.8 * 32767.0) as i16).to_le_bytes()).collect();
	let mut wav = b"RIFF".to_vec();
	wav.extend((36 + bytes.len() as u32).to_le_bytes());
	wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
	wav.extend(44100u32.to_le_bytes());
	wav.extend(88200u32.to_le_bytes());
	wav.extend(b"\x02\0\x10\0data");
	wav.extend((bytes.len() as u32).to_le_bytes());
	wav.extend(bytes);
	std::fs::write(path, wav).expect("could not write");
}
