use super::*;

#[test]
fn a_12_hour_label_drops_its_zero_minutes() {
    assert_eq!(on_the_hour("10:00 AM"), "10 AM");
    assert_eq!(on_the_hour("09:00"), "09:00");
}

#[test]
fn an_hour_long_block_at_large_text_keeps_one_line_and_its_time() {
    assert_eq!(title_lines(10.0, 11.0, 1.15), 1);
    assert_eq!(title_lines(10.0, 11.0, 1.3), 1);
    assert_eq!(title_lines(10.0, 11.5, 1.3), 2);
}

#[test]
fn a_short_card_at_larger_text_runs_on_further_for_its_second_line() {
    let top = 13.0 + 10.0 / 60.0;
    let reach = reach(top, top + 0.5, 2, None, 1.3);
    assert!((reach - top) * f64::from(HOUR) >= f64::from(TWO_LINE_CARD * 1.3));
}
