use goat_fixed::Fixed;

#[test]
fn overflow_cannot_reverse_a_score() {
    let large = Fixed::from_int(2000);
    let negative = Fixed::from_int(-2000);
    assert_eq!((large * large).to_raw(), i32::MAX);
    assert_eq!((large * negative).to_raw(), i32::MIN);
    assert_eq!((Fixed::raw(i32::MAX) / Fixed::raw(1)).to_raw(), i32::MAX);
    assert_eq!(Fixed::from_int(i32::MIN).to_raw(), i32::MIN);
}
