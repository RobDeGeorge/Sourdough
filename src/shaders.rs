//! Reads every shader file the way the engine does, without a graphics card.
//!
//! On 27 December a merge lost one brace of `painted.wesl`. The program was built, its tests and all
//! walks passed, and nothing but sky and sea was drawn: that showed an hour later, in the pictures.
//!
//! This finds what cannot be read at all, whatever the features it is compiled with: the whole file is
//! parsed before any `@if` is looked at. It does not find a wrong type or a name that is missing. For
//! that the engine's own shaders would be needed, and the engine loads those only with a renderer.

use bevy::asset::AssetId;
use bevy::asset::uuid::Uuid;
use bevy::shader::{Shader, ShaderCache, ShaderCacheError, ShaderDefVal};

/// What is wrong with each of these files, if anything is. `files`: name and text.
fn faults(files: &[(String, String)]) -> Vec<String> {
    let mut cache = ShaderCache::<(), ()>::new((), |_, _, _| Ok(()));
    let id = |n: usize| AssetId::<Shader>::Uuid { uuid: Uuid::from_u128(n as u128 + 1) };
    for (n, (name, text)) in files.iter().enumerate() {
        cache.set_shader(id(n), Shader::from_wesl(text.clone(), format!("shaders/{name}")));
    }
    // The engine hands this one over itself (bevy_pbr); some shaders name it.
    let given = [ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 3)];
    let read = files.iter().enumerate().map(|(n, (name, _))| (name, cache.get(n, id(n), &given)));
    read.filter_map(|(name, got)| match got {
        // The file was read, and then something of the engine's was wanted, which is not here.
        Ok(_) | Err(ShaderCacheError::ShaderImportNotYetAvailable) => None,
        Err(e) => Some(format!("{name}: {e}")),
    })
    .collect()
}

fn ours() -> Vec<(String, String)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/shaders");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .expect("the shaders")
        .map(|f| f.unwrap().path())
        .filter(|f| f.extension().is_some_and(|e| e == "wesl"))
        .map(|f| (f.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&f).unwrap()))
        .collect();
    files.sort();
    files
}

#[test]
fn every_shader_can_be_read() {
    let files = ours();
    assert!(files.len() > 10, "only {} shaders found", files.len());
    let faults = faults(&files);
    assert!(faults.is_empty(), "{}", faults.join("\n\n"));
}

/// Without its own check (`vendor/wesl/MINDTIDE.md`) the compiler has to get to the end of whatever it is given: what is wrong it says,
/// or hands on to naga, which finds it and says so in the log. It must never take the game down with it. Tried on 31 December with naga
/// behind it: all but one were found there. That one, a name both imported and made here, only the check of our own finds.
#[test]
fn no_broken_shader_brings_the_compiler_down() {
    use wesl::{CompileOptions, resolver::VirtualResolver};
    let lib = "fn lit(a: f32) -> f32 { return a * 2.0; }\nfn loops(a: f32) -> f32 { return loops(a); }\nconst A = B; const B = A;\nstruct S { s: S }\n";
    let cases = [
        ("good", "import package::lib::lit;\n@fragment fn f() -> @location(0) vec4f { return vec4f(lit(1.0)); }"),
        ("unknown name", "@fragment fn f() -> @location(0) vec4f { return vec4f(nowhere); }"),
        ("unknown function", "@fragment fn f() -> @location(0) vec4f { return vec4f(nofn(1.0)); }"),
        ("unknown type", "fn g(a: Nope) {}\n@fragment fn f() -> @location(0) vec4f { let a: Nope = 1; g(a); return vec4f(1.0); }"),
        ("import of a missing name", "import package::lib::gone;\n@fragment fn f() -> @location(0) vec4f { return vec4f(gone(1.0)); }"),
        ("import from a missing file", "import package::nofile::gone;\n@fragment fn f() -> @location(0) vec4f { return vec4f(gone(1.0)); }"),
        ("same name twice", "fn g() -> f32 { return 1.0; }\nfn g() -> f32 { return 2.0; }\n@fragment fn f() -> @location(0) vec4f { return vec4f(g()); }"),
        ("same name as an import", "import package::lib::lit;\nfn lit(a: f32) -> f32 { return a; }\n@fragment fn f() -> @location(0) vec4f { return vec4f(lit(1.0)); }"),
        ("same variable twice", "@fragment fn f() -> @location(0) vec4f { let a = 1.0; let a = 2.0; return vec4f(a); }"),
        ("function calls itself", "fn g(a: f32) -> f32 { return g(a); }\n@fragment fn f() -> @location(0) vec4f { return vec4f(g(1.0)); }"),
        ("two call each other", "fn g(a: f32) -> f32 { return h(a); }\nfn h(a: f32) -> f32 { return g(a); }\n@fragment fn f() -> @location(0) vec4f { return vec4f(g(1.0)); }"),
        ("imported one calls itself", "import package::lib::loops;\n@fragment fn f() -> @location(0) vec4f { return vec4f(loops(1.0)); }"),
        ("consts in a ring", "const A = B; const B = A;\n@fragment fn f() -> @location(0) vec4f { return vec4f(A); }"),
        ("imported consts in a ring", "import package::lib::A;\n@fragment fn f() -> @location(0) vec4f { return vec4f(A); }"),
        ("struct in itself", "struct T { t: T }\nvar<private> x: T;\n@fragment fn f() -> @location(0) vec4f { let y = x; return vec4f(1.0); }"),
        ("alias of itself", "alias T = T;\n@fragment fn f() -> @location(0) vec4f { let y: T = 1.0; return vec4f(1.0); }"),
        ("imported struct in itself", "import package::lib::S;\nvar<private> x: S;\n@fragment fn f() -> @location(0) vec4f { let y = x; return vec4f(1.0); }"),
        ("too few arguments", "import package::lib::lit;\n@fragment fn f() -> @location(0) vec4f { return vec4f(lit()); }"),
        ("wrong type", "import package::lib::lit;\n@fragment fn f() -> @location(0) vec4f { return lit(1.0); }"),
        ("calls a constant", "const c = 1.0;\n@fragment fn f() -> @location(0) vec4f { return vec4f(c(1.0)); }"),
        ("half a line", "@fragment fn f() -> @location(0) vec4f { return vec4f("),
        ("empty", ""),
    ];
    let compile = |text: &str, validate: bool| {
        let mut files = VirtualResolver::new();
        files.add_module("package::main".parse().unwrap(), text.to_string().into());
        files.add_module("package::lib".parse().unwrap(), lib.into());
        let options = CompileOptions { visibility: false, validate, ..Default::default() };
        wesl::compile(&"package::main".parse().unwrap(), &options, &files).map(|c| c.to_string()).map_err(|e| e.diagnostic().render_plain())
    };
    // One that ran round in circles for ever would run over its stack: a thread has a small one.
    let read = std::thread::scope(|s| s.spawn(|| cases.map(|(name, text)| (name, compile(text, false)))).join().expect("it came to the end of all"));
    for (name, got) in &read {
        // What needs no knowledge of names and kinds it still says itself.
        let says = ["import of a missing name", "import from a missing file", "half a line"].contains(name);
        assert_eq!(got.is_err(), says, "{name}: {got:?}");
    }
    assert!(read[0].1.as_ref().unwrap().contains("lit"));
    // And where the check is on, as in tests, it does find a name that is there twice.
    let (_, twice) = cases.iter().find(|c| c.0 == "same name as an import").unwrap();
    assert!(compile(twice, true).unwrap_err().contains("lit"));
}

/// What these files take from each other and is not there: `import super::air::{sky_at, ...}`. The test above stops at the first
/// thing that is missing, and if that is one of the engine's it says nothing of ours; which comes first is chance.
fn not_there(files: &[(String, String)]) -> Vec<String> {
    let mut missing = vec![];
    for (name, text) in files {
        for (from, what) in text.split("import super::").skip(1).filter_map(|rest| rest.split(';').next()?.split_once("::")) {
            let Some((_, theirs)) = files.iter().find(|(file, _)| file.strip_suffix(".wesl") == Some(from.trim())) else {
                missing.push(format!("{name}: no file {from}"));
                continue;
            };
            for one in what.trim_matches(['{', '}', ' ', '\n']).split(',').filter_map(|w| w.split_whitespace().next()) {
                let named = |line: &str| {
                    let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
                    words.iter().position(|w| ["fn", "const", "struct", "var", "alias", "override"].contains(w)).is_some_and(|i| words[i + 1..].iter().take(4).any(|w| *w == one))
                };
                if !theirs.lines().filter(|l| !l.starts_with([' ', '/'])).any(named) {
                    missing.push(format!("{name}: {from} has no {one}"));
                }
            }
        }
    }
    missing
}

#[test]
fn what_a_shader_takes_from_another_is_there() {
    let mut files = ours();
    assert!(files.iter().filter(|(_, text)| text.contains("import super::")).count() > 5);
    assert_eq!(not_there(&files), Vec::<String>::new());
    let air = files.iter_mut().find(|(name, _)| name == "air.wesl").unwrap();
    air.1 = air.1.replace("fn in_hall(", "fn in_the_hall(");
    assert!(not_there(&files).contains(&"ice.wesl: air has no in_hall".to_string()));
}

/// Or the test above would say nothing, whatever happened to a shader.
#[test]
fn a_lost_brace_is_found_in_every_shader() {
    let files = ours();
    for n in 0..files.len() {
        let mut broken = files.clone();
        let text = &mut broken[n].1;
        // The last brace that is not in a remark.
        let mut at = 0;
        let mut last = None;
        for line in text.split_inclusive('\n') {
            let code = line.split("//").next().unwrap();
            last = code.rfind('}').map(|i| at + i).or(last);
            at += line.len();
        }
        text.remove(last.expect("a brace"));
        let faults = faults(&broken);
        assert!(faults.iter().any(|f| f.starts_with(&files[n].0)), "{} without its last brace: {faults:?}", files[n].0);
    }
}

/// Where what opens at the start of `text` closes again: the place after it.
fn closes(text: &str, open: char, close: char) -> usize {
    let mut deep = 0;
    for (at, c) in text.char_indices() {
        deep += i32::from(c == open) - i32::from(c == close);
        if deep == 0 {
            return at + c.len_utf8();
        }
    }
    text.len()
}

/// What `@if` asks, with these names said: names, `!`, `&&`, `||` and brackets.
fn holds(asks: &str, said: &[&str]) -> bool {
    let parts = |by: &str| {
        let (mut deep, mut from, mut all) = (0, 0, vec![]);
        for (at, c) in asks.char_indices() {
            deep += i32::from(c == '(') - i32::from(c == ')');
            if deep == 0 && asks[at..].starts_with(by) {
                all.push(&asks[from..at]);
                from = at + by.len();
            }
        }
        all.push(&asks[from..]);
        all
    };
    let (either, both) = (parts("||"), parts("&&"));
    let asks = asks.trim();
    if either.len() > 1 {
        either.iter().any(|a| holds(a, said))
    } else if both.len() > 1 {
        both.iter().all(|a| holds(a, said))
    } else if let Some(not) = asks.strip_prefix('!') {
        !holds(not, said)
    } else if asks.starts_with('(') {
        holds(&asks[1..asks.len() - 1], said)
    } else {
        said.contains(&asks)
    }
}

/// The shader as it is made for a surface of which these names are said.
fn made_for(text: &str, said: &[&str]) -> String {
    let mut text: String = text.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    while let Some(at) = text.find("@if") {
        let after = at + 3;
        let asked = after + closes(&text[after..], '(', ')');
        if holds(&text[after + 1..asked - 1], said) {
            text.replace_range(at..asked, "");
            continue;
        }
        // Not said: away with what it stands before, a block, a whole function or one line.
        let rest = &text[asked..];
        let ends = match (rest.find('{'), rest.find(';')) {
            (Some(block), line) if line.is_none_or(|line| block < line) => block + closes(&rest[block..], '{', '}'),
            (_, Some(line)) => line + 1,
            _ => rest.len(),
        };
        text.replace_range(at..asked + ends, "");
    }
    text
}

/// Functions of the file that are called for such a surface but left out for it.
fn left_out(text: &str, said: &[&str]) -> Vec<String> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let told = |text: &str| text.split("fn ").skip(1).filter_map(|f| f.split(|c| !word(c)).next().map(str::to_owned)).collect::<Vec<_>>();
    let made = made_for(text, said);
    let there = told(&made);
    let missing = told(text).into_iter().filter(|name| !there.contains(name));
    missing.filter(|name| made.match_indices(&format!("{name}(")).any(|(at, _)| !made[..at].ends_with(word))).collect()
}

/// On 31 December the hair light passed every test, and the islanders were bald: `sunlit` was not there for what is SKINNED and no SKIN.
#[test]
fn no_kind_of_surface_calls_what_is_left_out_for_it() {
    let files = ours();
    let text = |name: &str| &files.iter().find(|f| f.0 == name).unwrap().1;
    let painted = text("painted.wesl");
    let kinds: [&[&str]; 8] = [&[], &["MULLEIN"], &["SKINNED"], &["SKINNED", "SKIN"], &["SKINNED", "HAIR"], &["SKINNED", "HAIR", "FRINGE"], &["SMALL"], &["LAMPS", "USUAL"]];
    for kind in kinds {
        let said = [kind, &["VERTEX_UVS_A", "VERTEX_NORMALS", "VERTEX_POSITIONS", "VERTEX_COLORS"]].concat();
        assert_eq!(left_out(painted, &said), Vec::<String>::new(), "for {kind:?}");
    }
    // As it was that day.
    let bald = painted.replace("@if(SKIN || HAIR || (!SKINNED && !MULLEIN))", "@if(SKIN || (!SKINNED && !MULLEIN))");
    assert_ne!(&bald, painted);
    assert_eq!(left_out(&bald, &["SKINNED", "HAIR", "VERTEX_UVS_A"]), ["sunlit"]);
}

#[cfg(test)]
mod words {
    /// The language keeps these for itself: one of them as a name, and the whole file is not drawn, with a line in the log
    /// that nobody reads. It has happened with `new` and with `from`.
    const KEPT: &str = "NULL Self abstract active alignas alignof as asm asm_fragment async attribute auto await become cast catch class co_await co_return co_yield coherent column_major common compile compile_fragment concept const_cast consteval constexpr constinit crate debugger decltype delete demote demote_to_helper do dynamic_cast enum explicit export extends extern external fallthrough filter final finally friend from fxgroup get goto groupshared highp impl implements import inline instanceof interface layout lowp macro macro_rules match mediump meta mod module move mut mutable namespace new nil noexcept noinline nointerpolation non_coherent noncoherent noperspective null nullptr of operator package packoffset partial pass patch pixelfragment precise precision premerge priv protected pub public readonly ref regardless register reinterpret_cast require resource restrict self set shared sizeof smooth snorm static static_assert static_cast std subroutine super target template this thread_local throw trait try type typedef typeid typename typeof union unless unorm unsafe unsized use using varying virtual volatile wgsl where with writeonly yield";

    #[test]
    fn no_name_is_a_word_of_the_language() {
        let mut wrong = Vec::new();
        for file in std::fs::read_dir("assets/shaders").unwrap().map(|f| f.unwrap().path()) {
            if file.extension().is_none_or(|e| e != "wesl" && e != "wgsl") {
                continue;
            }
            for (n, line) in std::fs::read_to_string(&file).unwrap().lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                let words: Vec<&str> = code.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect();
                for two in words.windows(2) {
                    if ["let", "var", "const", "fn"].contains(&two[0]) && KEPT.split(' ').any(|k| k == two[1]) {
                        wrong.push(format!("{}:{}: {}", file.display(), n + 1, two[1]));
                    }
                }
                // Fields and what a function is given.
                for (at, _) in code.match_indices(':') {
                    let name = code[..at].trim_end().rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
                    if !name.is_empty() && !code[at..].starts_with("::") && !code[..at].ends_with(':') && KEPT.split(' ').any(|k| k == name) {
                        wrong.push(format!("{}:{}: {name}", file.display(), n + 1));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
