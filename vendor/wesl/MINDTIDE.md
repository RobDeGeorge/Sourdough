wesl 0.6.0 as published on crates.io (MIT OR Apache-2.0), without its tests, and with one change:
`src/pass/compile.rs` sorts the modules by their path before they are linked, in `compile` and in `compile_async`.

They are found by walking a `HashMap`, whose order is another in every run. The finished shader then reads differently
each time, and the graphics driver does not find it in its cache: every start compiled again what the last one had compiled.
