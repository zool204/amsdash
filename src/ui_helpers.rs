use ratatui::layout::{Constraint, Direction, Layout, Rect};

pub fn pad_column(value: &str, width: usize) -> String {
    format!("{:<width$}", trim_label(value, width), width = width)
}

pub fn loading_status(tick: usize) -> &'static str {
    match tick % 4 {
        0 => "Loading",
        1 => "Loading.",
        2 => "Loading..",
        _ => "Loading...",
    }
}

pub fn loading_bar(tick: usize, width: usize) -> String {
    let usable = width.saturating_sub(8).clamp(8, 24);
    let filled = (tick % (usable + 1)).min(usable);
    let mut bar = String::from("[");
    for index in 0..usable {
        if index < filled {
            bar.push('=');
        } else {
            bar.push('·');
        }
    }
    bar.push(']');
    bar
}

pub fn centered_rect(percent_x: u16, percent_y: u16, rect: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(rect);
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);
    horizontal[1]
}

pub fn trim_label(value: &str, max_width: usize) -> String {
    if value.chars().count() <= max_width {
        return value.to_string();
    }
    let mut shortened = String::new();
    for ch in value.chars().take(max_width.saturating_sub(1)) {
        shortened.push(ch);
    }
    shortened.push('…');
    shortened
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::{centered_rect, loading_bar, loading_status, pad_column, trim_label};

    #[test]
    fn trim_label_adds_ellipsis_when_needed() {
        assert_eq!(trim_label("McLaren Mercedes", 8), "McLaren…");
        assert_eq!(trim_label("Ferrari", 8), "Ferrari");
    }

    #[test]
    fn pad_column_left_aligns_trimmed_value() {
        assert_eq!(pad_column("Alexander Albon", 8), "Alexand…");
        assert_eq!(pad_column("Lando", 8), "Lando   ");
    }

    #[test]
    fn loading_helpers_cycle_and_bound_width() {
        assert_eq!(loading_status(0), "Loading");
        assert_eq!(loading_status(3), "Loading...");
        assert_eq!(loading_bar(2, 10).chars().count(), 10);
        assert_eq!(loading_bar(40, 200).chars().count(), 26);
    }

    #[test]
    fn centered_rect_returns_middle_window() {
        let rect = centered_rect(50, 50, Rect::new(0, 0, 100, 40));
        assert_eq!(rect, Rect::new(25, 10, 50, 20));
    }
}
