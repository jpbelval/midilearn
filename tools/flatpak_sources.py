#!/usr/bin/env python3
"""Refresh the Flatpak's pinned crates from Cargo.lock (requires Python 3.11+)."""
import json
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
with (root / 'Cargo.lock').open('rb') as lock:
    packages = tomllib.load(lock)['package']

sources = []
for package in packages:
    if 'source' not in package:  # Local package
        continue
    if package['source'] != 'registry+https://github.com/rust-lang/crates.io-index':
        raise SystemExit(f"Unsupported dependency source: {package['source']}")
    name, version, checksum = (package[key] for key in ('name', 'version', 'checksum'))
    dest = f'cargo/vendor/{name}-{version}'
    sources.extend([
        {'type': 'archive', 'archive-type': 'tar-gzip', 'dest': dest,
         'url': f'https://static.crates.io/crates/{name}/{name}-{version}.crate', 'sha256': checksum},
        {'type': 'inline', 'dest': dest, 'dest-filename': '.cargo-checksum.json',
         'contents': json.dumps({'package': checksum, 'files': {}})},
    ])
sources.append({'type': 'inline', 'dest': 'cargo', 'dest-filename': 'config.toml', 'contents': '''\
[source.crates-io]
replace-with = "flatpak-vendor"

[source.flatpak-vendor]
directory = "/run/build/midilearn/cargo/vendor"
'''})
out = root / 'packaging' / 'cargo-sources.json'
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps(sources, indent=2) + '\n', encoding='utf-8')
