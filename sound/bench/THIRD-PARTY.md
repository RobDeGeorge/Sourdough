# What is borrowed

## Mutable Instruments Plaits
The `plaits` source (`core/src/engines.rs`) uses [mi-plaits-dsp](https://github.com/sourcebox/mi-plaits-dsp-rs), pinned to commit `df29b66` in
`core/Cargo.toml`: a port to Rust by Oliver Rockstedt of the code by Emilie Gillet. `web/bench.wasm` contains it, and so will the game.
Under the MIT licence:

> MIT License
>
> Copyright (c) 2022 Oliver Rockstedt
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

Original code (c) 2016 Emilie Gillet, MIT licence: <https://github.com/pichenettes/eurorack>.

## Rust crates
`web/bench.wasm` also contains serde, serde_json, libm, spin and others, and parts of Rust's standard library. Each with its notice and licence in full:
[THIRD-PARTY-RUST.txt](THIRD-PARTY-RUST.txt), which `./build` writes anew from what is really linked in. The game contains the same.

## Outfit
The page's letters, under the OFL: `web/outfit-OFL.txt`.
