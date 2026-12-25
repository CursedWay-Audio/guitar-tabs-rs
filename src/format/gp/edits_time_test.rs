use super::*;

#[test]
fn a_shifted_time_is_compared_without_going_below_zero() {
    // The file has it at a half, the caller moved it from a half to the start.
    let due = Due::shifted((1, 2), (1, 2), START);
    assert!(due.met(START));
    assert!(!due.met((1, 2)));
    assert!(Due::at((1, 4)).met((2, 8)));
}
