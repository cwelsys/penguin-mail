use super::tests::showing;
use super::*;

#[test]
fn an_event_the_calendar_holds_at_another_time_offers_update() {
    let mut showing = showing("PUBLISH", &[]);
    let held = When::At {
        starts_at: 1_717_924_800_000,
        ends_at: None,
    };
    showing.on_calendar = Some(Spot {
        account_id: 1,
        calendar: "primary".to_string(),
        id: "design".to_string(),
        start: 1_717_924_800_000,
        outdated: Some(held),
    });
    assert_eq!(calendar_button(&showing), CalendarButton::Update);
    assert!(
        news(&showing, Local::now())
            .is_some_and(|line| line.starts_with("Your calendar has a different time: "))
    );
}
