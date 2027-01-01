//! Aphelion's icons, one set for the bar, the panels and Aphelion's own pages. Things are solid shapes, actions are lines.
use crate::ui::Op;
use std::f64::consts::PI;

/// How thick lines are on the 20 × 20 grid.
pub const LINE: f64 = 1.8;

/// Drawn on a 20 × 20 grid. `!` fills what follows, `~` outlines it. M, L, C and Z as in SVG; A arc (x y r from to,
/// in degrees), O circle (x y r), B rounded box (x y w h r), R rounded polygon (points r, x y each), P a line with
/// round ends as a shape (points width, x y each), S star (x y outer inner, roundness of both), G gear (x y outer
/// inner teeth, roundness of both). A minus in front of a shape cuts it out of what is under it, and has to lie inside that.
/// Everything solid in one part goes the same way around, or two shapes that overlap make a hole.
const ALL: &[(&str, &str)] = &[
    ("back", "M 12 4.6 L 6.6 10 L 12 15.4"),
    ("forward", "M 8 4.6 L 13.4 10 L 8 15.4"),
    ("reload", "A 9.8 10.4 6.1 -47 -338 ! R 3 0.7 16.5 2.9 16.5 8.3 11.1 8.3"),
    ("x", "M 5.9 5.9 L 14.1 14.1 M 14.1 5.9 L 5.9 14.1"),
    ("plus", "M 10 4.4 L 10 15.6 M 4.4 10 L 15.6 10"),
    ("star", "S 10 10.6 7.6 3.9 0.9 0.7"),
    ("starred", "! S 10 10.6 8.5 4.5 1.3 0.8"),
    // The sidebar, and work.
    ("side", "B 2.9 4.1 14.2 11.8 3 ! B 4.9 6.1 3.6 7.8 1.4"),
    ("bag", "! B 2.4 6.4 15.2 10.4 2.8 ~ M 7.2 6 L 7.2 5 C 7.2 3.9 7.9 3.3 8.9 3.3 L 11.1 3.3 C 12.1 3.3 12.8 3.9 12.8 5 L 12.8 6"),
    ("split", "B 2.9 4.1 14.2 11.8 3 ! B 10.5 6.1 4.6 7.8 1.4"),
    ("speed", "A 10 11.2 7 150 390 M 10 11.2 L 13.4 7.4 ! O 10 11.2 1.9"),
    ("kit", "! B 3 3 6 6 1.9 B 11 3 6 6 1.9 B 3 11 6 6 1.9 ~ M 14 11.2 L 14 16.8 M 11.2 14 L 16.8 14"),
    ("talk", "! B 2.3 3 15.4 11.2 3.9 R 3 0.9 5.2 12 11.2 13.2 5.2 17.8 -O 6.5 8.6 1.05 -O 10 8.6 1.05 -O 13.5 8.6 1.05"),
    ("menu", "! O 4.6 10 1.5 O 10 10 1.5 O 15.4 10 1.5"),
    ("shield", "! M 9.1 2.3 C 9.7 2.1 10.3 2.1 10.9 2.3 L 15.6 4 C 16.5 4.3 17 5.1 17 6 L 17 9.6 C 17 13.6 14.6 16.5 10.9 17.9 C 10.3 18.1 9.7 18.1 9.1 17.9 C 5.4 16.5 3 13.6 3 9.6 L 3 6 C 3 5.1 3.5 4.3 4.4 4 Z"),
    ("shield-off", "M 6.4 4.3 L 9.4 3.2 C 9.8 3.1 10.2 3.1 10.6 3.2 L 15.2 4.9 C 15.8 5.1 16.1 5.6 16.1 6.2 L 16.1 9.6 C 16.1 10.8 15.9 11.8 15.5 12.7 M 13.5 15.3 C 12.7 16 11.7 16.6 10.6 17 C 10.2 17.2 9.8 17.2 9.4 17 C 6 15.7 3.9 13.1 3.9 9.6 L 3.9 6.3 M 3 3 L 17 17"),
    ("key", "! O 6.8 13.2 4.3 -O 5.9 14.1 1.4 ~ M 9.8 10.2 L 16.2 3.8 M 13.2 6.8 L 15.6 9.2"),
    ("sound", "! R 6 1.1 2.6 7.2 5.8 7.2 10.2 3.4 10.2 16.6 5.8 12.8 2.6 12.8 ~ A 10 10 3.6 -48 48 A 10 10 6.9 -48 48"),
    ("mute", "! R 6 1.1 2.6 7.2 5.8 7.2 10.2 3.4 10.2 16.6 5.8 12.8 2.6 12.8 ~ M 13.2 7.9 L 17.4 12.1 M 17.4 7.9 L 13.2 12.1"),
    ("clock", "! O 10 10 7.6 -P 3 1.8 10 5.9 10 10.3 12.9 12"),
    ("go", "M 4 10 L 15.4 10 M 10.6 5.2 L 15.4 10 L 10.6 14.8"),
    // Two for the messages of the chat.
    ("smile", "O 10 10 7 A 10 10.4 3.5 28 152 ! O 7.4 8.1 1.15 O 12.6 8.1 1.15"),
    ("reply", "M 8.2 4.6 L 3.8 9 L 8.2 13.4 M 3.8 9 L 11.6 9 C 14.7 9 16.4 10.7 16.4 13.8 L 16.4 15.2"),
    ("search", "O 8.8 8.8 5.3 M 12.8 12.8 L 16.6 16.6"),
    ("download", "M 10 3.2 L 10 11.6 M 6.2 8 L 10 11.8 L 13.8 8 M 3.4 13 L 3.4 13.8 C 3.4 15.5 4.5 16.6 6.2 16.6 L 13.8 16.6 C 15.5 16.6 16.6 15.5 16.6 13.8 L 16.6 13"),
    // The same in two parts, for when one of them moves.
    ("download-arrow", "M 10 3.2 L 10 11.6 M 6.2 8 L 10 11.8 L 13.8 8"),
    ("download-tray", "M 3.4 13 L 3.4 13.8 C 3.4 15.5 4.5 16.6 6.2 16.6 L 13.8 16.6 C 15.5 16.6 16.6 15.5 16.6 13.8 L 16.6 13"),
    ("kit-boxes", "! B 3 3 6 6 1.9 B 11 3 6 6 1.9 B 3 11 6 6 1.9"),
    ("kit-plus", "M 14 11.2 L 14 16.8 M 11.2 14 L 16.8 14"),
    ("note", "! O 5.7 14.8 2.7 O 13.9 13.2 2.7 R 4 0.9 6.8 4.9 16.6 2.8 16.6 6.3 6.8 8.4 ~ M 7.5 14.6 L 7.5 6.4 M 15.7 13 L 15.7 4.6"),
    ("play", "! R 3 1.7 5 2.4 18.2 10 5 17.6"),
    ("pause", "! B 4.6 3.6 4 12.8 1.4 B 11.4 3.6 4 12.8 1.4"),
    ("next", "! R 3 1.3 3.4 3.6 14.4 10 3.4 16.4 B 14.2 4.2 2.4 11.6 1.1"),
    ("previous", "! R 3 1.3 16.6 3.6 16.6 16.4 5.6 10 B 3.4 4.2 2.4 11.6 1.1"),
    ("lock", "! B 3.8 8.4 12.4 9.2 2.8 -P 2 1.8 10 12.2 10 13.8 ~ M 6.6 8.6 L 6.6 6.6 C 6.6 2.1 13.4 2.1 13.4 6.6 L 13.4 8.6"),
    ("aphelion", "! M 16.21 3.79 C 18.82 6.39 18.16 11.29 14.72 14.72 C 11.29 18.16 6.39 18.82 3.79 16.21 C 1.18 13.61 1.84 8.71 5.28 5.28 C 8.71 1.84 13.61 1.18 16.21 3.79 Z M 12.96 7.04 C 11.35 5.44 8.3 5.9 6.13 8.07 C 3.97 10.23 3.51 13.29 5.11 14.89 C 6.71 16.49 9.77 16.03 11.93 13.87 C 14.1 11.7 14.56 8.65 12.96 7.04 Z"),
    ("up", "M 5 12.4 L 10 7.4 L 15 12.4"),
    ("down", "M 5 7.6 L 10 12.6 L 15 7.6"),
    ("tabs", "! B 2.4 6.8 11.6 10 2.8 ~ M 6.6 3.8 L 13.6 3.8 C 15.6 3.8 17 5.2 17 7.2 L 17 12.6"),
    ("reader", "! M 9.2 5.9 L 9.2 16.6 C 7.6 15.5 5.7 15 3.5 14.9 C 2.8 14.9 2.3 14.4 2.3 13.7 L 2.3 4.8 C 2.3 4.1 2.8 3.6 3.5 3.6 C 5.8 3.7 7.7 4.4 9.2 5.9 Z M 10.8 5.9 C 12.3 4.4 14.2 3.7 16.5 3.6 C 17.2 3.6 17.7 4.1 17.7 4.8 L 17.7 13.7 C 17.7 14.4 17.2 14.9 16.5 14.9 C 14.3 15 12.4 15.5 10.8 16.6 Z"),
    ("journey", "M 2.8 16.4 C 7.4 16.2 11 13.6 12.9 9.6 ! S 14.4 5.8 4.6 2 0.8 0.6"),
    ("out", "M 6 14 L 14 6 M 7.4 5.8 L 14.2 5.8 L 14.2 12.6"),
    ("pop", "M 8 15.9 L 5.9 15.9 C 4 15.9 2.9 14.8 2.9 12.9 L 2.9 7.1 C 2.9 5.2 4 4.1 5.9 4.1 L 14.1 4.1 C 16 4.1 17.1 5.2 17.1 7.1 L 17.1 8 ! B 10 9.8 8 7 1.8"),
    ("sync", "M 3.6 9.2 C 4 5.9 6.7 3.5 10 3.5 C 12.4 3.5 14.5 4.7 15.7 6.6 M 16.2 3.6 L 16.2 7.1 L 12.7 7.1 M 16.4 10.8 C 16 14.1 13.3 16.5 10 16.5 C 7.6 16.5 5.5 15.3 4.3 13.4 M 3.8 16.4 L 3.8 12.9 L 7.3 12.9"),
    ("phone", "M 7.7 2.6 L 12.3 2.6 C 13.6 2.6 14.6 3.6 14.6 4.9 L 14.6 15.1 C 14.6 16.4 13.6 17.4 12.3 17.4 L 7.7 17.4 C 6.4 17.4 5.4 16.4 5.4 15.1 L 5.4 4.9 C 5.4 3.6 6.4 2.6 7.7 2.6 Z M 9 14.8 L 11 14.8"),
    ("laptop", "M 5.6 4.2 L 14.4 4.2 C 15.4 4.2 16.2 5 16.2 6 L 16.2 12.6 L 3.8 12.6 L 3.8 6 C 3.8 5 4.6 4.2 5.6 4.2 Z M 2.2 15.6 L 17.8 15.6"),
    ("folder", "! M 2.4 6.2 C 2.4 4.6 3.4 3.6 5 3.6 L 7.2 3.6 C 7.9 3.6 8.5 3.9 9 4.4 L 10.2 5.6 L 15 5.6 C 16.6 5.6 17.6 6.6 17.6 8.2 L 17.6 13.8 C 17.6 15.4 16.6 16.4 15 16.4 L 5 16.4 C 3.4 16.4 2.4 15.4 2.4 13.8 Z"),
    ("file", "! M 4 5 C 4 3.4 5 2.4 6.6 2.4 L 10.4 2.4 L 10.4 6.4 C 10.4 7.6 11.2 8.4 12.4 8.4 L 16 8.4 L 16 15 C 16 16.6 15 17.6 13.4 17.6 L 6.6 17.6 C 5 17.6 4 16.6 4 15 Z M 12 2.8 L 15.6 6.8 L 12.6 6.8 C 12.2 6.8 12 6.6 12 6.2 Z"),
    ("alert", "! O 10 10 7.6 -P 2 1.9 10 6 10 10.4 -O 10 13.6 1.15"),
    ("info", "! O 10 10 7.6 -P 2 1.9 10 9.6 10 14 -O 10 6.4 1.15"),
    ("gear", "! G 10 10 8.3 6.5 8 1 0.5 -O 10 10 2.6"),
    ("home", "! M 8.4 2.9 C 9.4 2.1 10.6 2.1 11.6 2.9 L 16.4 6.8 C 17.1 7.4 17.4 8.1 17.4 9 L 17.4 14.4 C 17.4 16.2 16.3 17.3 14.5 17.3 L 12.4 17.3 L 12.4 13.6 C 12.4 12.3 11.4 11.3 10 11.3 C 8.6 11.3 7.6 12.3 7.6 13.6 L 7.6 17.3 L 5.5 17.3 C 3.7 17.3 2.6 16.2 2.6 14.4 L 2.6 9 C 2.6 8.1 2.9 7.4 3.6 6.8 Z"),
    ("look", "O 10 10 6.7 ! A 10 10 6.9 -90 90 Z"),
    ("switches", "! B 2.4 2.9 15.2 6.4 3.2 -O 14.4 6.1 1.7 ~ B 3.3 11.6 13.4 4.7 2.35 ! O 5.9 13.95 1.3"),
    ("keyboard", "! B 1.9 4.4 16.2 11.2 2.9 -O 5.3 8 0.95 -O 8.4 8 0.95 -O 11.6 8 0.95 -O 14.7 8 0.95 -P 2 1.7 6.6 11.9 13.4 11.9"),
    ("code", "M 6.4 5.9 L 2.4 10 L 6.4 14.1 M 13.6 5.9 L 17.6 10 L 13.6 14.1 M 11.5 4.2 L 8.5 15.8"),
    ("person", "! O 10 6 3.7 M 10 11.3 C 13.9 11.3 16.8 13.4 16.8 15.9 C 16.8 17.1 16 17.6 14.9 17.6 L 5.1 17.6 C 4 17.6 3.2 17.1 3.2 15.9 C 3.2 13.4 6.1 11.3 10 11.3 Z"),
    ("sliders", "M 2.6 6.2 L 8.4 6.2 M 15.6 6.2 L 17.4 6.2 M 2.6 13.8 L 4.4 13.8 M 11.6 13.8 L 17.4 13.8 ! O 12 6.2 2.6 O 8 13.8 2.6"),
    ("globe", "O 10 10 6.9 M 3.2 10 L 16.8 10 M 10 3.1 C 5.9 7 5.9 13 10 16.9 C 14.1 13 14.1 7 10 3.1"),
    ("check", "M 4.4 10.6 L 8.2 14.4 L 15.8 6"),
    ("copy", "B 6.7 6.7 10.2 10.2 2.7 M 3.5 12.6 C 3.2 12.2 3.1 11.7 3.1 11.1 L 3.1 5.7 C 3.1 4.2 4.2 3.1 5.7 3.1 L 11.1 3.1 C 11.7 3.1 12.2 3.2 12.6 3.5"),
    ("trash", "M 3.4 5.4 L 16.6 5.4 M 7.6 5.2 L 7.6 4.4 C 7.6 3.5 8.2 2.9 9.1 2.9 L 10.9 2.9 C 11.8 2.9 12.4 3.5 12.4 4.4 L 12.4 5.2 ! M 4.6 7.6 L 15.4 7.6 L 14.8 15.2 C 14.7 16.8 13.7 17.7 12.1 17.7 L 7.9 17.7 C 6.3 17.7 5.3 16.8 5.2 15.2 Z"),
    ("people", "! O 7.4 6.6 3.2 M 7.4 11.2 C 10.8 11.2 13.2 13 13.2 15.3 C 13.2 16.4 12.5 16.9 11.5 16.9 L 3.3 16.9 C 2.3 16.9 1.6 16.4 1.6 15.3 C 1.6 13 4 11.2 7.4 11.2 Z O 14 7.4 2.5 M 14.6 16.9 C 14.8 16.4 14.9 15.9 14.9 15.3 C 14.9 13.7 14.1 12.3 12.8 11.3 C 13.2 11.2 13.6 11.2 14 11.2 C 16.7 11.2 18.4 12.8 18.4 14.9 C 18.4 16.1 17.7 16.9 16.5 16.9 Z"),
    ("pick", "M 8 16.2 L 6 16.2 C 4.3 16.2 3.2 15.1 3.2 13.4 L 3.2 6 C 3.2 4.3 4.3 3.2 6 3.2 L 13.4 3.2 C 15.1 3.2 16.2 4.3 16.2 6 L 16.2 8 ! R 4 0.8 8.6 8.6 18 12 13.7 13.7 12 18"),
    ("bug", "! M 10 6.4 C 12.8 6.4 14.6 8.3 14.6 11.2 L 14.6 12.6 C 14.6 15.4 12.8 17.4 10 17.4 C 7.2 17.4 5.4 15.4 5.4 12.6 L 5.4 11.2 C 5.4 8.3 7.2 6.4 10 6.4 Z -P 2 1.3 10 9.6 10 14.2 A 10 5.2 2.6 180 360 Z ~ M 5.4 11.6 L 2.4 11.6 M 14.6 11.6 L 17.6 11.6 M 5.8 8.6 L 3.4 6.8 M 14.2 8.6 L 16.6 6.8 M 5.8 14.6 L 3.4 16.6 M 14.2 14.6 L 16.6 16.6"),
    ("dock-bottom", "B 2.9 3.4 14.2 13.2 3 ! B 5.3 10.4 9.4 3.8 1.2"),
    ("dock-right", "B 2.9 3.4 14.2 13.2 3 ! B 10.6 5.8 4.1 8.4 1.2"),
    // The weather. What lies behind a cloud ends a little before it, with round corners: a cut-out may never be larger than what it is cut out of.
    ("sun", "! O 10 10 3.7 ~ M 16.60 10.00 L 17.60 10.00 M 14.67 14.67 L 15.37 15.37 M 10.00 16.60 L 10.00 17.60 M 5.33 14.67 L 4.63 15.37 M 3.40 10.00 L 2.40 10.00 M 5.33 5.33 L 4.63 4.63 M 10.00 3.40 L 10.00 2.40 M 14.67 5.33 L 15.37 4.63"),
    ("moon", "! M 16.35 12.9 C 15.18 16.07 11.97 17.99 8.62 17.53 C 5.28 17.08 2.71 14.36 2.42 11 C 2.14 7.64 4.23 4.53 7.45 3.53 C 7.66 3.46 7.89 3.53 8.03 3.69 C 8.17 3.85 8.21 4.08 8.12 4.28 C 7.14 6.46 7.57 9.02 9.22 10.76 C 10.87 12.5 13.4 13.07 15.64 12.2 C 15.84 12.12 16.07 12.17 16.22 12.32 C 16.38 12.47 16.43 12.7 16.35 12.9 Z"),
    ("cloud", "! M 5.8 15.7 C 3.6 15.7 2 14.1 2 12.1 C 2 10.3 3.3 8.8 5.1 8.6 C 5.7 6.1 7.8 4.3 10.4 4.3 C 13.2 4.3 15.5 6.3 15.9 9 C 17.1 9.5 18 10.7 18 12.2 C 18 14.2 16.4 15.7 14.4 15.7 Z"),
    ("partly", "! M 6.35 9.93 C 4.95 9.6 3.99 8.3 4.11 6.87 C 4.22 5.43 5.37 4.3 6.81 4.21 C 8.24 4.11 9.53 5.08 9.83 6.49 C 9.88 6.69 9.77 6.9 9.58 6.99 C 8.39 7.54 7.42 8.49 6.85 9.68 C 6.76 9.87 6.55 9.97 6.35 9.93 Z ~ M 2.05 7.10 L 2.00 7.10 M 3.50 3.60 L 3.46 3.56 M 7.00 2.15 L 7.00 2.10 M 10.50 3.60 L 10.54 3.56 ! M 8.24 16.84 C 6.48 16.84 5.2 15.56 5.2 13.96 C 5.2 12.52 6.24 11.32 7.68 11.16 C 8.16 9.16 9.84 7.72 11.92 7.72 C 14.16 7.72 16 9.32 16.32 11.48 C 17.28 11.88 18 12.84 18 14.04 C 18 15.64 16.72 16.84 15.12 16.84 Z"),
    ("partlynight", "! M 5.9 11.3 C 3.72 10.65 2.27 8.58 2.41 6.3 C 2.55 4.03 4.24 2.15 6.48 1.77 C 6.65 1.74 6.82 1.81 6.92 1.95 C 7.02 2.08 7.04 2.27 6.96 2.42 C 6.07 4.13 6.5 6.23 7.99 7.46 C 8.09 7.54 8.15 7.66 8.15 7.79 C 8.16 7.92 8.11 8.04 8.02 8.13 C 7.24 8.9 6.7 9.88 6.47 10.96 C 6.45 11.08 6.37 11.19 6.26 11.25 C 6.15 11.32 6.02 11.33 5.9 11.3 Z ! M 8.24 16.84 C 6.48 16.84 5.2 15.56 5.2 13.96 C 5.2 12.52 6.24 11.32 7.68 11.16 C 8.16 9.16 9.84 7.72 11.92 7.72 C 14.16 7.72 16 9.32 16.32 11.48 C 17.28 11.88 18 12.84 18 14.04 C 18 15.64 16.72 16.84 15.12 16.84 Z"),
    ("rain", "! M 6.3 12.5 C 4.37 12.5 2.96 11.1 2.96 9.34 C 2.96 7.75 4.1 6.43 5.69 6.26 C 6.22 4.06 8.06 2.47 10.35 2.47 C 12.82 2.47 14.84 4.23 15.19 6.61 C 16.25 7.05 17.04 8.1 17.04 9.42 C 17.04 11.18 15.63 12.5 13.87 12.5 Z ~ M 6.8 14.9 L 5.9 17 M 10.5 14.9 L 9.6 17 M 14.2 14.9 L 13.3 17"),
    ("snow", "! M 6.3 12.5 C 4.37 12.5 2.96 11.1 2.96 9.34 C 2.96 7.75 4.1 6.43 5.69 6.26 C 6.22 4.06 8.06 2.47 10.35 2.47 C 12.82 2.47 14.84 4.23 15.19 6.61 C 16.25 7.05 17.04 8.1 17.04 9.42 C 17.04 11.18 15.63 12.5 13.87 12.5 Z O 6.2 15.9 1.15 O 10 16.9 1.15 O 13.8 15.9 1.15"),
    ("sleet", "! M 6.3 12.5 C 4.37 12.5 2.96 11.1 2.96 9.34 C 2.96 7.75 4.1 6.43 5.69 6.26 C 6.22 4.06 8.06 2.47 10.35 2.47 C 12.82 2.47 14.84 4.23 15.19 6.61 C 16.25 7.05 17.04 8.1 17.04 9.42 C 17.04 11.18 15.63 12.5 13.87 12.5 Z O 13.2 16 1.15 ~ M 7.6 14.9 L 6.7 17"),
    ("thunder", "! M 6.6 11.43 C 4.82 11.43 3.52 10.14 3.52 8.52 C 3.52 7.06 4.57 5.84 6.03 5.69 C 6.52 3.66 8.22 2.2 10.32 2.2 C 12.59 2.2 14.45 3.82 14.77 6.01 C 15.75 6.41 16.48 7.38 16.48 8.59 C 16.48 10.21 15.18 11.43 13.56 11.43 Z ! R 6 0.45 11.6 12.3 6.9 16.1 9.7 16.1 8.5 19 13.1 15.1 10.4 15.1"),
    ("fog", "! M 6.39 12.19 C 4.5 12.19 3.12 10.81 3.12 9.09 C 3.12 7.54 4.24 6.25 5.79 6.08 C 6.3 3.93 8.11 2.38 10.34 2.38 C 12.75 2.38 14.73 4.1 15.07 6.43 C 16.11 6.86 16.88 7.89 16.88 9.18 C 16.88 10.9 15.5 12.19 13.78 12.19 Z ~ M 4.4 14.9 L 15.6 14.9 M 6.6 17.7 L 13.4 17.7"),
    ("calendar", "! M 3 8.6 L 17 8.6 L 17 13.6 C 17 15.6 15.8 16.8 13.8 16.8 L 6.2 16.8 C 4.2 16.8 3 15.6 3 13.6 Z M 3 7 C 3 5.2 4.2 4 6.2 4 L 13.8 4 C 15.8 4 17 5.2 17 7 Z ~ M 6.8 2.7 L 6.8 4.6 M 13.2 2.7 L 13.2 4.6"),
    ("picture", "! B 2.4 3.6 15.2 12.8 3 -O 6.8 7.8 1.5 -R 5 0.7 5 14.4 9 10.6 10.8 12.2 13 9.8 15.6 14.4"),
    // The window buttons of Windows, thin like its own.
    ("minimize", "M 5 10 L 15 10"),
    ("maximize", "B 5.2 5.2 9.6 9.6 1.4"),
    ("restore", "B 4.6 7 8.4 8.4 1.4 M 7.4 4.6 L 13.4 4.6 C 14.6 4.6 15.4 5.4 15.4 6.6 L 15.4 12.6"),
];

#[cfg(test)]
pub fn has(name: &str) -> bool { ALL.iter().any(|i| i.0 == name) }
/// Each part, and whether it is filled.
pub fn get(name: &str) -> Vec<(bool, Vec<Op>)> {
    let mut out = vec![(false, vec![])];
    let src = ALL.iter().find(|i| i.0 == name).map_or("", |i| i.1);
    debug_assert!(!src.is_empty() || name.is_empty(), "no icon called {name}");
    let mut words = src.split_ascii_whitespace();
    while let Some(w) = words.next() {
        let mut n = || words.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        let shape = match w.trim_start_matches('-') {
            "!" => { out.push((true, vec![])); continue }
            "~" => { out.push((false, vec![])); continue }
            "M" => vec![Op::Move(n(), n())],
            "L" => vec![Op::Line(n(), n())],
            "C" => vec![Op::Curve([n(), n(), n(), n(), n(), n()])],
            "Z" => vec![Op::Close],
            "A" => arc(n(), n(), n(), n(), n()),
            "O" => { let mut o = arc(n(), n(), n(), 0.0, 360.0); o.push(Op::Close); o }
            "B" => { let (x, y, w, h, r) = (n(), n(), n(), n(), n()); polygon(&[(x, y, r), (x + w, y, r), (x + w, y + h, r), (x, y + h, r)]) }
            "R" => { let (c, r) = (n() as usize, n()); polygon(&(0..c).map(|_| (n(), n(), r)).collect::<Vec<_>>()) }
            "P" => { let (c, w) = (n() as usize, n()); band(w / 2.0, &(0..c).map(|_| (n(), n())).collect::<Vec<_>>()) }
            "S" => {
                let (x, y, a, b, ra, rb) = (n(), n(), n(), n(), n(), n());
                polygon(&(0..10).map(|i| { let (t, (d, r)) = (i as f64 * PI / 5.0, if i % 2 == 0 { (a, ra) } else { (b, rb) }); (x + d * t.sin(), y - d * t.cos(), r) }).collect::<Vec<_>>())
            }
            "G" => {
                let (x, y, a, b, teeth, ra, rb) = (n(), n(), n(), n(), n(), n(), n());
                let s = 2.0 * PI / teeth;
                polygon(&(0..teeth as usize).flat_map(|i| {
                    let c = s * i as f64 - PI / 2.0;
                    [(-0.32, b, rb), (-0.21, a, ra), (0.21, a, ra), (0.32, b, rb)].map(|(t, d, r)| (x + d * (c + t * s).cos(), y + d * (c + t * s).sin(), r))
                }).collect::<Vec<_>>())
            }
            _ => { debug_assert!(false, "{name}: {w} is not a shape, or the one before it has a number too few"); continue }
        };
        out.last_mut().unwrap().1.extend(if w.len() == 2 { backwards(&shape) } else { shape });
    }
    out.retain(|p| !p.1.is_empty());
    out
}

pub fn arc(x: f64, y: f64, rad: f64, from: f64, to: f64) -> Vec<Op> {
    let n = ((to - from).abs() / 90.0 - 1e-9).ceil().max(1.0);
    let step = (to - from) / n * PI / 180.0;
    let k = 4.0 / 3.0 * (step / 4.0).tan() * rad;
    let mut a = from * PI / 180.0;
    let mut out = vec![Op::Move(x + rad * a.cos(), y + rad * a.sin())];
    for _ in 0..n as usize {
        let b = a + step;
        out.push(Op::Curve([x + rad * a.cos() - k * a.sin(), y + rad * a.sin() + k * a.cos(), x + rad * b.cos() + k * b.sin(), y + rad * b.sin() - k * b.cos(), x + rad * b.cos(), y + rad * b.sin()]));
        a = b;
    }
    out
}

/// Every corner with its own roundness.
fn polygon(p: &[(f64, f64, f64)]) -> Vec<Op> {
    let mut out = vec![];
    for (i, c) in p.iter().enumerate() {
        let to = |q: (f64, f64, f64)| { let (x, y) = (q.0 - c.0, q.1 - c.1); let l = x.hypot(y); (x / l, y / l, l) };
        let (a, b) = (to(p[(i + p.len() - 1) % p.len()]), to(p[(i + 1) % p.len()]));
        let half = (a.0 * b.0 + a.1 * b.1).clamp(-1.0, 1.0).acos() / 2.0;
        let d = (c.2 / half.tan()).min(a.2 / 2.0).min(b.2 / 2.0);
        let h = 4.0 / 3.0 * ((PI - 2.0 * half) / 4.0).tan() * d * half.tan();
        let (s, e) = ((c.0 + a.0 * d, c.1 + a.1 * d), (c.0 + b.0 * d, c.1 + b.1 * d));
        out.push(if i == 0 { Op::Move(s.0, s.1) } else { Op::Line(s.0, s.1) });
        out.push(Op::Curve([s.0 - a.0 * h, s.1 - a.1 * h, e.0 - b.0 * h, e.1 - b.1 * h, e.0, e.1]));
    }
    out.push(Op::Close);
    out
}

/// The outline of a thick line with round ends. A bend may only turn one way, which is all the icons need.
fn band(r: f64, p: &[(f64, f64)]) -> Vec<Op> {
    let mut out: Vec<Op> = vec![];
    let there_and_back: Vec<_> = p.iter().chain(p.iter().rev().skip(1)).copied().collect();
    let dir = |i: usize| { let (a, b) = (there_and_back[i], there_and_back[i + 1]); let l = (b.0 - a.0).hypot(b.1 - a.1); ((b.0 - a.0) / l, (b.1 - a.1) / l) };
    let last = there_and_back.len() - 2;
    for i in 0..=last {
        let (from, d, next) = (there_and_back[i], dir(i), dir(if i == last { 0 } else { i + 1 }));
        let bend = there_and_back[i + 1];
        let side = |d: (f64, f64), at: (f64, f64)| (at.0 + d.1 * r, at.1 - d.0 * r);
        if i == 0 { let s = side(d, from); out.push(Op::Move(s.0, s.1)); }
        let turn = d.0 * next.1 - d.1 * next.0;
        if turn < -1e-6 {
            // Inside of the bend: both edges meet in one point.
            let (m, c) = ((d.0 + next.0, d.1 + next.1), 1.0 + d.0 * next.0 + d.1 * next.1);
            out.push(Op::Line(bend.0 + m.1 * r / c, bend.1 - m.0 * r / c));
        } else {
            let e = side(d, bend);
            out.push(Op::Line(e.0, e.1));
            let deg = |d: (f64, f64)| (-d.0).atan2(d.1) * 180.0 / PI;
            let (a, mut b) = (deg(d), deg(next));
            if b < a { b += 360.0 }
            out.extend(arc(bend.0, bend.1, r, a, b).into_iter().skip(1));
        }
    }
    out.push(Op::Close);
    out
}

/// The same outline the other way around, which makes it a hole.
fn backwards(ops: &[Op]) -> Vec<Op> {
    let (mut at, mut steps) = ((0.0, 0.0), vec![]);
    for o in ops {
        match *o {
            Op::Move(x, y) => at = (x, y),
            Op::Line(x, y) => { steps.push(Op::Line(at.0, at.1)); at = (x, y) }
            Op::Curve(c) => { steps.push(Op::Curve([c[2], c[3], c[0], c[1], at.0, at.1])); at = (c[4], c[5]) }
            Op::Close => {}
        }
    }
    let mut out = vec![Op::Move(at.0, at.1)];
    out.extend(steps.into_iter().rev());
    out.push(Op::Close);
    out
}

/// The same icon for Aphelion's own pages.
pub fn svg(name: &str, size: u32) -> String {
    let n = |v: f64| { let v = (v * 100.0).round() / 100.0; format!("{v}") };
    let parts: String = get(name).into_iter().map(|(fill, ops)| {
        let d: String = ops.iter().map(|o| match *o {
            Op::Move(x, y) => format!("M{} {}", n(x), n(y)),
            Op::Line(x, y) => format!("L{} {}", n(x), n(y)),
            Op::Curve(c) => format!("C{}", c.map(n).join(" ")),
            Op::Close => "Z".into(),
        }).collect();
        if fill { format!(r#"<path d="{d}"/>"#) } else { format!(r#"<path d="{d}" fill="none" stroke="currentColor" stroke-width="{LINE}" stroke-linecap="round" stroke-linejoin="round"/>"#) }
    }).collect();
    // Those that move under the mouse, the same way as in the bar (style.css).
    let moves = if MOVING.contains(&name) { format!(r#" class="i-{name}""#) } else { String::new() };
    format!(r#"<svg{moves} width="{size}" height="{size}" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">{parts}</svg>"#)
}
/// The icons with a movement of their own in Aphelion's pages.
const MOVING: [&str; 8] = ["x", "plus", "gear", "reload", "back", "previous", "forward", "next"];
/// Puts icons where a page asks for them: `{{icon:name 16}}`.
pub fn fill_in(page: &str) -> String {
    let mut parts = page.split("{{icon:");
    let mut out = parts.next().unwrap_or_default().to_string();
    for p in parts {
        let (what, rest) = p.split_once("}}").unwrap_or((p, ""));
        let (name, size) = what.split_once(' ').unwrap_or((what, "16"));
        out += &svg(name, size.parse().unwrap_or(16));
        out += rest;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_moves_has_a_movement() {
        let css = include_str!("pages/style.css");
        for n in MOVING { assert!(has(n) && css.contains(&format!(".i-{n}")) && svg(n, 16).contains(&format!("class=\"i-{n}\"")), "{n}") }
        assert!(!svg("lock", 16).contains("class"));
    }
    /// The desktop widgets have pictures of their own icons. `APHELION_KEEP=1 cargo test` makes them again.
    #[test]
    fn widgets_have_the_same_icons() {
        for n in ["sun", "moon", "cloud", "partly", "partlynight", "rain", "snow", "sleet", "thunder", "fog", "calendar"] {
            let (at, now) = (std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("app/widgets/icons/{n}.svg")), svg(n, 80).replace("currentColor", "#000").replace("<svg ", "<svg xmlns=\"http://www.w3.org/2000/svg\" "));
            if std::env::var_os("APHELION_KEEP").is_some() { std::fs::write(&at, &now).unwrap() }
            assert_eq!(std::fs::read_to_string(&at).unwrap_or_default(), now, "{n}");
        }
    }
    /// Where a cut-out reaches past what it is cut out of, it would be filled instead. The same goes for a shape drawn the other way around.
    #[test]
    fn cut_outs_stay_inside() {
        let mut wrong = vec![];
        for (name, _) in ALL {
            for (_, ops) in get(name).into_iter().filter(|p| p.0) {
                let (mut lines, mut at, mut first) = (vec![], (0.0, 0.0), (0.0, 0.0));
                for o in ops {
                    let on: Vec<(f64, f64)> = match o {
                        Op::Move(x, y) => { (at, first) = ((x, y), (x, y)); continue }
                        Op::Line(x, y) => vec![(x, y)],
                        Op::Curve(c) => (1..=16).map(|i| { let k = i as f64 / 16.0; let q = 1.0 - k; let mix = |a: f64, b: f64, c: f64, d: f64| q * q * q * a + 3.0 * q * q * k * b + 3.0 * q * k * k * c + k * k * k * d; (mix(at.0, c[0], c[2], c[4]), mix(at.1, c[1], c[3], c[5])) }).collect(),
                        Op::Close => vec![first],
                    };
                    for p in on { lines.push((at, p)); at = p }
                }
                let around = |x: f64, y: f64| lines.iter().map(|(a, b)| { let side = (b.0 - a.0) * (y - a.1) - (x - a.0) * (b.1 - a.1); if a.1 <= y && b.1 > y && side > 0.0 { 1 } else if a.1 > y && b.1 <= y && side < 0.0 { -1 } else { 0 } }).sum::<i32>();
                let all: Vec<_> = (0..200 * 200).map(|i| ((i % 200) as f64 * 0.1 + 0.0537, (i / 200) as f64 * 0.1 + 0.0471)).map(|(x, y)| (around(x, y), x, y)).collect();
                // Which way around is the solid one: some are drawn the other way.
                let way = if all.iter().filter(|q| q.0 > 0).count() >= all.iter().filter(|q| q.0 < 0).count() { 1 } else { -1 };
                if let Some(q) = all.iter().find(|q| q.0 * way < 0) { wrong.push(format!("{name} at {:.1} {:.1}", q.1, q.2)) }
            }
        }
        assert!(wrong.is_empty(), "filled instead of cut out, or drawn the other way around: {wrong:?}");
    }
    #[test]
    fn icons_stay_on_their_grid() {
        for (name, _) in ALL {
            let parts = get(name);
            assert!(!parts.is_empty(), "{name}");
            for (fill, ops) in parts {
                let room = if fill { 0.0 } else { LINE / 2.0 };
                for o in ops {
                    let (x, y) = match o { Op::Move(x, y) | Op::Line(x, y) => (x, y), Op::Curve(c) => (c[4], c[5]), Op::Close => continue };
                    assert!(x.is_finite() && y.is_finite() && [x - room, y - room].iter().all(|v| *v >= 1.0) && [x + room, y + room].iter().all(|v| *v <= 19.0), "{name} {x} {y}");
                }
            }
        }
    }
    #[test]
    fn pages_get_their_icons() {
        let p = fill_in("<b>{{icon:plus 14}}</b> and {{icon:shield}}.");
        assert!(p.starts_with("<b><svg class=\"i-plus\" width=\"14\"") && p.ends_with("</svg>.") && !p.contains("{{"), "{p}");
    }
}
