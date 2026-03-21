use amsdash::data_sources::{
    F1ClassificationEntry, F1ConstructorWeekendRow, F1DriverWeekend, F1ParticipantDetail,
    F1ParticipantKind, MatchDetail, StockCard,
};
use amsdash::detail_text::{
    f1_classification_lines, f1_participant_detail_lines, match_event_lines,
};
use amsdash::space_map::{
    densify_track, iss_moving_east, orbit_display_points, orbit_segments, wrap_longitude,
};
use amsdash::ui_helpers::{centered_rect, loading_bar, loading_status, pad_column, trim_label};
use ratatui::layout::Rect;

#[test]
fn stock_card_change_label_formats_sign() {
    let rising = StockCard {
        symbol: "META".to_string(),
        label: "Meta".to_string(),
        price: 100.0,
        change_pct: 1.234,
        period_label: "1W".to_string(),
        start_label: String::new(),
        end_label: String::new(),
        low: 95.0,
        high: 101.0,
        series: vec![1.0, 2.0],
    };
    let falling = StockCard {
        change_pct: -2.0,
        ..rising.clone()
    };

    assert_eq!(rising.change_label(), "+1.23%");
    assert_eq!(falling.change_label(), "-2.00%");
}

#[test]
fn public_ui_helpers_behave_as_expected() {
    assert_eq!(trim_label("Andrea Kimi Antonelli", 8), "Andrea …");
    assert_eq!(pad_column("Lewis", 8), "Lewis   ");
    assert_eq!(loading_status(2), "Loading..");
    assert_eq!(loading_bar(3, 12).chars().count(), 10);
    assert_eq!(
        centered_rect(50, 50, Rect::new(0, 0, 100, 40)),
        Rect::new(25, 10, 50, 20)
    );
}

#[test]
fn public_space_map_helpers_cover_wraps() {
    assert_eq!(wrap_longitude(190.0), -170.0);
    assert!(iss_moving_east(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]));

    let dense = densify_track(&[(179.0, 5.0), (-179.0, 6.0)]);
    assert!(dense.len() > 2);

    let segments = orbit_segments(&dense);
    assert!(!segments.is_empty());

    let points = orbit_display_points(&segments);
    assert!(points.len() >= segments.len());
}

#[test]
fn public_detail_text_helpers_render_expected_content() {
    let detail = MatchDetail {
        scorers: vec!["Simms 12".to_string()],
        ..MatchDetail::default()
    };
    let rendered_events = match_event_lines(&detail, None)
        .iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rendered_events.contains("Scorers"));
    assert!(rendered_events.contains("Simms 12"));

    let driver_detail = F1ParticipantDetail {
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
    let rendered_driver = f1_participant_detail_lines(&driver_detail)
        .iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rendered_driver.contains("Chinese Grand Prix"));

    let constructor_detail = F1ParticipantDetail {
        kind: F1ParticipantKind::Constructor,
        id: "mclaren".to_string(),
        name: "McLaren".to_string(),
        subtitle: String::new(),
        points: 8,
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
    let rendered_constructor = f1_participant_detail_lines(&constructor_detail)
        .iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rendered_constructor.contains("Weekend points 8"));

    let rendered_classification = f1_classification_lines(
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
    )
    .iter()
    .map(|line| line.to_string())
    .collect::<Vec<_>>()
    .join("\n");
    assert!(rendered_classification.contains("FL 1:35.275"));
}
