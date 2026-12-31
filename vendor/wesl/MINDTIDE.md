wesl 0.6.0 as published on crates.io (MIT OR Apache-2.0), without its tests, and with two changes:
`src/pass/compile.rs` sorts the modules by their path before they are linked, in `compile` and in `compile_async`.

They are found by walking a `HashMap`, whose order is another in every run. The finished shader then reads differently
each time, and the graphics driver does not find it in its cache: every start compiled again what the last one had compiled.

`src/frontend.rs`: the compiler's own check of each file and of the finished text runs only where debug assertions are on (tests,
development) or the game asks for it (`keep_the_check`, in every program with `autotest`: films, photos, walks), for naga checks
the same text again; `MINDTIDE_SHADER_CHECK=1` or `0` says it for one run. And `spent()` tells
how long the compiler took in all, how long its checks, and for how many programs: the loader writes it to the log (#312).
