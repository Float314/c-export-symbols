# c-export-symbols

A simple command-line tool that automatically generates C export headers from your C source files using **libclang**.

## Features

- Generate C export headers automatically
- Uses **libclang** for accurate parsing
- Simple JSON-based configuration
- Minimal command-line arguments

## Usage

Instead of passing dozens of command-line flags, configure the project using a JSON file.

**Example configuration**

```json
{
    "files": [
        "module1.c",
        "module67.c"
    ],
    "exports-symbol-directory": "incl/"
}
```

> **Note:** It is recommended to add this configuration file to your `.gitignore` if it contains project-specific paths.

Generate the export headers using:

```bash
c-export-symbols export config.json
```

Example input (`module1.c`):

```c
#include <stdio.h>

int add(int a, int b) {
    return a + b;
}
```

Generated output (`incl/module1.h`):

```c
#ifndef MODULE1_H
#define MODULE1_H

int add ( int a , int b );

#endif // MODULE1_H
```

## Behavior notes

- The command is `c-export-symbols export <config.json>`.
- `files` is an array of source paths. Non-string entries are ignored.
- `exports-symbol-directory` is the output directory (defaults to `.` when missing or not a string).
- Paths are resolved against the current working directory.
- If the config file cannot be read or contains invalid JSON, the tool prints an error and exits with code `1`.
- If no files are listed, the tool prints a warning and exits with code `0`.
- Each input source produces one `<source-stem>.h` in the output directory.
- The tool exports every function definition found in the main source file (including `static` functions). Declarations without bodies and functions from included files are not exported.
- Function signatures are taken from source tokens up to the function body, with comment tokens skipped.
- If a file fails to parse, the tool continues processing remaining files and exits with code `1` if any file failed.

## Requirements

- **libclang** must be installed and discoverable at runtime.
  - Linux: install your distro's libclang/clang package (and ensure the shared library is on `LD_LIBRARY_PATH` or in a standard location).
  - macOS: Xcode Command Line Tools / LLVM provides libclang; `DYLD_LIBRARY_PATH` may be needed in non-standard setups.
  - Windows: install LLVM and ensure `libclang.dll` is on `PATH` (or set `LIBCLANG_PATH`).

The binary uses `clang-sys` with runtime loading, so it does not compile LLVM from source.

## Build (for developers)

This repository is built with Cargo:

```bash
cargo build --release
```

Formatting and lint checks:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

> Note: local compilation may require libclang to be installed/discoverable on your machine.

## License

This project is licensed under the BSD 4-Clause "Original" or "Old" License. See [LICENSE](LICENSE).
