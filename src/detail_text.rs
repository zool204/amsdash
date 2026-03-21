use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::data_sources::{
    F1ClassificationEntry, F1ParticipantDetail, F1ParticipantKind, F1QualifyingEntry, F1RaceDetail,
    F1SprintQualifyingEntry, MatchDetail,
};
use crate::ui_helpers::pad_column;

const F1_RACE_DETAIL_DRIVER_WIDTH: usize = 22;
const F1_RACE_DETAIL_TEAM_WIDTH: usize = 10;
const F1_RACE_DETAIL_SPRINT_DRIVER_WIDTH: usize = 28;
const F1_RACE_DETAIL_SPRINT_TEAM_WIDTH: usize = 14;

pub fn match_event_lines(
    detail: &MatchDetail,
    fallback_scorers: Option<&str>,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();

    if !detail.scorers.is_empty() {
        lines.push(Line::from(Span::styled(
            "Scorers",
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.scorers {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
        lines.push(Line::from(Span::raw("")));
    } else if let Some(fallback) = fallback_scorers {
        lines.push(Line::from(Span::styled(
            "Scorers",
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::raw(format!("• {fallback}"))));
        lines.push(Line::from(Span::raw("")));
    }

    if !detail.bookings.is_empty() {
        lines.push(Line::from(Span::styled(
            "Bookings",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.bookings {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
        lines.push(Line::from(Span::raw("")));
    }

    if !detail.dismissals.is_empty() {
        lines.push(Line::from(Span::styled(
            "Sending Offs",
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.dismissals {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
        lines.push(Line::from(Span::raw("")));
    }

    if !detail.notes.is_empty() {
        lines.push(Line::from(Span::styled(
            "Other Match Events",
            Style::default()
                .fg(Color::Rgb(136, 180, 222))
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.notes {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No detailed match events are available yet for this fixture.",
            Style::default().fg(Color::Gray),
        )));
    }

    lines
}

pub fn match_lineup_lines(
    team_name: &str,
    manager: &str,
    starters: &[String],
    substitutes: &[String],
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if team_name.is_empty() || (starters.is_empty() && substitutes.is_empty() && manager.is_empty())
    {
        return lines;
    }

    lines.push(Line::from(Span::styled(
        team_name.to_string(),
        Style::default()
            .fg(Color::Rgb(136, 180, 222))
            .add_modifier(Modifier::BOLD),
    )));
    if !manager.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("Manager: {manager}"),
            Style::default().fg(Color::Gray),
        )));
    }
    if !starters.is_empty() {
        lines.push(Line::from(Span::styled(
            "Starting XI",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )));
        for item in starters {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
    }
    if !substitutes.is_empty() {
        lines.push(Line::from(Span::styled(
            "Substitutes",
            Style::default()
                .fg(Color::Gray)
                .add_modifier(Modifier::BOLD),
        )));
        for item in substitutes {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
    }
    lines
}

pub fn f1_participant_detail_lines(detail: &F1ParticipantDetail) -> Vec<Line<'static>> {
    match detail.kind {
        F1ParticipantKind::Driver => {
            let mut lines = vec![Line::from(Span::styled(
                format!(
                    "{} {} {} {} {} {} {}",
                    pad_column("Rnd", 3),
                    pad_column("Race", 24),
                    pad_column("Qual", 5),
                    pad_column("Sprint", 6),
                    pad_column("Grid", 4),
                    pad_column("Race", 5),
                    pad_column("Pts", 4),
                ),
                Style::default().fg(Color::DarkGray),
            ))];
            for row in &detail.driver_weekends {
                lines.push(Line::from(Span::raw(format!(
                    "{} {} {} {} {} {} {}",
                    pad_column(&row.round.to_string(), 3),
                    pad_column(&row.race_name, 24),
                    pad_column(blank_if_empty(&row.qualifying), 5),
                    pad_column(blank_if_empty(&row.sprint), 6),
                    pad_column(blank_if_empty(&row.grid), 4),
                    pad_column(blank_if_empty(&row.finish), 5),
                    format!("{:>4}", row.points),
                ))));
            }
            lines
        }
        F1ParticipantKind::Constructor => {
            let mut lines = Vec::new();
            let mut index = 0usize;
            while index < detail.constructor_weekends.len() {
                let round = detail.constructor_weekends[index].round;
                let race_name = detail.constructor_weekends[index].race_name.clone();
                let mut total_points = 0u32;
                let start = index;
                while index < detail.constructor_weekends.len()
                    && detail.constructor_weekends[index].round == round
                    && detail.constructor_weekends[index].race_name == race_name
                {
                    total_points += detail.constructor_weekends[index].points;
                    index += 1;
                }
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("R{:02} ", round),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled(
                        race_name.clone(),
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("  "),
                    Span::styled(
                        format!("Weekend points {total_points}"),
                        Style::default().fg(Color::LightGreen),
                    ),
                ]));
                lines.push(Line::from(Span::styled(
                    format!(
                        "{} {} {} {} {} {}",
                        pad_column("Driver", 22),
                        pad_column("Qual", 5),
                        pad_column("Sprint", 6),
                        pad_column("Grid", 4),
                        pad_column("Race", 5),
                        pad_column("Pts", 4),
                    ),
                    Style::default().fg(Color::DarkGray),
                )));
                for row in &detail.constructor_weekends[start..index] {
                    lines.push(Line::from(Span::raw(format!(
                        "{} {} {} {} {} {}",
                        pad_column(&row.driver, 22),
                        pad_column(blank_if_empty(&row.qualifying), 5),
                        pad_column(blank_if_empty(&row.sprint), 6),
                        pad_column(blank_if_empty(&row.grid), 4),
                        pad_column(blank_if_empty(&row.finish), 5),
                        format!("{:>4}", row.points),
                    ))));
                }
                lines.push(Line::from(Span::raw("")));
            }
            lines
        }
    }
}

pub fn f1_race_detail_max_lines(detail: &F1RaceDetail) -> usize {
    [
        f1_qualifying_lines("Qualifying", &detail.qualifying_results).len(),
        f1_sprint_qualifying_lines("Sprint Qualifying", &detail.sprint_qualifying_results).len(),
        f1_classification_lines("Sprint Race", &detail.sprint_results, None).len(),
        f1_classification_lines(
            "Race Result",
            &detail.race_results,
            (!detail.fastest_lap_driver.is_empty() && !detail.fastest_lap_time.is_empty())
                .then_some((
                    detail.fastest_lap_driver.as_str(),
                    detail.fastest_lap_time.as_str(),
                )),
        )
        .len(),
    ]
    .into_iter()
    .max()
    .unwrap_or(0)
}

pub fn f1_qualifying_lines(title: &str, rows: &[F1QualifyingEntry]) -> Vec<Line<'static>> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        title.to_string(),
        Style::default()
            .fg(Color::LightCyan)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "{} {} {} {} {} {}",
            pad_column("#", 3),
            pad_column("Driver", F1_RACE_DETAIL_DRIVER_WIDTH),
            pad_column("Team", F1_RACE_DETAIL_TEAM_WIDTH),
            pad_column("Q1", 10),
            pad_column("Q2", 10),
            pad_column("Q3", 10),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    for row in rows {
        lines.push(Line::from(Span::raw(format!(
            "{} {} {} {} {} {}",
            pad_column(&row.position.to_string(), 3),
            pad_column(&row.driver, F1_RACE_DETAIL_DRIVER_WIDTH),
            pad_column(&row.constructor, F1_RACE_DETAIL_TEAM_WIDTH),
            pad_column(blank_if_empty(&row.q1), 10),
            pad_column(blank_if_empty(&row.q2), 10),
            pad_column(blank_if_empty(&row.q3), 10),
        ))));
    }
    lines
}

pub fn f1_sprint_qualifying_lines(
    title: &str,
    rows: &[F1SprintQualifyingEntry],
) -> Vec<Line<'static>> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        title.to_string(),
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "{} {} {} {}",
            pad_column("#", 3),
            pad_column("Driver", F1_RACE_DETAIL_SPRINT_DRIVER_WIDTH),
            pad_column("Team", F1_RACE_DETAIL_SPRINT_TEAM_WIDTH),
            pad_column("Grid", 4),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    for row in rows {
        lines.push(Line::from(Span::raw(format!(
            "{} {} {} {}",
            pad_column(&row.position.to_string(), 3),
            pad_column(&row.driver, F1_RACE_DETAIL_SPRINT_DRIVER_WIDTH),
            pad_column(&row.constructor, F1_RACE_DETAIL_SPRINT_TEAM_WIDTH),
            pad_column(blank_if_empty(&row.grid), 4),
        ))));
    }
    lines
}

pub fn f1_classification_lines(
    title: &str,
    rows: &[F1ClassificationEntry],
    fastest_lap: Option<(&str, &str)>,
) -> Vec<Line<'static>> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        title.to_string(),
        Style::default()
            .fg(Color::LightGreen)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "{} {} {} {} {} {} {}",
            pad_column("#", 3),
            pad_column("Driver", F1_RACE_DETAIL_DRIVER_WIDTH),
            pad_column("Team", F1_RACE_DETAIL_TEAM_WIDTH),
            pad_column("Grid", 4),
            pad_column("Laps", 4),
            pad_column("Finish", 12),
            pad_column("Pts", 4),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    for row in rows {
        let base = format!(
            "{} {} {} {} {} {} {}",
            pad_column(&row.position.to_string(), 3),
            pad_column(&row.driver, F1_RACE_DETAIL_DRIVER_WIDTH),
            pad_column(&row.constructor, F1_RACE_DETAIL_TEAM_WIDTH),
            pad_column(blank_if_empty(&row.grid), 4),
            pad_column(blank_if_empty(&row.laps), 4),
            pad_column(blank_if_empty(&row.finish), 12),
            pad_column(blank_if_empty(&row.points), 4),
        );
        if let Some((driver, lap_time)) = fastest_lap
            && row.driver == driver
        {
            lines.push(Line::from(vec![
                Span::styled(
                    base,
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  FL {lap_time}"),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        } else {
            lines.push(Line::from(Span::raw(base)));
        }
    }
    lines
}

fn blank_if_empty(value: &str) -> &str {
    if value.is_empty() { "-" } else { value }
}

#[cfg(test)]
mod tests {
    use crate::data_sources::{
        F1ClassificationEntry, F1ConstructorWeekendRow, F1DriverWeekend, F1ParticipantDetail,
        F1ParticipantKind, MatchDetail,
    };

    use super::{f1_classification_lines, f1_participant_detail_lines, match_event_lines};

    #[test]
    fn match_event_lines_fall_back_to_summary_scorers() {
        let detail = MatchDetail::default();
        let lines = match_event_lines(&detail, Some("Simms 2"));
        let rendered = lines
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("Scorers"));
        assert!(rendered.contains("Simms 2"));
    }

    #[test]
    fn participant_detail_lines_group_constructor_weekends() {
        let detail = F1ParticipantDetail {
            kind: F1ParticipantKind::Constructor,
            id: "mclaren".to_string(),
            name: "McLaren".to_string(),
            subtitle: String::new(),
            points: 10,
            driver_weekends: Vec::new(),
            constructor_weekends: vec![
                F1ConstructorWeekendRow {
                    round: 2,
                    race_name: "Chinese Grand Prix".to_string(),
                    driver: "Lando Norris".to_string(),
                    qualifying: "P6".to_string(),
                    sprint: "P4".to_string(),
                    grid: "6".to_string(),
                    finish: "W".to_string(),
                    points: 5,
                },
                F1ConstructorWeekendRow {
                    round: 2,
                    race_name: "Chinese Grand Prix".to_string(),
                    driver: "Oscar Piastri".to_string(),
                    qualifying: "P5".to_string(),
                    sprint: "P6".to_string(),
                    grid: "5".to_string(),
                    finish: "W".to_string(),
                    points: 3,
                },
            ],
        };
        let rendered = f1_participant_detail_lines(&detail)
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("Weekend points 8"));
        assert!(rendered.contains("Lando Norris"));
        assert!(rendered.contains("Oscar Piastri"));
    }

    #[test]
    fn classification_lines_mark_fastest_lap() {
        let lines = f1_classification_lines(
            "Race Result",
            &[F1ClassificationEntry {
                position: 1,
                driver: "Andrea Kimi Antonelli".to_string(),
                constructor: "Mercedes".to_string(),
                grid: "1".to_string(),
                laps: "56".to_string(),
                finish: "1:33:15.607".to_string(),
                points: "25".to_string(),
            }],
            Some(("Andrea Kimi Antonelli", "1:35.275")),
        );
        let rendered = lines
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("FL 1:35.275"));
    }

    #[test]
    fn participant_detail_lines_render_driver_weekends() {
        let detail = F1ParticipantDetail {
            kind: F1ParticipantKind::Driver,
            id: "norris".to_string(),
            name: "Lando Norris".to_string(),
            subtitle: "McLaren".to_string(),
            points: 15,
            driver_weekends: vec![F1DriverWeekend {
                round: 2,
                race_name: "Chinese Grand Prix".to_string(),
                qualifying: "P6".to_string(),
                sprint: "P4".to_string(),
                grid: "6".to_string(),
                finish: "W".to_string(),
                points: 5,
            }],
            constructor_weekends: Vec::new(),
        };
        let rendered = f1_participant_detail_lines(&detail)
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("Chinese Grand Prix"));
        assert!(rendered.contains("P6"));
    }
}
