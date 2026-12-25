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
fn a_rendering_elsewhere_is_the_closest_one_there_is() {
    let same: fn(&u32, &u32) -> bool = |a, b| a == b;
    let tens: fn(&u32, &u32) -> bool = |a, b| a / 10 == b / 10;
    let (one, two) = (11, 21);
    let list = vec![&one, &two];
    assert_eq!(elsewhere(Some(&list), &21, &[same, tens]), Some(&21));
    assert_eq!(elsewhere(Some(&list), &25, &[same, tens]), Some(&21));
    assert_eq!(elsewhere(Some(&list), &35, &[same, tens]), Some(&11));
    assert_eq!(elsewhere(None, &35, &[same]), None);
}
