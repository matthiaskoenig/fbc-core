//! Every number a FROG TSV carries is spelled as Python's `repr` spells it.
//!
//! The cases come from running `repr` on each value: a FROG archive is compared as text by
//! software that was written against Python's output, so a formatter that merely round trips
//! is not enough - it has to agree digit for digit.

use fbc_core_frog::report::number;

fn written(v: f64) -> String {
    number(Some(v))
}

#[test]
fn an_ordinary_number_keeps_its_digits() {
    assert_eq!(written(8.39), "8.39");
    assert_eq!(written(0.8739215069684303), "0.8739215069684303");
    assert_eq!(written(-22.809833310205004), "-22.809833310205004");
}

#[test]
fn a_whole_number_keeps_a_decimal_point() {
    assert_eq!(written(0.0), "0.0");
    assert_eq!(written(1000.0), "1000.0");
    assert_eq!(written(-10.0), "-10.0");
    assert_eq!(written(994.9356243385178), "994.9356243385178");
}

#[test]
fn a_negative_zero_keeps_its_sign() {
    assert_eq!(written(-0.0), "-0.0");
}

#[test]
fn the_switch_to_exponential_is_where_python_puts_it() {
    // repr writes 1e-4 out in full and 1e-5 as an exponent.
    assert_eq!(written(1e-4), "0.0001");
    assert_eq!(written(1e-5), "1e-05");
    assert_eq!(written(9.99e-5), "9.99e-05");
    // And 1e15 out in full, 1e16 as an exponent.
    assert_eq!(written(1e15), "1000000000000000.0");
    assert_eq!(written(1e16), "1e+16");
    assert_eq!(written(1.5e16), "1.5e+16");
}

#[test]
fn an_exponent_carries_its_sign_and_two_digits() {
    assert_eq!(written(1.1348525979450152e-14), "1.1348525979450152e-14");
    assert_eq!(written(-2.5e-7), "-2.5e-07");
    assert_eq!(written(1e100), "1e+100");
    assert_eq!(written(5e-324), "5e-324");
}

#[test]
fn a_value_the_solver_did_not_give_is_an_empty_field() {
    assert_eq!(number(None), "");
    assert_eq!(number(Some(f64::NAN)), "");
}

#[test]
fn an_infinite_bound_is_written_as_the_format_writes_it() {
    assert_eq!(written(f64::INFINITY), "inf");
    assert_eq!(written(f64::NEG_INFINITY), "-inf");
}

#[test]
fn every_number_reads_back_as_the_same_double() {
    // The property the spelling exists to keep: a report is a record of what the solver
    // answered, and a value that does not read back is a different answer.
    let values = [
        0.8739215069684303,
        -22.809833310205004,
        1.1348525979450152e-14,
        994.9356243385178,
        8.39,
        1e-5,
        1e16,
        f64::MIN_POSITIVE,
        f64::MAX,
    ];
    for v in values {
        let text = written(v);
        let back: f64 = text.parse().unwrap_or_else(|_| panic!("{text} reads back"));
        assert_eq!(back, v, "{text}");
    }
}
