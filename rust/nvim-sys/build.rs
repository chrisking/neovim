//! Runs bindgen over wrapper.h with the same flags CMake uses for C.
//!
//! Needs NVIM_BUILD_DIR (the CMake binary dir, set by rust/cmake/NvimRust.cmake)
//! so it can read compile_commands.json and see the generated headers.
use std::{env, fs, path::PathBuf};

fn main() {
    let build_dir = PathBuf::from(env::var("NVIM_BUILD_DIR").expect(
        "NVIM_BUILD_DIR is not set: build through CMake (make), \
         or export NVIM_BUILD_DIR=<repo>/build after a normal build",
    ));
    let cc_json = build_dir.join("compile_commands.json");
    println!("cargo::rerun-if-env-changed=NVIM_BUILD_DIR");
    println!("cargo::rerun-if-changed={}", cc_json.display());
    println!("cargo::rerun-if-changed=wrapper.h");
    println!("cargo::rerun-if-changed=allowlist.txt");

    let clang_args = c_flags(&cc_json);
    let mut b = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_args(&clang_args)
        .rust_edition(bindgen::RustEdition::Edition2024)
        // C enums become a module of integer consts per enum, never Rust enums: C may
        // hold any value in an enum, and an out-of-range Rust enum is UB. This also
        // keeps glibc's FP_* (an anonymous enum plus same-named macros) unambiguous.
        .default_enum_style(bindgen::EnumVariation::ModuleConsts)
        .use_core()
        .layout_tests(true)
        .default_macro_constant_type(bindgen::MacroTypeVariation::Signed)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()));
    for line in fs::read_to_string("allowlist.txt").unwrap().lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (kind, pat) = line
            .split_once(char::is_whitespace)
            .expect("<kind> <regex>");
        let pat = pat.trim();
        b = match kind {
            "fn" => b.allowlist_function(pat),
            "type" => b.allowlist_type(pat),
            "var" => b.allowlist_var(pat),
            // A type Rust only passes by pointer: declared, but its fields
            // (and everything they pull in) are not generated.
            "opaque" => b.allowlist_type(pat).opaque_type(pat),
            k => panic!("allowlist.txt: unknown kind {k:?}"),
        };
    }
    // Defines that change behaviour but have no value bindgen can see.
    let exitfree = clang_args.iter().any(|a| a == "-DEXITFREE");
    let abort_internal = clang_args
        .iter()
        .any(|a| a == "-DABORT_ON_INTERNAL_ERROR" || a.starts_with("-DABORT_ON_INTERNAL_ERROR="));
    let gcov = clang_args.iter().any(|a| a == "-DUSE_GCOV");
    let unit_testing = clang_args.iter().any(|a| a == "-DUNIT_TESTING");
    let gcov_flush = if gcov {
        concat!(
            "/// C's USE_GCOV (coverage builds): flush coverage data, as before fork().\n",
            "pub fn gcov_flush() {\n",
            "    unsafe extern \"C\" {\n",
            "        fn __gcov_flush();\n",
            "    }\n",
            "    // SAFETY: provided by libgcov in USE_GCOV builds; no arguments.\n",
            "    unsafe { __gcov_flush() };\n",
            "}\n",
        )
    } else {
        "/// C's USE_GCOV is off: nothing to flush.\npub fn gcov_flush() {}\n"
    };
    // C's UNIT_TESTING (every LuaJIT build): items that C compiles only under it
    // (memory.c's allocator hooks) go inside these macros.
    let (ut_on, ut_off) = if unit_testing {
        ("$($i)*", "")
    } else {
        ("", "$($i)*")
    };
    let unit_testing_macros = format!(
        "/// C's UNIT_TESTING (every LuaJIT build): unit tests reach nvim through ffi.\n\
         pub const UNIT_TESTING: bool = {unit_testing};\n\
         /// Expands the items only when C's UNIT_TESTING is defined.\n\
         #[macro_export]\n\
         macro_rules! if_unit_testing {{ ($($i:item)*) => {{ {ut_on} }}; }}\n\
         /// Expands the items only when C's UNIT_TESTING is not defined.\n\
         #[macro_export]\n\
         macro_rules! if_not_unit_testing {{ ($($i:item)*) => {{ {ut_off} }}; }}\n"
    );
    let config = PathBuf::from(env::var("OUT_DIR").unwrap()).join("config.rs");
    fs::write(
        config,
        format!(
            "/// C's EXITFREE (sanitizer and IWYU builds): free everything at exit.\n\
             pub const EXITFREE: bool = {exitfree};\n\
             /// C's ABORT_ON_INTERNAL_ERROR (no build defines it): iemsg() and\n\
             /// siemsg() abort after the message.\n\
             pub const ABORT_ON_INTERNAL_ERROR: bool = {abort_internal};\n\
             {gcov_flush}\
             {unit_testing_macros}"
        ),
    )
    .unwrap();

    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("bindings.rs");
    b.generate()
        .expect("bindgen failed")
        .write_to_file(out)
        .unwrap();
}

/// The -I/-isystem/-D/-std flags CMake compiles src/nvim/main.c with.
fn c_flags(cc_json: &PathBuf) -> Vec<String> {
    let text = fs::read_to_string(cc_json)
        .unwrap_or_else(|e| panic!("reading {}: {e}", cc_json.display()));
    // compile_commands.json is an array of {"directory","command","file",...}.
    // A full JSON parser is overkill: find main.c's entry and take its command.
    let entry = text
        .split("\n{")
        .find(|e| e.contains("src/nvim/main.c\""))
        .expect("no entry for src/nvim/main.c in compile_commands.json");
    let cmd = entry
        .split("\"command\": \"")
        .nth(1)
        .and_then(|s| s.split("\",\n").next())
        .expect("no \"command\" in the main.c entry");
    let words: Vec<&str> = cmd.split_whitespace().collect();
    let mut flags = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        if w == "-isystem" || w == "-I" {
            flags.push(w.to_string());
            flags.push(words[i + 1].to_string());
            i += 1;
        } else if w.starts_with("-I") || w.starts_with("-D") || w.starts_with("-std=") {
            flags.push(w.replace("\\\"", "\""));
        }
        i += 1;
    }
    flags
}
