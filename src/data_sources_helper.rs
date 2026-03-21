use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::models::{
    ArticleDetail, CricketStatus, EconomyData, F1Data, F1ParticipantDetail, F1RaceDetail,
    FootballData, Headline, MarketSnapshot, MatchDetail, SpaceData, TeamDetail,
};
use super::parsers::{
    parse_article_detail, parse_cricket_feed, parse_economy_feed, parse_f1_feed,
    parse_f1_participant_detail, parse_f1_race_detail, parse_football_feed, parse_headlines_feed,
    parse_iss_orbit, parse_markets, parse_match_detail, parse_space_feed, parse_space_telemetry,
    parse_team_detail,
};

pub fn fetch_markets() -> Result<Vec<MarketSnapshot>, String> {
    let output = run_helper(["markets"])?;
    parse_markets(&output)
}

pub fn fetch_headlines_feed() -> Result<Vec<Headline>, String> {
    let output = run_helper(["headlines"])?;
    parse_headlines_feed(&output)
}

pub fn fetch_football() -> Result<FootballData, String> {
    let output = run_helper(["football"])?;
    parse_football_feed(&output)
}

pub fn fetch_cricket_feed() -> Result<CricketStatus, String> {
    let output = run_helper(["cricket"])?;
    parse_cricket_feed(&output)
}

pub fn fetch_space_feed() -> Result<SpaceData, String> {
    let output = run_helper(["space"])?;
    parse_space_feed(&output)
}

pub fn fetch_economy_feed() -> Result<EconomyData, String> {
    let output = run_helper(["economy"])?;
    parse_economy_feed(&output)
}

pub fn fetch_f1_feed() -> Result<F1Data, String> {
    let output = run_helper(["f1"])?;
    parse_f1_feed(&output)
}

pub fn fetch_f1_race_detail(round: u32) -> Result<F1RaceDetail, String> {
    let round_text = round.to_string();
    let output = run_helper(["f1race", round_text.as_str()])?;
    parse_f1_race_detail(&output)
}

pub fn fetch_f1_participant_detail(
    kind: &str,
    participant_id: &str,
) -> Result<F1ParticipantDetail, String> {
    let output = run_helper(["f1participant", kind, participant_id])?;
    parse_f1_participant_detail(&output)
}

pub fn fetch_team_detail(team_slug: &str, team_name: &str) -> Result<TeamDetail, String> {
    let output = run_helper(["team", team_slug, team_name])?;
    parse_team_detail(&output)
}

pub fn fetch_article_detail(link: &str) -> Result<ArticleDetail, String> {
    let output = run_helper(["news", link])?;
    parse_article_detail(&output)
}

pub fn fetch_match_detail(match_path: &str) -> Result<MatchDetail, String> {
    let output = run_helper(["match", match_path])?;
    parse_match_detail(&output)
}

pub fn fetch_iss_telemetry() -> Result<SpaceData, String> {
    let output = run_helper(["isslive"])?;
    parse_space_telemetry(&output)
}

pub fn fetch_iss_orbit() -> Result<Vec<(f64, f64)>, String> {
    let output = run_helper(["issorbit"])?;
    parse_iss_orbit(&output)
}

fn run_helper<const N: usize>(args: [&str; N]) -> Result<String, String> {
    let script_path = helper_script_path()?;
    let output = Command::new("python3")
        .arg(&script_path)
        .args(args)
        .output()
        .map_err(|error| {
            format!(
                "failed to start python3 helper at {}: {error}",
                script_path.display()
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "helper exited unsuccessfully".to_string()
        } else {
            stderr
        });
    }

    String::from_utf8(output.stdout)
        .map_err(|error| format!("helper output was not utf-8: {error}"))
}

fn helper_script_path() -> Result<PathBuf, String> {
    let candidates = helper_script_candidates();

    if let Some(path) = candidates.iter().find(|path| path.is_file()) {
        return Ok(path.clone());
    }

    Err(format!(
        "could not locate fetch_data.py; checked {}",
        candidates
            .into_iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

fn helper_script_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(path) = env::var_os("AMSDASH_HELPER") {
        candidates.push(PathBuf::from(path));
    }

    if let Ok(exe_path) = env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("fetch_data.py"));

            if let Some(contents_dir) = exe_dir.parent() {
                candidates.push(contents_dir.join("Resources").join("fetch_data.py"));
            }
        }
    }

    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("scripts")
            .join("fetch_data.py"),
    );

    candidates
}
