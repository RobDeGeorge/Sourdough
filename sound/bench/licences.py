#!/usr/bin/env python3
"""Writes THIRD-PARTY-RUST.txt: the notices of every crate that ends up in web/bench.wasm, and in the game. Run it after a change of dependencies; ./build does."""
import json, pathlib, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
TARGET = 'wasm32-unknown-unknown'
meta = json.loads(subprocess.run(['cargo', 'metadata', '--format-version', '1', '--locked', '--filter-platform', TARGET], cwd=HERE / 'core', check=True, capture_output=True, text=True).stdout)
packages, nodes = {p['id']: p for p in meta['packages']}, {n['id']: n for n in meta['resolve']['nodes']}
makes_code = lambda p: any('proc-macro' in t['kind'] for t in p['targets'])

# What is linked in: normal dependencies only. Macros run while building and leave nothing of themselves.
root, found, todo = meta['resolve']['root'], set(), [meta['resolve']['root']]
while todo:
    for d in nodes[todo.pop()]['deps']:
        if d['pkg'] not in found and any(k['kind'] is None for k in d['dep_kinds']) and not makes_code(packages[d['pkg']]):
            found.add(d['pkg'])
            todo.append(d['pkg'])

out = ['Notices for what web/bench.wasm contains besides our own code. Written by licences.py; do not edit.',
       'Where a crate offers a choice of licences, it is used under the MIT licence.', '']
for p in sorted((packages[i] for i in found), key=lambda p: p['name']):
    folder = pathlib.Path(p['manifest_path']).parent
    text = next((folder / n for n in ('LICENSE-MIT', 'LICENSE.txt', 'LICENSE', 'LICENSE.md') if (folder / n).exists()), None)
    if text is None or 'MIT' not in (p['license'] or ''):
        sys.exit(f"{p['name']}: no MIT licence found ({p['license']}); look at it by hand")
    out += ['=' * 100, f"{p['name']} {p['version']}, {p['repository']}", f"Licence as stated: {p['license']}", '=' * 100, text.read_text().strip(), '']
out += ['=' * 100, "Rust's standard library, https://github.com/rust-lang/rust, with what it is built from (among it compiler-builtins, dlmalloc and hashbrown)", 'Licence as stated: MIT OR Apache-2.0', '=' * 100,
        'Copyright (c) The Rust Project Contributors', '', (HERE / 'mit.txt').read_text().strip(), '']
(HERE / 'THIRD-PARTY-RUST.txt').write_text('\n'.join(out))
print(f'{len(found)} crates and the standard library')
