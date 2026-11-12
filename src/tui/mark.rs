//! The `{retype}` lockup. The art is `figlet -f ANSI_Shadow retype`. The braces are drawn from
//! box runes, because a terminal cannot scale one glyph to the height of the art.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::theme;

const ART: [&str; 6] = [
    "██████╗ ███████╗████████╗██╗   ██╗██████╗ ███████╗",
    "██╔══██╗██╔════╝╚══██╔══╝╚██╗ ██╔╝██╔══██╗██╔════╝",
    "██████╔╝█████╗     ██║    ╚████╔╝ ██████╔╝█████╗",
    "██╔══██╗██╔══╝     ██║     ╚██╔╝  ██╔═══╝ ██╔══╝",
    "██║  ██║███████╗   ██║      ██║   ██║     ███████╗",
    "╚═╝  ╚═╝╚══════╝   ╚═╝      ╚═╝   ╚═╝     ╚══════╝",
];
const LEFT_BRACE: [&str; 6] = ["╭", "│", "┘", "┐", "│", "╰"];
const RIGHT_BRACE: [&str; 6] = ["╮", "│", "└", "┌", "│", "╯"];
const ART_WIDTH: usize = 50;

/// The art and its braces, with a space on each side of the art.
pub const WIDTH: usize = ART_WIDTH + 4;

/// The block art where it fits in `width`, or the braced word on one line.
pub fn lines(width: usize) -> Vec<Line<'static>> {
    let brace = Style::new().fg(theme::SUBTLE);
    let name = Style::new().fg(theme::IRIS);
    if width < WIDTH {
        return vec![Line::from(vec![
            Span::styled("{", brace),
            Span::styled("retype", name),
            Span::styled("}", brace),
        ])];
    }
    (0..ART.len())
        .map(|row| {
            Line::from(vec![
                Span::styled(LEFT_BRACE[row], brace),
                Span::raw(" "),
                Span::styled(format!("{:<ART_WIDTH$}", ART[row]), name),
                Span::raw(" "),
                Span::styled(RIGHT_BRACE[row], brace),
            ])
        })
        .collect()
}
