wesl 0.6.0 as published on crates.io (MIT OR Apache-2.0), without its tests, and with three changes:
`src/pass/compile.rs` sorts the modules by their path before they are linked, in `compile` and in `compile_async`.

They are found by walking a `HashMap`, whose order is another in every run. The finished shader then reads differently
each time, and the graphics driver does not find it in its cache: every start compiled again what the last one had compiled.

`src/frontend.rs`: the compiler's own check of each file and of the finished text runs only where debug assertions are on (tests,
development) or the game asks for it (`keep_the_check`, in every program with `autotest`: films, photos, walks), for naga checks
the same text again; `MINDTIDE_SHADER_CHECK=1` or `0` says it for one run. And `spent()` tells
how long the compiler took in all, how long its checks, and for how many programs: the loader writes it to the log (#312).

`src/kept.rs`, and a few lines in `compile` and `CompileResult` (`frontend.rs`): finished texts are kept in a folder, once the game
names one (`keep_texts`, switch `kept_texts`). A file's name is a sum over the shader's name, all settings, the numbers from outside and
`COMPILER`; in it stand all files the compiler asked for, each with a sum over its content, and a sum over the whole file. If anything
does not fit, the text is made anew. Who changes this compiler or takes another version gets a red test in `src/shaders.rs`, which says
the new `COMPILER`: otherwise the game would go on using what the old one made.
