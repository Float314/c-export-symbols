/*
 * - BSD 4-Clause "Original" or "Old" License
 * -
 * - Copyright (c) 2026, Float314
 * - All rights reserved.
 * -
 * - Redistribution and use in source and binary forms, with or without
 * - modification, are permitted provided that the following conditions are met:
 * -
 * - 1. Redistributions of source code must retain the above copyright notice, this
 * -    list of conditions and the following disclaimer.
 * -
 * - 2. Redistributions in binary form must reproduce the above copyright notice,
 * -    this list of conditions and the following disclaimer in the documentation
 * -    and/or other materials provided with the distribution.
 * -
 * - 3. All advertising materials mentioning features or use of this software must
 * -    display the following acknowledgement:
 * -      This product includes software developed by Float314 (exports-symbols).
 * -
 * - 4. Neither the name of the copyright holder nor the names of its
 * -    contributors may be used to endorse or promote products derived from
 * -    this software without specific prior written permission.
 * -
 * - THIS SOFTWARE IS PROVIDED BY COPYRIGHT HOLDER "AS IS" AND ANY EXPRESS OR
 * - IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
 * - MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO
 * - EVENT SHALL COPYRIGHT HOLDER BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
 * - SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
 * - PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS;
 * - OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
 * - WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR
 * - OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF
 * - ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 */

mod parser;

use serde::Deserialize;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process;

#[derive(Debug, Deserialize)]
struct Config {
    #[serde(default)]
    files: Vec<serde_json::Value>,
    #[serde(rename = "exports-symbol-directory")]
    export_dir: Option<serde_json::Value>,
}

struct LoadedConfig {
    files: Vec<String>,
    export_dir: PathBuf,
}

fn usage(program: &str) -> String {
    format!("Usage: {program} export <config.json>\n")
}

fn load_config(config_path: &str) -> Result<LoadedConfig, String> {
    let content = fs::read_to_string(config_path)
        .map_err(|e| format!("error: could not open config file '{config_path}': {e}"))?;
    let cfg: Config = serde_json::from_str(&content)
        .map_err(|e| format!("error: invalid JSON in '{config_path}': {e}"))?;

    let files = cfg
        .files
        .into_iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();

    let export_dir = match cfg.export_dir {
        Some(serde_json::Value::String(s)) => PathBuf::from(s),
        _ => PathBuf::from("."),
    };

    Ok(LoadedConfig { files, export_dir })
}

fn make_header_guard(header_path: &Path) -> String {
    let name = header_path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("HEADER");
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn write_header(header_path: &Path, functions: &[parser::FunctionUnit]) -> Result<(), String> {
    let mut out = fs::File::create(header_path)
        .map_err(|e| format!("error: could not write '{}': {e}", header_path.display()))?;

    let guard = make_header_guard(header_path);
    out.write_all(format!("#ifndef {guard}\n#define {guard}\n\n").as_bytes())
        .map_err(|e| format!("error: could not write '{}': {e}", header_path.display()))?;

    for func in functions {
        out.write_all(func.declaration.as_bytes())
            .and_then(|_| out.write_all(b";\n"))
            .map_err(|e| format!("error: could not write '{}': {e}", header_path.display()))?;
    }

    out.write_all(format!("\n#endif // {guard}\n").as_bytes())
        .map_err(|e| format!("error: could not write '{}': {e}", header_path.display()))?;

    Ok(())
}

fn run() -> i32 {
    let args: Vec<String> = env::args().collect();
    let program = args
        .first()
        .cloned()
        .unwrap_or_else(|| "c-export-symbols".to_string());

    if args.len() < 3 || args[1] != "export" {
        eprint!("{}", usage(&program));
        return 1;
    }

    let cfg = match load_config(&args[2]) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };

    if cfg.files.is_empty() {
        eprintln!("warning: no files listed in config.");
        return 0;
    }

    if let Err(e) = fs::create_dir_all(&cfg.export_dir) {
        eprintln!(
            "error: could not create output directory '{}': {e}",
            cfg.export_dir.display()
        );
        return 1;
    }

    if let Err(e) = parser::init_libclang() {
        eprintln!("{e}");
        return 1;
    }

    let mut failures = 0;
    for src in &cfg.files {
        let functions = match parser::parse_functions(Path::new(src)) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("{e}");
                failures += 1;
                continue;
            }
        };

        let stem = Path::new(src)
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or(src);
        let header_path = cfg.export_dir.join(format!("{stem}.h"));

        match write_header(&header_path, &functions) {
            Ok(()) => {
                let count = functions.len();
                let noun = if count == 1 { "function" } else { "functions" };
                println!("generated: {} ({count} {noun})", header_path.display());
            }
            Err(e) => {
                eprintln!("{e}");
                failures += 1;
            }
        }
    }

    if failures > 0 {
        1
    } else {
        0
    }
}

fn main() {
    process::exit(run());
}
