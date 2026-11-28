#!/usr/bin/env python3
"""Rebuild assets/GrandPiano.sf2 from the original FluidR3 3.1 GM SoundFont.

Input SHA-256: 74594e8f4250680adf590507a306655a299935343583256f3b722c48a1bc1cb0
This script is for that file, not a general-purpose SoundFont editor.
"""
import argparse
import hashlib
import struct
from pathlib import Path


def chunks(blob):
    while blob:
        tag, length = struct.unpack_from('<4sI', blob)
        yield tag, blob[8:8 + length]
        blob = blob[8 + length + (length % 2):]


def chunk(tag, data):
    return struct.pack('<4sI', tag, len(data)) + data + b'\0' * (len(data) % 2)


def extract(source):
    if hashlib.sha256(source).hexdigest() != '74594e8f4250680adf590507a306655a299935343583256f3b722c48a1bc1cb0':
        raise SystemExit('Expected the original FluidR3_GM.sf2 from FluidR3 3.1')
    lists = {data[:4]: data[4:] for _, data in chunks(source[12:])}
    data = dict(chunks(lists[b'pdta']))
    formats = dict(phdr='20sHHHIII', pbag='HH', pmod='10s', pgen='HH', inst='20sH',
                   ibag='HH', imod='10s', igen='HH', shdr='20sIIIIIBbHH')
    tables = {name: list(struct.iter_unpack('<' + fmt, data[name.encode()])) for name, fmt in formats.items()}
    pcm = dict(chunks(lists[b'sdta']))[b'smpl']

    index = next(i for i, preset in enumerate(tables['phdr']) if preset[1:3] == (0, 0))
    preset, next_preset = tables['phdr'][index:index + 2]

    def zones(prefix, start, end):
        bags = tables[prefix + 'bag'][start:end + 1]
        start_gen, start_mod = bags[0]
        end_gen, end_mod = bags[-1]
        return ([(g - start_gen, m - start_mod) for g, m in bags],
                tables[prefix + 'gen'][start_gen:end_gen], tables[prefix + 'mod'][start_mod:end_mod])

    pbag, pgen, pmod = zones('p', preset[3], next_preset[3])
    instruments = {value for op, value in pgen if op == 41}
    instrument, = instruments
    inst, next_inst = tables['inst'][instrument:instrument + 2]
    ibag, igen, imod = zones('i', inst[1], next_inst[1])
    samples = sorted({value for op, value in igen if op == 53})
    mapping = {old: new for new, old in enumerate(samples)}
    shdr = []
    sample_data = bytearray()
    for sample in samples:
        name, start, end, loop_start, loop_end, rate, key, correction, link, kind = tables['shdr'][sample]
        delta = len(sample_data) // 2 - start
        sample_data.extend(pcm[2 * start:2 * (end + 46)])
        shdr.append((name, start + delta, end + delta, loop_start + delta, loop_end + delta,
                     rate, key, correction, mapping.get(link, 0), kind))

    exported = dict(
        phdr=[(preset[0], 0, 0, 0, 0, 0, 0), (b'EOP', 0, 0, len(pbag) - 1, 0, 0, 0)],
        pbag=pbag, pgen=[(op, 0 if op == 41 else val) for op, val in pgen] + [(0, 0)],
        pmod=pmod + [(b'',)], inst=[(inst[0], 0), (b'EOI', len(ibag) - 1)],
        ibag=ibag, igen=[(op, mapping[val] if op == 53 else val) for op, val in igen] + [(0, 0)],
        imod=imod + [(b'',)], shdr=shdr + [(b'EOS', 0, 0, 0, 0, 0, 0, 0, 0, 0)],
    )
    pdta = b''.join(chunk(tag.encode(), b''.join(struct.pack('<' + fmt, *row) for row in exported[tag]))
                    for tag, fmt in formats.items())
    return chunk(b'RIFF', b'sfbk' + chunk(b'LIST', b'INFO' + lists[b'INFO'])
                 + chunk(b'LIST', b'sdta' + chunk(b'smpl', sample_data)) + chunk(b'LIST', b'pdta' + pdta))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    args.output.write_bytes(extract(args.source.read_bytes()))


if __name__ == '__main__':
    main()
