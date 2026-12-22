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

//! libclang-backed parser for extracting C function declarations.
//!
//! All unsafe clang-sys calls are confined to this module. RAII wrappers ensure
//! clang resources are disposed on all paths.

use clang_sys::*;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::ptr;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionUnit {
    pub declaration: String,
}

static LOAD_LIBCLANG: OnceLock<Result<(), String>> = OnceLock::new();

/// Load libclang at runtime. Must be called before parsing.
pub fn init_libclang() -> Result<(), String> {
    LOAD_LIBCLANG
        .get_or_init(|| {
            // `clang_sys::load()` locates and loads libclang dynamically (runtime feature).
            unsafe { load() }.map(|_| ()).map_err(|e| {
                format!(
                    "error: failed to load libclang: {e}. Ensure libclang is installed and discoverable (set LIBCLANG_PATH or PATH/LD_LIBRARY_PATH/DYLD_LIBRARY_PATH as appropriate)."
                )
            })
        })
        .clone()
}

struct Index {
    raw: CXIndex,
}

impl Index {
    fn new() -> Self {
        // excludeDeclarationsFromPCH = 0, displayDiagnostics = 0
        let raw = unsafe { clang_createIndex(0, 0) };
        Self { raw }
    }

    fn raw(&self) -> CXIndex {
        self.raw
    }
}

impl Drop for Index {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { clang_disposeIndex(self.raw) };
        }
    }
}

struct TranslationUnit {
    raw: CXTranslationUnit,
}

impl TranslationUnit {
    fn parse(index: &Index, path: &Path) -> Result<Self, String> {
        let c_path = path_to_cstring(path)?;
        let raw = unsafe {
            clang_parseTranslationUnit(
                index.raw(),
                c_path.as_ptr(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                0,
                CXTranslationUnit_None,
            )
        };
        if raw.is_null() {
            return Err(format!("Failed to parse: {}", path.display()));
        }
        Ok(Self { raw })
    }

    fn raw(&self) -> CXTranslationUnit {
        self.raw
    }

    fn cursor(&self) -> CXCursor {
        unsafe { clang_getTranslationUnitCursor(self.raw) }
    }
}

impl Drop for TranslationUnit {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { clang_disposeTranslationUnit(self.raw) };
        }
    }
}

struct CxString {
    raw: CXString,
}

impl CxString {
    fn from_raw(raw: CXString) -> Self {
        Self { raw }
    }

    fn to_string_lossy(&self) -> String {
        let ptr = unsafe { clang_getCString(self.raw) };
        if ptr.is_null() {
            return String::new();
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

impl Drop for CxString {
    fn drop(&mut self) {
        unsafe { clang_disposeString(self.raw) };
    }
}

struct Tokens {
    tu: CXTranslationUnit,
    ptr: *mut CXToken,
    len: u32,
}

impl Tokens {
    fn tokenize(tu: CXTranslationUnit, range: CXSourceRange) -> Self {
        let mut ptr: *mut CXToken = ptr::null_mut();
        let mut len: u32 = 0;
        unsafe {
            clang_tokenize(tu, range, &mut ptr, &mut len);
        }
        Self { tu, ptr, len }
    }

    fn is_empty(&self) -> bool {
        self.len == 0 || self.ptr.is_null()
    }

    fn as_slice(&self) -> &[CXToken] {
        if self.is_empty() {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(self.ptr, self.len as usize) }
        }
    }
}

impl Drop for Tokens {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.len > 0 {
            unsafe { clang_disposeTokens(self.tu, self.ptr, self.len) };
        }
    }
}

fn path_to_cstring(path: &Path) -> Result<CString, String> {
    let s = path
        .to_str()
        .ok_or_else(|| format!("error: path is not valid UTF-8: {}", path.to_string_lossy()))?;
    CString::new(s).map_err(|_| format!("error: path contains NUL byte: {}", path.display()))
}

fn token_spelling(tu: CXTranslationUnit, token: CXToken) -> String {
    CxString::from_raw(unsafe { clang_getTokenSpelling(tu, token) }).to_string_lossy()
}

fn token_location(tu: CXTranslationUnit, token: CXToken) -> CXSourceLocation {
    unsafe { clang_getTokenLocation(tu, token) }
}

fn token_kind(token: CXToken) -> CXTokenKind {
    unsafe { clang_getTokenKind(token) }
}

fn cursor_kind(cursor: CXCursor) -> CXCursorKind {
    unsafe { clang_getCursorKind(cursor) }
}

fn cursor_location(cursor: CXCursor) -> CXSourceLocation {
    unsafe { clang_getCursorLocation(cursor) }
}

fn cursor_extent(cursor: CXCursor) -> CXSourceRange {
    unsafe { clang_getCursorExtent(cursor) }
}

fn is_cursor_definition(cursor: CXCursor) -> bool {
    unsafe { clang_isCursorDefinition(cursor) != 0 }
}

fn is_from_main_file(location: CXSourceLocation) -> bool {
    unsafe { clang_Location_isFromMainFile(location) != 0 }
}

fn range_start(range: CXSourceRange) -> CXSourceLocation {
    unsafe { clang_getRangeStart(range) }
}

fn range_end(range: CXSourceRange) -> CXSourceLocation {
    unsafe { clang_getRangeEnd(range) }
}

fn spelling_offset(location: CXSourceLocation) -> u32 {
    let mut offset: u32 = 0;
    unsafe {
        clang_getSpellingLocation(
            location,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut offset,
        );
    }
    offset
}

fn cursor_is_null(cursor: CXCursor) -> bool {
    unsafe { clang_Cursor_isNull(cursor) != 0 }
}

struct BodyFinder {
    body: CXCursor,
}

extern "C" fn find_compound_stmt(
    cursor: CXCursor,
    _parent: CXCursor,
    client_data: CXClientData,
) -> CXChildVisitResult {
    let finder = unsafe { &mut *(client_data as *mut BodyFinder) };
    if cursor_kind(cursor) == CXCursor_CompoundStmt {
        finder.body = cursor;
        return CXChildVisit_Break;
    }
    CXChildVisit_Continue
}

fn find_function_body(cursor: CXCursor) -> CXCursor {
    let mut finder = BodyFinder {
        body: unsafe { clang_getNullCursor() },
    };
    unsafe {
        clang_visitChildren(
            cursor,
            find_compound_stmt,
            (&mut finder as *mut BodyFinder).cast(),
        );
    }
    finder.body
}

struct VisitContext {
    tu: CXTranslationUnit,
    functions: Vec<FunctionUnit>,
    error: Option<String>,
}

extern "C" fn visitor(
    cursor: CXCursor,
    _parent: CXCursor,
    client_data: CXClientData,
) -> CXChildVisitResult {
    let ctx = unsafe { &mut *(client_data as *mut VisitContext) };

    if cursor_kind(cursor) == CXCursor_FunctionDecl
        && is_cursor_definition(cursor)
        && is_from_main_file(cursor_location(cursor))
    {
        match extract_signature(ctx.tu, cursor) {
            Ok(Some(sig)) => ctx.functions.push(FunctionUnit { declaration: sig }),
            Ok(None) => {}
            Err(e) => {
                ctx.error = Some(e);
                return CXChildVisit_Break;
            }
        }
        // Do not recurse into a matched function.
        return CXChildVisit_Continue;
    }

    CXChildVisit_Recurse
}

fn extract_signature(tu: CXTranslationUnit, cursor: CXCursor) -> Result<Option<String>, String> {
    let extent = cursor_extent(cursor);
    let start_loc = range_start(extent);
    let body = find_function_body(cursor);

    let end_loc = if !cursor_is_null(body) {
        range_start(cursor_extent(body))
    } else {
        range_end(extent)
    };

    let end_off = spelling_offset(end_loc);
    let tokens = Tokens::tokenize(tu, extent);
    if tokens.is_empty() {
        return Ok(None);
    }

    let mut parts: Vec<String> = Vec::new();
    for &token in tokens.as_slice() {
        let tok_loc = token_location(tu, token);
        let tok_off = spelling_offset(tok_loc);
        if tok_off >= end_off {
            break;
        }

        // Bug fix: skip comment tokens so they don't leak into the signature.
        if token_kind(token) == CXToken_Comment {
            continue;
        }

        let spelling = token_spelling(tu, token);
        if !spelling.is_empty() {
            parts.push(spelling);
        }
    }

    if parts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parts.join(" ")))
    }
}

/// Parses `source_filename` with libclang and returns every function definition
/// found in the main file.
///
/// - Uses no compiler arguments and no parse options.
/// - Diagnostics do not cause failure; only a null translation unit does.
/// - Exports every FunctionDecl that is a definition located in the main file,
///   including static ones.
/// - Recurse into other cursors, but not into a matched function.
/// - The signature is the source tokens from the start of the function's extent
///   up to its CompoundStmt body (or the extent's end if there is none), joined
///   with single spaces. Comment tokens are skipped.
pub fn parse_functions(path: &Path) -> Result<Vec<FunctionUnit>, String> {
    let index = Index::new();
    let tu = TranslationUnit::parse(&index, path)?;

    let mut ctx = VisitContext {
        tu: tu.raw(),
        functions: Vec::new(),
        error: None,
    };

    let root = tu.cursor();
    unsafe {
        clang_visitChildren(root, visitor, (&mut ctx as *mut VisitContext).cast());
    }

    if let Some(err) = ctx.error {
        return Err(err);
    }

    Ok(ctx.functions)
}
