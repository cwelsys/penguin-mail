//! The fork's own checks, apart from upstream's so the two merge.

use ksni::Tray as _;

use super::tray;

#[test]
fn the_penguin_names_no_icon_and_carries_the_dot_while_mail_is_unread() {
    let mut tray = tray(0);
    tray.penguin = true;
    tray.pixmaps = vec![ksni::Icon {
        width: 22,
        height: 22,
        data: vec![0; 22 * 22 * 4],
    }];
    assert_eq!(tray.icon_name(), "");
    assert_eq!(tray.icon_pixmap()[0].data, tray.pixmaps[0].data);
    tray.unread = 2;
    assert_eq!(tray.icon_name(), "");
    assert_ne!(tray.icon_pixmap()[0].data, tray.pixmaps[0].data);
    assert_eq!(tray.x_ayatana_label(), "2");
}

#[test]
fn a_hatted_penguin_still_carries_the_dot_while_mail_is_unread() {
    let mut tray = tray(0);
    tray.penguin = true;
    tray.season = vec![ksni::Icon {
        width: 22,
        height: 22,
        data: vec![0; 22 * 22 * 4],
    }];
    assert_eq!(tray.icon_name(), "");
    assert_eq!(tray.icon_pixmap()[0].data, tray.season[0].data);
    tray.unread = 2;
    assert_ne!(tray.icon_pixmap()[0].data, tray.season[0].data);
}
