"""Load the built plugin the way a DAW does, play it at several rates and check what comes out. Needs NumPy.

usage: python tools/check_plugin.py [out.wav]
"""
import ctypes as c
import sys
import time
import wave
from pathlib import Path

import numpy as np

DIST = Path(__file__).resolve().parent.parent / 'dist'
P, U32, I32, F64, BOOL, STR = c.c_void_p, c.c_uint32, c.c_int32, c.c_double, c.c_bool, c.c_char_p
BLOCK = 512
NOTE_ON, NOTE_OFF = 0, 1


def struct(name, *fields):
    return type(name, (c.Structure,), {'_fields_': list(fields)})


VERSION = U32 * 3
GET = c.CFUNCTYPE(P, P, STR)
CALL = c.CFUNCTYPE(None, P)
ASK = c.CFUNCTYPE(BOOL, P)
Entry = struct('Entry', ('version', VERSION), ('init', c.CFUNCTYPE(BOOL, STR)), ('deinit', c.CFUNCTYPE(None)),
               ('factory', c.CFUNCTYPE(P, STR)))
Factory = struct('Factory', ('count', c.CFUNCTYPE(U32, P)), ('describe', c.CFUNCTYPE(P, P, U32)),
                 ('create', c.CFUNCTYPE(P, P, P, STR)))
Descriptor = struct('Descriptor', ('version', VERSION), ('id', STR), ('name', STR))
Host = struct('Host', ('version', VERSION), ('data', P), ('name', STR), ('vendor', STR), ('url', STR), ('v', STR),
              ('extension', GET), ('restart', CALL), ('process', CALL), ('callback', CALL))
Plugin = struct('Plugin', ('desc', P), ('data', P), ('init', ASK), ('destroy', CALL),
                ('activate', c.CFUNCTYPE(BOOL, P, F64, U32, U32)), ('deactivate', CALL), ('start', ASK), ('stop', CALL),
                ('reset', CALL), ('process', c.CFUNCTYPE(I32, P, P)), ('extension', GET), ('main_thread', CALL))
Audio = struct('Audio', ('data32', P), ('data64', P), ('channels', U32), ('latency', U32), ('constant', c.c_uint64))
Note = struct('Note', ('size', U32), ('time', U32), ('space', c.c_uint16), ('type', c.c_uint16), ('flags', U32),
              ('id', I32), ('port', c.c_int16), ('channel', c.c_int16), ('key', c.c_int16), ('velocity', F64))
Events = struct('Events', ('ctx', P), ('size', c.CFUNCTYPE(U32, P)), ('get', c.CFUNCTYPE(P, P, U32)))
Sink = struct('Sink', ('ctx', P), ('push', c.CFUNCTYPE(BOOL, P, P)))
Process = struct('Process', ('steady', c.c_int64), ('frames', U32), ('transport', P), ('inputs', P), ('outputs', P),
                 ('ins', U32), ('outs', U32), ('events', P), ('sink', P))
Latency = struct('Latency', ('get', c.CFUNCTYPE(U32, P)))
Params = struct('Params', ('count', c.CFUNCTYPE(U32, P)))


def play(library, rate, notes, seconds):
    """notes: (sample, key, velocity), velocity 0 to let go. Returns the left channel, the latency and the load."""
    entry = Entry.in_dll(library, 'clap_entry')
    assert entry.init(str(DIST).encode())
    factory = c.cast(entry.factory(b'clap.plugin-factory'), c.POINTER(Factory))
    assert factory.contents.count(factory) == 1
    about = c.cast(factory.contents.describe(factory, 0), c.POINTER(Descriptor)).contents
    host = Host((1, 2, 0), None, b'check', b'', b'', b'1', GET(lambda *_: None), *(CALL(lambda _: None),) * 3)
    p = c.cast(factory.contents.create(factory, c.addressof(host), about.id), c.POINTER(Plugin))
    f = p.contents
    assert f.init(p) and f.activate(p, rate, 1, BLOCK) and f.start(p)
    latency = c.cast(f.extension(p, b'clap.latency'), c.POINTER(Latency)).contents.get(p)
    assert c.cast(f.extension(p, b'clap.params'), c.POINTER(Params)).contents.count(p) >= 53
    assert f.extension(p, b'clap.gui'), 'no window'
    left, right = np.zeros(BLOCK, np.float32), np.zeros(BLOCK, np.float32)
    channels = (P * 2)(left.ctypes.data, right.ctypes.data)
    audio = Audio(c.addressof(channels), None, 2, 0, 0)
    now = []
    events = Events(None, U32_SIZE(lambda _: len(now)), NOTE_GET(lambda _, i: c.addressof(now[i])))
    sink = Sink(None, PUSH(lambda *_: True))
    out, spent = [], 0
    for start in range(0, int(seconds * rate), BLOCK):
        now[:] = [Note(c.sizeof(Note), at - start, 0, NOTE_ON if v else NOTE_OFF, 0, -1, 0, 0, key, v)
                  for at, key, v in notes if start <= at < start + BLOCK]
        block = Process(start, BLOCK, None, None, c.addressof(audio), 0, 1, c.addressof(events), c.addressof(sink))
        before = time.perf_counter()
        assert f.process(p, c.addressof(block)) != 0, 'process() failed'
        spent += time.perf_counter() - before
        assert np.array_equal(left, right)
        out.append(left.copy())
    f.stop(p), f.deactivate(p), f.destroy(p), entry.deinit()
    return np.concatenate(out), latency, spent / seconds


U32_SIZE, NOTE_GET, PUSH = (Events._fields_[1][1], Events._fields_[2][1], Sink._fields_[1][1])


def beat(rate):
    """Two bars at 96 BPM: a beat, then byahs under it."""
    drums = [(0, 36), (2, 42), (4, 38), (6, 42), (8, 36), (9, 36), (10, 42), (12, 40), (14, 46),
             (16, 36), (18, 42), (20, 38), (22, 42), (29, 47), (30, 45), (31, 41)]
    step = rate * 15 / 96
    notes = [(int(s * step) + 7, key, 100 / 127) for s, key in drums]
    notes += [(int(25.5 * step), 34, 0.7), (int(28.5 * step), 34, 0)]  # a roll into the toms, in place of the byah's end
    return notes + [(int(24 * step), 57, 100 / 127), (int(25.4 * step), 57, 0)]


def main():
    library = c.CDLL(str(DIST / 'Glottis Boxer.clap'))
    for rate in (44100, 48000, 96000):
        hit = 1000
        y, latency, _ = play(library, rate, [(hit, 38, 0.8)], 0.5)
        start = np.argmax(np.abs(y) > 0.02) - latency
        assert abs(start - hit) < 0.0015 * rate, (rate, start)
        assert np.abs(y[: hit]).max() < 1e-6 and np.abs(y[-BLOCK:]).max() < 1e-3
        y, _, load = play(library, rate, beat(rate), 5.5)
        assert np.isfinite(y).all() and 0.3 < np.abs(y).max() < 1
        print('%d Hz: peak %.2f, latency %d samples, %.1f%% of one core' % (rate, np.abs(y).max(), latency, 100 * load))
        if rate == 44100 and len(sys.argv) > 1:
            with wave.open(sys.argv[1], 'wb') as w:
                w.setparams((1, 2, rate, 0, 'NONE', ''))
                w.writeframes((y * 32767).astype('<i2').tobytes())
    vst3 = c.WinDLL(str(DIST / 'Glottis Boxer.vst3/Contents/x86_64-win/Glottis Boxer.vst3'))
    vst3.InitDll()
    vst3.GetPluginFactory.restype = P
    factory = vst3.GetPluginFactory()
    # the fifth function of the factory's table counts the classes in it
    table = c.cast(c.cast(factory, c.POINTER(P))[0], c.POINTER(P))
    assert c.CFUNCTYPE(I32, P)(table[4])(factory) == 1
    print('the VST3 answers with its one instrument')


if __name__ == '__main__':
    main()
