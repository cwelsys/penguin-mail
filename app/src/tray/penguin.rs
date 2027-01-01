//! The penguin the tray draws from pixmaps when the `tray_penguin`
//! preference is on.

/// The app icon at the sizes trays draw, for a host that cannot find the
/// icon by name. A snap's or Flatpak's icons are not on the host, and
/// Cinnamon's tray shows a blank picture when neither the name nor a
/// pixmap gives it one. The colour icon reads on light and dark panels,
/// where a host that does not recolor symbolic icons leaves the glyph dark.
const PIXMAPS: [&[u8]; 5] = [
    include_bytes!("../../data/tray/16.png"),
    include_bytes!("../../data/tray/22.png"),
    include_bytes!("../../data/tray/24.png"),
    include_bytes!("../../data/tray/32.png"),
    include_bytes!("../../data/tray/48.png"),
];

/// The tray pictures decoded, for `MailTray::pixmaps`. Runs on the GTK
/// thread, where GDK decodes PNG itself.
pub fn pixmaps() -> Vec<ksni::Icon> {
    super::pixmaps(&PIXMAPS)
}

/// What the tray draws for the penguin: the hatted one while a holiday is
/// on, with a dot while mail is unread.
pub(super) fn icons(tray: &super::MailTray) -> Vec<ksni::Icon> {
    let icons = match tray.season.is_empty() {
        true => &tray.pixmaps,
        false => &tray.season,
    };
    match tray.unread > 0 {
        true => icons.iter().map(badged).collect(),
        false => icons.clone(),
    }
}

/// The badge's red, GNOME's red 3.
const BADGE: [f32; 3] = [224.0, 27.0, 36.0];

/// `icon` with a dot in its top right corner, which says mail is unread.
// shortcut: a dot, not the count; drawing digits needs a font, and the
// title and tooltip already give the number.
pub(super) fn badged(icon: &ksni::Icon) -> ksni::Icon {
    let (width, height) = (icon.width as usize, icon.height as usize);
    let mut data = icon.data.clone();
    if data.len() < width * height * 4 {
        return icon.clone();
    }
    let radius = width as f32 * 0.2;
    let (cx, cy) = (width as f32 - radius, radius);
    for y in 0..height {
        for x in 0..width {
            let distance = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            // One pixel of soft edge.
            let cover = (radius - distance + 0.5).clamp(0.0, 1.0);
            if cover == 0.0 {
                continue;
            }
            let pixel = &mut data[(y * width + x) * 4..][..4];
            let under = f32::from(pixel[0]) / 255.0 * (1.0 - cover);
            let alpha = cover + under;
            for (channel, badge) in pixel[1..].iter_mut().zip(BADGE) {
                *channel = ((badge * cover + f32::from(*channel) * under) / alpha).round() as u8;
            }
            pixel[0] = (alpha * 255.0).round() as u8;
        }
    }
    ksni::Icon {
        width: icon.width,
        height: icon.height,
        data,
    }
}

/// Checks that need GTK, run from the one GTK test in
/// `ui::composer::richbuffer`.
#[cfg(test)]
pub mod checks {
    pub fn run() {
        the_tray_pictures_decode_to_argb();
    }

    fn the_tray_pictures_decode_to_argb() {
        let icons = super::pixmaps();
        let sizes: Vec<i32> = icons.iter().map(|icon| icon.width).collect();
        assert_eq!(sizes, [16, 22, 24, 32, 48]);
        for icon in &icons {
            let (w, h) = (icon.width as usize, icon.height as usize);
            assert_eq!(icon.data.len(), w * h * 4);
            // The middle of the icon is the penguin's face: opaque paper,
            // alpha first.
            let middle = ((h / 2) * w + w / 2) * 4;
            assert_eq!(
                icon.data[middle], 255,
                "{w} px icon is opaque in the middle"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn unread_mail_puts_a_dot_in_the_top_right_corner() {
        let blank = ksni::Icon {
            width: 22,
            height: 22,
            data: [255, 10, 20, 30].repeat(22 * 22),
        };
        let badged = super::badged(&blank);
        assert_eq!(badged.data.len(), blank.data.len());
        let at = |x: usize, y: usize| badged.data[(y * 22 + x) * 4..][..4].to_vec();
        assert_eq!(at(16, 5), [255, 224, 27, 36], "the middle of the dot");
        assert_eq!(at(2, 19), [255, 10, 20, 30], "the far corner");
        let clear = ksni::Icon {
            data: vec![0; 22 * 22 * 4],
            ..blank
        };
        let dot = super::badged(&clear).data;
        assert_eq!(dot[(5 * 22 + 16) * 4..][..4], [255, 224, 27, 36]);
        assert_eq!(dot[(19 * 22 + 2) * 4], 0, "nothing drawn away from the dot");
    }
}
