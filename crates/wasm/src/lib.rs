//! The fbc-core module for a browser, `fbc_core.wasm`.
//!
//! The module is built for `wasm32-unknown-unknown` and depends on no host: it reads no file,
//! opens no socket and calls nothing of the outside, because neither the SBML reader nor the
//! solver does. A page that loads it curates a model with no server behind it, which is the
//! requirement the whole engine exists to meet.
//!
//! The interface is the C ABI of three functions, so the module needs no binding generator and
//! no tool beyond cargo. Every string crosses the boundary as the bytes of its UTF-8 in the
//! memory of the module:
//!
//! 1. `allocate(len)` gives a buffer of `len` bytes, which the caller writes the document and
//!    the request into,
//! 2. `run(model, model_len, request, request_len, out_len)` answers the request, writes the
//!    length of the answer through `out_len` and gives back a buffer of exactly that length:
//!    the JSON of `fbc_core_abi::Response`, which carries its own success or failure, so the
//!    call has no error channel of its own,
//! 3. `deallocate(pointer, len)` gives a buffer back, the answer included: every buffer of this
//!    interface is a slice of bytes of exactly its length, so one function frees them all.
//!
//! # Why nothing here can panic
//!
//! A panic in a wasm module is a trap, and a trapped module is dead: every later call to it
//! fails, so a page that hit one has to be reloaded to analyse anything again. Every failure is
//! therefore an answer: a request that is not JSON, a document the reader refuses, an
//! identifier the model does not carry - all of them come back as the contract's `error`, which
//! is what [`fbc_core_abi::run_json`] guarantees. What this module adds on top are the three
//! things that are not the contract's business: a length no buffer backs, bytes that are not
//! text, and a null out pointer.

use std::alloc::{Layout, alloc, dealloc};

/// The most bytes an input may carry, a gibibyte.
///
/// A length is a number the caller computed, and a wrong one would have this module read far
/// past the buffer behind it. The cap cannot catch every wrong length - only the absurd ones -
/// but it is checked before any slice exists, so the common mistake of handing over a count of
/// characters, an offset or an uninitialised variable is refused rather than acted on. No SBML
/// document is anywhere near this: the largest models of BiGG are tens of megabytes.
const MAX_INPUT: usize = 1 << 30;

/// The layout of a buffer of `len` bytes.
///
/// Panics for a length above `isize::MAX`, which [`MAX_INPUT`] already refused.
fn layout(len: usize) -> Layout {
    Layout::from_size_align(len, 1).expect("a layout of bytes")
}

/// A buffer of `len` bytes for the caller to write into.
///
/// The buffer is uninitialized and belongs to the caller until it gives it back with
/// [`deallocate`]. A length of zero gives the null pointer, and so does a buffer which cannot be
/// allocated, because the memory of the module cannot grow; the caller checks the pointer before
/// it writes. The buffer has the alignment of bytes.
///
/// # Safety
///
/// The caller frees the buffer with [`deallocate`] and the same length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn allocate(len: usize) -> *mut u8 {
    if len == 0 || len > MAX_INPUT {
        return std::ptr::null_mut();
    }
    // SAFETY: the layout is not of size zero, which the branch above returns for
    unsafe { alloc(layout(len)) }
}

/// Gives a buffer of [`allocate`], or an answer of [`run`], back.
///
/// # Safety
///
/// `pointer` is a buffer of [`allocate`] or an answer of [`run`] which was not freed yet, and
/// `len` its length; a null pointer and a length of zero are ignored.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deallocate(pointer: *mut u8, len: usize) {
    if pointer.is_null() || len == 0 {
        return;
    }
    // SAFETY: the pointer is a buffer of exactly this length, as the contract above requires
    unsafe { dealloc(pointer, layout(len)) }
}

/// Answers one request about one document.
///
/// Writes the length of the answer through `out_len` and gives back a buffer of exactly that
/// length, which the caller frees with [`deallocate`]. The answer is the JSON of
/// `fbc_core_abi::Response` and is never empty, so a null pointer means only one thing: the
/// caller passed no `out_len`, and there was nowhere to report a length.
///
/// # Safety
///
/// `model` is `model_len` readable bytes and `request` is `request_len` readable bytes, or
/// either is null with its length ignored. `out_len` is one writable word, or null. The lengths
/// are what the buffers actually hold: a length larger than its buffer is undefined behaviour,
/// which is why an absurd one is refused outright rather than trusted.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(
    model: *const u8,
    model_len: usize,
    request: *const u8,
    request_len: usize,
    out_len: *mut usize,
) -> *mut u8 {
    if out_len.is_null() {
        // there is nowhere to report the length, so there is no answer to give and nothing for
        // the caller to free
        return std::ptr::null_mut();
    }
    // SAFETY: the caller's buffers are as this function's contract requires
    let answer = unsafe { answer(model, model_len, request, request_len) };
    // SAFETY: `out_len` is one writable word, checked above
    unsafe { give(answer.into_bytes(), out_len) }
}

/// The answer to one request, as text.
///
/// # Safety
///
/// As [`run`].
unsafe fn answer(
    model: *const u8,
    model_len: usize,
    request: *const u8,
    request_len: usize,
) -> String {
    if model_len > MAX_INPUT || request_len > MAX_INPUT {
        return refusal(format!(
            "an input of more than {MAX_INPUT} bytes is refused unread: no SBML document is \
             that large, so a length this big is a mistake in the caller"
        ));
    }
    // SAFETY: the caller owns both regions and the lengths are within the cap, as required
    let (model, request) = unsafe { (bytes(model, model_len), bytes(request, request_len)) };
    match (str::from_utf8(model), str::from_utf8(request)) {
        (Ok(model), Ok(request)) => fbc_core_abi::run_json(model, request),
        _ => refusal(
            "the document and the request cross this boundary as UTF-8 text, and these bytes \
             are not UTF-8"
                .to_owned(),
        ),
    }
}

/// Builds a COMBINE archive and gives back its bytes.
///
/// The description crosses as the UTF-8 of the JSON of `fbc_core_abi::archive::ArchiveSpec`:
/// the model, what to call it, and the reports to put beside it. What comes back is a zip, so
/// unlike [`run`] the answer is not text and carries no success flag of its own.
///
/// A failure gives the null pointer and writes zero through `out_len`; the reason is then
/// fetched with [`last_error`]. An archive is either bytes or it is not, and there is no
/// shape a zip could carry a message in.
///
/// # Safety
///
/// As [`run`]: `spec` is `spec_len` readable bytes and `out_len` is one writable word. The
/// caller frees the result with [`deallocate`] and the length written through `out_len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn archive(spec: *const u8, spec_len: usize, out_len: *mut usize) -> *mut u8 {
    if out_len.is_null() {
        return std::ptr::null_mut();
    }
    if spec_len > MAX_INPUT {
        remember(format!(
            "a description of more than {MAX_INPUT} bytes is refused unread: a length this \
             big is a mistake in the caller"
        ));
        // SAFETY: `out_len` is one writable word, checked above
        unsafe { out_len.write_unaligned(0) };
        return std::ptr::null_mut();
    }
    // SAFETY: the caller owns `spec_len` bytes at `spec`, and the length is within the cap
    let spec = unsafe { bytes(spec, spec_len) };
    let Ok(spec) = str::from_utf8(spec) else {
        remember(
            "the description crosses this boundary as UTF-8 text, and these bytes are \
                  not UTF-8"
                .to_owned(),
        );
        // SAFETY: as above
        unsafe { out_len.write_unaligned(0) };
        return std::ptr::null_mut();
    };
    match fbc_core_abi::archive::write(spec) {
        Ok(archive) => {
            clear_error();
            // SAFETY: as above
            unsafe { give(archive, out_len) }
        }
        Err(message) => {
            remember(message);
            // SAFETY: as above
            unsafe { out_len.write_unaligned(0) };
            std::ptr::null_mut()
        }
    }
}

/// Reads a COMBINE archive and gives back what it holds, as JSON.
///
/// The archive crosses as its own bytes. What comes back is the UTF-8 of the JSON of
/// `fbc_core_abi::archive::ArchiveContents`: the model and every FROG report in the archive,
/// each with the key its directory gave it. A caller never reads a manifest or matches a
/// filename; what counts as a report is this engine's decision.
///
/// A failure gives the null pointer, as [`archive`] does, with the reason in [`last_error`].
///
/// # Safety
///
/// As [`archive`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn archive_contents(
    archive: *const u8,
    archive_len: usize,
    out_len: *mut usize,
) -> *mut u8 {
    if out_len.is_null() {
        return std::ptr::null_mut();
    }
    if archive_len > MAX_INPUT {
        remember(format!(
            "an archive of more than {MAX_INPUT} bytes is refused unread"
        ));
        // SAFETY: `out_len` is one writable word, checked above
        unsafe { out_len.write_unaligned(0) };
        return std::ptr::null_mut();
    }
    // SAFETY: the caller owns `archive_len` bytes, and the length is within the cap
    let archive = unsafe { bytes(archive, archive_len) };
    match fbc_core_abi::archive::read(archive) {
        Ok(contents) => {
            clear_error();
            // SAFETY: as above
            unsafe { give(contents.into_bytes(), out_len) }
        }
        Err(message) => {
            remember(message);
            // SAFETY: as above
            unsafe { out_len.write_unaligned(0) };
            std::ptr::null_mut()
        }
    }
}

/// Why the last archive call gave nothing, as UTF-8 text.
///
/// The length is written through `out_len`, and the buffer is freed with [`deallocate`] like
/// every other. Empty when the last call succeeded.
///
/// This exists because an archive call answers in bytes that are a zip, which has no room for
/// a message. Every other call of this module carries its own failure, and none of them
/// touches this.
///
/// # Safety
///
/// `out_len` is one writable word, and the caller frees the result with [`deallocate`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn last_error(out_len: *mut usize) -> *mut u8 {
    if out_len.is_null() {
        return std::ptr::null_mut();
    }
    let message = LAST_ERROR.with_borrow(|e| e.clone());
    // SAFETY: `out_len` is one writable word, checked above
    unsafe { give(message.into_bytes(), out_len) }
}

thread_local! {
    /// Why the last archive call gave nothing.
    ///
    /// A thread local rather than a static: the module is single threaded on the wasm target,
    /// and this keeps the same code compiling and testing natively, where the test harness is
    /// not.
    static LAST_ERROR: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn remember(message: String) {
    LAST_ERROR.with_borrow_mut(|e| *e = message);
}

fn clear_error() {
    LAST_ERROR.with_borrow_mut(|e| e.clear());
}

/// A refusal by this module, in the shape the contract gives every other failure.
fn refusal(message: String) -> String {
    let response = fbc_core_abi::Response {
        abi_version: fbc_core_abi::ABI_VERSION,
        result: fbc_core_abi::Outcome::Error { message },
    };
    serde_json::to_string(&response).unwrap_or_else(|_| {
        format!(
            r#"{{"abi_version":{},"result":{{"error":{{"message":"the input was refused"}}}}}}"#,
            fbc_core_abi::ABI_VERSION
        )
    })
}

/// The bytes of a buffer of the caller: empty for a null pointer or a length of zero.
///
/// # Safety
///
/// `pointer` is `len` readable bytes, or null.
unsafe fn bytes<'a>(pointer: *const u8, len: usize) -> &'a [u8] {
    if pointer.is_null() || len == 0 {
        return &[];
    }
    // SAFETY: the caller owns `len` bytes at `pointer`, as required above
    unsafe { std::slice::from_raw_parts(pointer, len) }
}

/// Hands a byte vector to the caller: its length through `out_len`, its bytes as the result.
///
/// The length is written unaligned, because `out_len` may be a buffer of [`allocate`], whose
/// layout has the alignment of bytes and so lies at any address the allocator gives.
///
/// # Safety
///
/// `out_len` is one writable word.
unsafe fn give(bytes: Vec<u8>, out_len: *mut usize) -> *mut u8 {
    let mut bytes = bytes.into_boxed_slice();
    let len = bytes.len();
    let pointer = bytes.as_mut_ptr();
    // the caller owns the buffer now and frees it with `deallocate`
    std::mem::forget(bytes);
    // SAFETY: the caller gives one word of its own memory; `write_unaligned` needs no alignment
    unsafe { out_len.write_unaligned(len) };
    pointer
}
