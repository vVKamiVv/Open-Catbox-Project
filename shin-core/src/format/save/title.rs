//! The title screen's background by the story's progress (`persist_data[0]`), shared by the game's title screen and
//! the launcher, which shows the same picture.

/// The title screen's rows (`0x7100187796`): the picture `/title/bg%02d.pic`, the BGM id and its volume %
pub const TITLE_BACKGROUNDS: [(u8, i32, f32); 14] = [
    (1, 0, 75.0),
    (2, 0, 75.0),
    (3, 0, 75.0),
    (4, 0, 75.0),
    (6, 0, 75.0),
    (7, 1, 75.0),
    (8, 0, 75.0),
    (9, 0, 75.0),
    (10, 0, 75.0),
    (11, 0, 75.0),
    (13, 2, 100.0),
    (14, 3, 100.0),
    (15, 4, 100.0),
    (16, 8, 100.0),
];

/// The row of [`TITLE_BACKGROUNDS`] for a progress value (the title ctor's ladder). Progress only grows, so every row
/// before it has been shown too.
pub fn title_row(progress: i32) -> usize {
    match progress.clamp(0, 255) {
        ..3 => 0,
        ..6 => 1,
        ..9 => 2,
        ..12 => 3,
        ..15 => 4,
        ..18 => 5,
        18 => 6,
        ..21 => 7,
        21 => 8,
        ..24 => 9,
        ..27 => 10,
        ..29 => 11,
        ..=30 => 12,
        _ => 13,
    }
}

/// The picture of a row, as the game's data names it
pub fn title_picture_path(row: usize) -> String {
    format!("/title/bg{:02}.pic", TITLE_BACKGROUNDS[row].0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_picks_the_background() {
        assert_eq!(title_row(-5), 0);
        assert_eq!(title_row(0), 0);
        assert_eq!(title_row(17), 5);
        assert_eq!(title_row(18), 6);
        assert_eq!(title_row(21), 8);
        assert_eq!(title_row(30), 12);
        assert_eq!(title_row(31), 13);
        assert_eq!(title_picture_path(4), "/title/bg06.pic");
    }
}
