//! The module's boundary, exercised through the same functions a page calls.
//!
//! Everything here goes through module memory: `allocate`, write the bytes, `run`, read the
//! answer, `deallocate`. The `rlib` makes that testable natively, and the same tests run under
//! `wasm32-wasip1`, so a difference between the two shows up here rather than in a page.
//!
//! What these tests are really about is that nothing crossing this boundary can panic. A panic
//! in a wasm module is a trap, and a trapped module is dead: every later call to it fails, so a
//! page that hit one has to be reloaded. Every input class a caller can produce therefore has
//! to come back as JSON.

use fbc_core_wasm::{allocate, deallocate, run};

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn model_text() -> String {
    std::fs::read_to_string(MODEL).unwrap()
}

/// Puts text into module memory the way a caller does: `allocate`, then write the bytes.
fn put(text: &str) -> (*mut u8, usize) {
    let len = text.len();
    let pointer = unsafe { allocate(len) };
    assert!(!pointer.is_null(), "allocate({len}) gave the null pointer");
    // SAFETY: the buffer is `len` bytes of this module's memory and the source is `len` bytes
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), pointer, len) };
    (pointer, len)
}

/// One whole call, as a page makes it.
fn call(model: &str, request: &str) -> String {
    let (m, m_len) = put(model);
    let (r, r_len) = put(request);
    let mut out_len = 0usize;
    // SAFETY: both buffers are of `allocate` and of exactly those lengths, and `out_len` is a
    // word of this test's own memory
    let pointer = unsafe { run(m, m_len, r, r_len, &raw mut out_len) };
    unsafe {
        deallocate(m, m_len);
        deallocate(r, r_len);
    }
    assert!(!pointer.is_null(), "run gave the null pointer");
    // SAFETY: the answer is `out_len` bytes which the module gave this caller
    let bytes = unsafe { std::slice::from_raw_parts(pointer, out_len) }.to_vec();
    unsafe { deallocate(pointer, out_len) };
    String::from_utf8(bytes).expect("the answer is UTF-8")
}

#[test]
fn a_request_through_module_memory_answers() {
    let out = call(&model_text(), r#"{"algorithm":"fba"}"#);
    assert!(out.contains("0.87392150696843"), "{out}");
}

#[test]
fn allocating_nothing_gives_the_null_pointer() {
    // Review Focus 3: a zero sized layout is undefined behaviour in the allocator, so the
    // length of zero a caller can ask for has to be answered before it gets there
    assert!(unsafe { allocate(0) }.is_null());
}

#[test]
fn deallocating_the_null_pointer_is_ignored() {
    unsafe { deallocate(std::ptr::null_mut(), 0) };
    unsafe { deallocate(std::ptr::null_mut(), 16) };
}

#[test]
fn an_error_comes_back_as_json_and_not_as_a_trap() {
    // Review Focus 1 and 4: a trap would take the whole module down, and a page would have to
    // be reloaded to analyse anything again
    let answer = call(&model_text(), "not json");
    assert!(answer.contains("error"), "{answer}");
    let refused = call("<not-sbml/>", r#"{"algorithm":"frog"}"#);
    assert!(refused.contains("error"), "{refused}");
    let unknown = call(
        &model_text(),
        r#"{"algorithm":"fva","reactions":["R_nope"]}"#,
    );
    assert!(unknown.contains("R_nope"), "{unknown}");
}

#[test]
fn the_response_length_is_written_through_the_out_pointer() {
    let model = model_text();
    let (m, m_len) = put(&model);
    let (r, r_len) = put(r#"{"algorithm":"fba"}"#);
    let mut out_len = 0usize;
    // SAFETY: as in `call`
    let pointer = unsafe { run(m, m_len, r, r_len, &raw mut out_len) };
    assert!(out_len > 0, "the length was not written");
    // the length is the whole answer and not a prefix of it: the last byte closes the object
    let bytes = unsafe { std::slice::from_raw_parts(pointer, out_len) }.to_vec();
    assert_eq!(bytes.last(), Some(&b'}'), "the answer is cut short");
    assert_eq!(bytes.len(), out_len);
    unsafe {
        deallocate(pointer, out_len);
        deallocate(m, m_len);
        deallocate(r, r_len);
    }
}

#[test]
fn a_null_length_pointer_gives_the_null_pointer() {
    // a caller which forgets the out parameter gets nothing, rather than a write to address
    // zero. There is no answer to hand back, so there is nothing to free either.
    let (m, m_len) = put(&model_text());
    let (r, r_len) = put(r#"{"algorithm":"fba"}"#);
    // SAFETY: both buffers are of `allocate`; the null out pointer is the case under test
    let pointer = unsafe { run(m, m_len, r, r_len, std::ptr::null_mut()) };
    assert!(pointer.is_null());
    unsafe {
        deallocate(m, m_len);
        deallocate(r, r_len);
    }
}

#[test]
fn an_input_too_large_to_be_one_is_refused_without_reading_it() {
    // Review Focus 3, the other half: a length is a number a caller computed, and a wrong one
    // would have the module read far past its buffer. The cap is checked before the slice
    // exists, which is why this can pass a length no buffer backs.
    let (r, r_len) = put(r#"{"algorithm":"fba"}"#);
    let mut out_len = 0usize;
    // SAFETY: the length is beyond the cap, so the contract says the bytes are never read
    let pointer = unsafe { run(std::ptr::null(), usize::MAX / 2, r, r_len, &raw mut out_len) };
    assert!(!pointer.is_null());
    let bytes = unsafe { std::slice::from_raw_parts(pointer, out_len) }.to_vec();
    let answer = String::from_utf8(bytes).unwrap();
    assert!(answer.contains("error"), "{answer}");
    unsafe {
        deallocate(pointer, out_len);
        deallocate(r, r_len);
    }
}

#[test]
fn bytes_that_are_not_text_are_refused_rather_than_decoded() {
    // a page encodes with TextEncoder and cannot produce these, but the boundary is bytes and a
    // caller writing them straight into module memory can
    let (m, m_len) = put(&model_text());
    let (r, r_len) = put("    ");
    // SAFETY: the request buffer is four bytes of `allocate`, which this overwrites in place
    unsafe { std::ptr::copy_nonoverlapping([0xff_u8, 0xfe, 0xfd, 0xfc].as_ptr(), r, 4) };
    let mut out_len = 0usize;
    // SAFETY: as in `call`
    let pointer = unsafe { run(m, m_len, r, r_len, &raw mut out_len) };
    assert!(!pointer.is_null());
    let bytes = unsafe { std::slice::from_raw_parts(pointer, out_len) }.to_vec();
    let answer = String::from_utf8(bytes).unwrap();
    assert!(answer.contains("error"), "{answer}");
    unsafe {
        deallocate(pointer, out_len);
        deallocate(m, m_len);
        deallocate(r, r_len);
    }
}
