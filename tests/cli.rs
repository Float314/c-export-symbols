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

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_c-export-symbols"))
}

fn tmp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut p = std::env::temp_dir();
    p.push(format!(
        "c-export-symbols-test-{}-{}-{nanos}-{n}",
        std::process::id(),
        name
    ));
    fs::create_dir_all(&p).unwrap();
    p
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn write_config(dir: &Path, files: &[&Path], export_dir: &Path) -> PathBuf {
    let cfg = serde_json::json!({
        "files": files.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>(),
        "exports-symbol-directory": export_dir.to_string_lossy().to_string(),
    });
    let path = dir.join("config.json");
    fs::write(&path, serde_json::to_string_pretty(&cfg).unwrap()).unwrap();
    path
}

fn run_export(files: &[&str]) -> (std::process::Output, PathBuf, PathBuf) {
    let dir = tmp_dir("export");
    let out_dir = dir.join("out");
    let file_paths: Vec<PathBuf> = files.iter().map(|f| fixture(f)).collect();
    let file_refs: Vec<&Path> = file_paths.iter().map(|p| p.as_path()).collect();
    let config = write_config(&dir, &file_refs, &out_dir);
    let output = bin().arg("export").arg(&config).output().unwrap();
    (output, out_dir, dir)
}

fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n")
}

#[test]
fn usage_when_no_args() {
    let out = bin().output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(normalize(&String::from_utf8_lossy(&out.stderr)).contains("Usage:"));
    assert!(String::from_utf8_lossy(&out.stdout).is_empty());
}

#[test]
fn usage_when_wrong_command() {
    let out = bin().arg("nope").arg("x.json").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(normalize(&String::from_utf8_lossy(&out.stderr)).contains("Usage:"));
}

#[test]
fn usage_when_missing_config_arg() {
    let out = bin().arg("export").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(normalize(&String::from_utf8_lossy(&out.stderr)).contains("Usage:"));
}

#[test]
fn extra_arguments_are_ignored() {
    let (out, out_dir, _dir) = {
        let dir = tmp_dir("extra");
        let out_dir = dir.join("out");
        let f = fixture("simple.c");
        let config = write_config(&dir, &[f.as_path()], &out_dir);
        let output = bin()
            .arg("export")
            .arg(&config)
            .arg("extra")
            .arg("more")
            .output()
            .unwrap();
        (output, out_dir, dir)
    };
    assert_eq!(out.status.code(), Some(0));
    assert!(out_dir.join("simple.h").exists());
}

#[test]
fn error_on_unreadable_config() {
    let out = bin()
        .arg("export")
        .arg("nope-missing.json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = normalize(&String::from_utf8_lossy(&out.stderr));
    assert!(stderr.contains("error: could not open config file"));
    assert!(stderr.contains("nope-missing.json"));
}

#[test]
fn error_on_invalid_json() {
    let dir = tmp_dir("badjson");
    let cfg = dir.join("bad.json");
    fs::write(&cfg, "{ not json").unwrap();
    let out = bin().arg("export").arg(&cfg).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = normalize(&String::from_utf8_lossy(&out.stderr));
    assert!(stderr.contains("error: invalid JSON in"));
}

#[test]
fn no_files_warning_exits_0() {
    let dir = tmp_dir("nofiles");
    let out_dir = dir.join("out");
    let cfg = dir.join("config.json");
    fs::write(
        &cfg,
        serde_json::json!({
            "files": [],
            "exports-symbol-directory": out_dir.to_string_lossy(),
        })
        .to_string(),
    )
    .unwrap();
    let out = bin().arg("export").arg(&cfg).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stderr = normalize(&String::from_utf8_lossy(&out.stderr));
    assert!(stderr.contains("warning: no files listed in config."));
}

#[test]
fn missing_files_key_warning_exits_0() {
    let dir = tmp_dir("missingfiles");
    let out_dir = dir.join("out");
    let cfg = dir.join("config.json");
    fs::write(
        &cfg,
        serde_json::json!({
            "exports-symbol-directory": out_dir.to_string_lossy(),
        })
        .to_string(),
    )
    .unwrap();
    let out = bin().arg("export").arg(&cfg).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stderr = normalize(&String::from_utf8_lossy(&out.stderr));
    assert!(stderr.contains("warning: no files listed in config."));
}

#[test]
fn generates_simple_header() {
    let (out, out_dir, _dir) = run_export(&["simple.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("simple.h")).unwrap();
    let expected = "\
#ifndef SIMPLE_H
#define SIMPLE_H

int add ( int a , int b );

#endif // SIMPLE_H
";
    assert_eq!(normalize(&header), expected);
    let stdout = normalize(&String::from_utf8_lossy(&out.stdout));
    assert!(stdout.contains("generated:"));
    assert!(stdout.contains("simple.h (1 function)"));
}

#[test]
fn generates_pointer_signatures() {
    let (out, out_dir, _dir) = run_export(&["pointers.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("pointers.h")).unwrap();
    let expected = "\
#ifndef POINTERS_H
#define POINTERS_H

const char * greet ( const char * name , int times );
void fill ( int * buf , unsigned long n , const void * src );

#endif // POINTERS_H
";
    assert_eq!(normalize(&header), expected);
}

#[test]
fn generates_function_pointer_signatures() {
    let (out, out_dir, _dir) = run_export(&["function_pointers.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("function_pointers.h")).unwrap();
    let expected = "\
#ifndef FUNCTION_POINTERS_H
#define FUNCTION_POINTERS_H

int apply ( int ( * fn ) ( int , int ) , int a , int b );
cmp_fn get_cmp ( void );

#endif // FUNCTION_POINTERS_H
";
    assert_eq!(normalize(&header), expected);
}

#[test]
fn generates_struct_signatures() {
    let (out, out_dir, _dir) = run_export(&["structs.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("structs.h")).unwrap();
    let expected = "\
#ifndef STRUCTS_H
#define STRUCTS_H

struct Point make_point ( int x , int y );
void move_point ( struct Point * p , int dx , int dy );

#endif // STRUCTS_H
";
    assert_eq!(normalize(&header), expected);
}

#[test]
fn exports_static_functions() {
    let (out, out_dir, _dir) = run_export(&["static_fn.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("static_fn.h")).unwrap();
    let expected = "\
#ifndef STATIC_FN_H
#define STATIC_FN_H

static int hidden ( int x );
int visible ( int x );

#endif // STATIC_FN_H
";
    assert_eq!(normalize(&header), expected);
    let stdout = normalize(&String::from_utf8_lossy(&out.stdout));
    assert!(stdout.contains("(2 functions)"));
}

#[test]
fn handles_multiline_signatures() {
    let (out, out_dir, _dir) = run_export(&["multiline.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("multiline.h")).unwrap();
    let expected = "\
#ifndef MULTILINE_H
#define MULTILINE_H

int multiline_sum ( int a , int b , int c );

#endif // MULTILINE_H
";
    assert_eq!(normalize(&header), expected);
}

#[test]
fn skips_comments_in_signature() {
    let (out, out_dir, _dir) = run_export(&["comments.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("comments.h")).unwrap();
    let expected = "\
#ifndef COMMENTS_H
#define COMMENTS_H

int commented ( int x );
int line_commented ( int y );
static int tricky ( int z );

#endif // COMMENTS_H
";
    assert_eq!(normalize(&header), expected);
}

#[test]
fn ignores_declarations_without_bodies() {
    let (out, out_dir, _dir) = run_export(&["declarations.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("declarations.h")).unwrap();
    let expected = "\
#ifndef DECLARATIONS_H
#define DECLARATIONS_H

int defined ( int x );

#endif // DECLARATIONS_H
";
    assert_eq!(normalize(&header), expected);
}

#[test]
fn ignores_functions_from_included_files() {
    let (out, out_dir, _dir) = run_export(&["with_include.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("with_include.h")).unwrap();
    let expected = "\
#ifndef WITH_INCLUDE_H
#define WITH_INCLUDE_H

int use_helper ( int x );
int own_function ( void );

#endif // WITH_INCLUDE_H
";
    assert_eq!(normalize(&header), expected);
}

#[test]
fn no_functions_produces_empty_guard_header() {
    let (out, out_dir, _dir) = run_export(&["no_functions.c"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let header = fs::read_to_string(out_dir.join("no_functions.h")).unwrap();
    let expected = "\
#ifndef NO_FUNCTIONS_H
#define NO_FUNCTIONS_H


#endif // NO_FUNCTIONS_H
";
    assert_eq!(normalize(&header), expected);
    let stdout = normalize(&String::from_utf8_lossy(&out.stdout));
    assert!(stdout.contains("(0 functions)"));
}

#[test]
fn default_export_dir_is_dot() {
    let dir = tmp_dir("defaultdir");
    let f = fixture("simple.c");
    // Write config without exports-symbol-directory and run from temp dir.
    let cfg_path = dir.join("config.json");
    fs::write(
        &cfg_path,
        serde_json::json!({
            "files": [f.to_string_lossy().to_string()]
        })
        .to_string(),
    )
    .unwrap();
    let out = bin()
        .arg("export")
        .arg(&cfg_path)
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.join("simple.h").exists());
}

#[test]
fn non_string_file_entries_are_ignored() {
    let dir = tmp_dir("nonstr");
    let out_dir = dir.join("out");
    let f = fixture("simple.c");
    let cfg_path = dir.join("config.json");
    fs::write(
        &cfg_path,
        serde_json::json!({
            "files": [1, null, f.to_string_lossy().to_string(), {"a": "b"}],
            "exports-symbol-directory": out_dir.to_string_lossy().to_string()
        })
        .to_string(),
    )
    .unwrap();
    let out = bin().arg("export").arg(&cfg_path).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out_dir.join("simple.h").exists());
}

#[test]
fn failed_file_does_not_stop_others() {
    let dir = tmp_dir("partial");
    let out_dir = dir.join("out");
    let missing = dir.join("missing.c");
    let good = fixture("simple.c");
    let cfg = write_config(&dir, &[missing.as_path(), good.as_path()], &out_dir);
    let out = bin().arg("export").arg(&cfg).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = normalize(&String::from_utf8_lossy(&out.stderr));
    assert!(stderr.contains("Failed to parse"));
    // The good file should still have produced a header.
    assert!(out_dir.join("simple.h").exists());
    let stdout = normalize(&String::from_utf8_lossy(&out.stdout));
    assert!(stdout.contains("simple.h"));
}
