use super::*;

#[test]
fn a_bar_pairs_what_says_the_same_before_what_is_left() {
    let origin = |id: &u32| {
        Some(Origin {
            source: 1,
            id: *id / 10,
        })
    };
    let same = |a: &u32, b: &u32| a == b;
    let (first, second, other) = (10, 11, 12);
    let base = [&first, &second];
    assert_eq!(within(&[&second], &base, origin, same), [Some(&11)]);
    assert_eq!(
        within(&[&other, &second], &base, origin, same),
        [Some(&10), Some(&11)]
    );
}

#[test]
fn a_rendering_elsewhere_is_the_one_that_says_the_same_or_the_only_one() {
    let same = |a: &u32, b: &u32| a == b;
    let (one, two) = (1, 2);
    let differing = vec![&one, &two];
    assert_eq!(elsewhere(Some(&differing), &2, same), Ok(Some(&2)));
    assert_eq!(elsewhere(Some(&differing), &3, same), Err(()));
    assert_eq!(elsewhere(Some(&vec![&one, &one]), &3, same), Ok(Some(&1)));
    assert_eq!(elsewhere(None, &3, same), Ok(None));
}
