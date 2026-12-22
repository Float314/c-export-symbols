Port https://github.com/Float314/c-export-symbols from C++ to Rust. Port the whole project: source, build config, CI, README and license. Read every file in the repo before writing code.

## Hard constraint: no local compilation
My PC cannot compile the clang / clang-sys crates because of hardware limitations. All compiling must happen in GitHub Actions.
- Do NOT run cargo build, check, test, run, clippy, doc or install on my machine (rust-analyzer's cargo check counts too).
- cargo fmt and cargo generate-lockfile are fine. Commit Cargo.lock.
- Work on a branch such as rust-port. Push, then read the results with gh run watch and gh run view --log-failed, fix, and repeat.
- Never claim something builds or passes unless a CI run shows it. 

## Bindings
Use clang-sys (preferred, since the original calls the libclang C API directly) with the "runtime" feature, so libclang is loaded at 
runtime and LLVM is never built from source. Call clang_sys::load() and report a clear error if it fails. Use the clang crate only if
 you can justify it. Check current crate versions and version features rather than relying on memory. Use serde_json for JSON. Keep
unsafe code in one parser module with RAII wrappers for the index, translation unit, tokens and strings.

## Behaviour to preserve (the code is the source of truth, not the README)
CLI: <binary> export <config.json>. Fewer than two arguments, or a first argument other than "export", prints usage to stderr and exits 1.
Extra arguments are ignored.

Config:
- "files": array of source paths. Non-string entries are ignored.
- "exports-symbol-directory": output directory, default "." if missing or not a string.
- Unreadable file or invalid JSON: error, exit 1.
- No files: warning, exit 0.
- Paths resolve against the current working directory.

Parsing:
- Parse each file with no compiler arguments and no parse options. Diagnostics do not cause failure; only a null translation unit does.
- Export every FunctionDecl that is a definition located in the main file, including static ones. Recurse into other cursors, but not 
  into a matched function.
- The signature is the source tokens from the start of the function's extent up to its CompoundStmt body (or the extent's end if there is
  none), joined with single spaces. Example: int add ( int a , int b )

Output:
- One <source stem>.h per input, in the output directory (create it).
- Guard: the header's file name, ASCII alphanumerics uppercased, every other byte replaced with _.
- Layout: "#ifndef GUARD", "#define GUARD", blank line, one "signature;" per line, blank line, "#endif // GUARD".
- On success print: generated: <path> (N function) or (N functions).
- A failed file does not stop the others. Exit 1 if any failed.

## One bug to fix
clang_tokenize returns comment tokens, so a comment between the signature and "{" ends up in the header, and a // comment swallows the 
semicolon. Skip comment tokens and add a test for this.

## Report, but don't change
List these in your final summary and ask before changing them: static functions are exported; #include lines are not
copied although the README shows they are; inputs with the same stem overwrite each other; no extern "C" is emitted.

## CI
Replace the CMake/vcpkg workflow with a Cargo one:
- Matrix: ubuntu-latest (x64), macos-latest (arm64), windows-latest (x64).
- Make sure libclang is installed and discoverable on each runner (set LIBCLANG_PATH where needed), and that built-in headers such as stddef.h resolve.
- Run fmt --check, clippy with warnings as errors, tests, and a release build.
- Integration tests: run the binary on C fixtures and compare the headers exactly. Cover pointers, function pointers, structs, static functions,
  multi-line signatures, comments, declarations without bodies, functions from included files, and each config error.
- Upload the release binary for each OS as an artifact so I can test without compiling. Cache Cargo builds.
- Don't copy the old workflow's paths: it uses Ninja on every OS but expects build/Release/ on Windows.

## Finishing
Keep the BSD 4-Clause license and copyright headers. Keep the binary name c-export-symbols (the README says c-exports-symbol; correct the README).
Document that users need libclang installed to run it. Remove the C++, CMake and vcpkg files only after CI passes on all three platforms.
