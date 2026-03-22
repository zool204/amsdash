pub fn densify_track(track: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if track.len() < 2 {
        return track.to_vec();
    }

    let mut dense = Vec::with_capacity(track.len() * 6);
    for segment in track.windows(2) {
        let [start, end] = segment else {
            continue;
        };
        let mut delta_lon = end.0 - start.0;
        if delta_lon > 180.0 {
            delta_lon -= 360.0;
        } else if delta_lon < -180.0 {
            delta_lon += 360.0;
        }
        let delta_lat = end.1 - start.1;
        let steps = ((delta_lon.abs().max(delta_lat.abs()) / 0.35).ceil() as usize).clamp(1, 64);
        for step in 0..steps {
            let fraction = step as f64 / steps as f64;
            dense.push((
                wrap_longitude(start.0 + delta_lon * fraction),
                (start.1 + delta_lat * fraction).clamp(-89.5, 89.5),
            ));
        }
    }

    if let Some(last) = track.last() {
        dense.push((wrap_longitude(last.0), last.1.clamp(-89.5, 89.5)));
    }
    dense
}

fn shortest_longitude_delta(start: f64, end: f64) -> f64 {
    let mut delta = end - start;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    delta
}

pub fn orbit_segments(track: &[(f64, f64)]) -> Vec<((f64, f64), (f64, f64))> {
    let mut segments = Vec::new();
    let edge_lon = 179.95;
    for pair in track.windows(2) {
        let [start, end] = pair else {
            continue;
        };
        let start_lon = wrap_longitude(start.0);
        let start_lat = start.1.clamp(-89.5, 89.5);
        let end_lat = end.1.clamp(-89.5, 89.5);
        let delta_lon = shortest_longitude_delta(start_lon, end.0);
        let end_unwrapped = start_lon + delta_lon;

        if delta_lon.abs() < f64::EPSILON {
            segments.push(((start_lon, start_lat), (start_lon, end_lat)));
            continue;
        }

        if end_unwrapped > 180.0 {
            let boundary_lon = edge_lon;
            let fraction = ((boundary_lon - start_lon) / delta_lon).clamp(0.0, 1.0);
            let boundary_lat = start_lat + (end_lat - start_lat) * fraction;
            segments.push(((start_lon, start_lat), (boundary_lon, boundary_lat)));
            segments.push((
                (-edge_lon, boundary_lat),
                (wrap_longitude(end_unwrapped), end_lat),
            ));
        } else if end_unwrapped < -180.0 {
            let boundary_lon = -edge_lon;
            let fraction = ((boundary_lon - start_lon) / delta_lon).clamp(0.0, 1.0);
            let boundary_lat = start_lat + (end_lat - start_lat) * fraction;
            segments.push(((start_lon, start_lat), (boundary_lon, boundary_lat)));
            segments.push((
                (edge_lon, boundary_lat),
                (wrap_longitude(end_unwrapped), end_lat),
            ));
        } else {
            segments.push(((start_lon, start_lat), (end_unwrapped, end_lat)));
        }
    }
    segments
}

pub fn orbit_seam_points(track: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    let edge_lon = 179.95;
    for pair in track.windows(2) {
        let [start, end] = pair else {
            continue;
        };
        let start_lon = wrap_longitude(start.0);
        let start_lat = start.1.clamp(-89.5, 89.5);
        let end_lat = end.1.clamp(-89.5, 89.5);
        let delta_lon = shortest_longitude_delta(start_lon, end.0);
        let end_unwrapped = start_lon + delta_lon;

        if end_unwrapped > 180.0 {
            let fraction = ((edge_lon - start_lon) / delta_lon).clamp(0.0, 1.0);
            let boundary_lat = start_lat + (end_lat - start_lat) * fraction;
            points.extend_from_slice(&[
                (edge_lon, boundary_lat),
                (180.0, boundary_lat),
                (-180.0, boundary_lat),
                (-edge_lon, boundary_lat),
            ]);
        } else if end_unwrapped < -180.0 {
            let fraction = ((-edge_lon - start_lon) / delta_lon).clamp(0.0, 1.0);
            let boundary_lat = start_lat + (end_lat - start_lat) * fraction;
            points.extend_from_slice(&[
                (-edge_lon, boundary_lat),
                (-180.0, boundary_lat),
                (180.0, boundary_lat),
                (edge_lon, boundary_lat),
            ]);
        }
    }
    points
}

pub fn orbit_display_points(segments: &[((f64, f64), (f64, f64))]) -> Vec<(f64, f64)> {
    let mut points = Vec::with_capacity(segments.len() * 8);
    for (start, end) in segments {
        let delta_lon = end.0 - start.0;
        let delta_lat = end.1 - start.1;
        let steps = ((delta_lon.abs().max(delta_lat.abs()) / 0.25).ceil() as usize).clamp(1, 96);
        for step in 0..=steps {
            let fraction = step as f64 / steps as f64;
            points.push((
                wrap_longitude(start.0 + delta_lon * fraction),
                (start.1 + delta_lat * fraction).clamp(-89.5, 89.5),
            ));
        }
    }
    points
}

pub fn iss_moving_east(track: &[(f64, f64)]) -> bool {
    let center = track.len() / 2;
    let Some(current) = track.get(center) else {
        return true;
    };
    let Some(next) = track.get(center.saturating_add(1)) else {
        return true;
    };
    let delta = shortest_longitude_delta(current.0, next.0);
    delta >= 0.0
}

pub fn wrap_longitude(longitude: f64) -> f64 {
    let mut value = longitude;
    while value > 180.0 {
        value -= 360.0;
    }
    while value < -180.0 {
        value += 360.0;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::{
        densify_track, iss_moving_east, orbit_display_points, orbit_seam_points, orbit_segments,
        wrap_longitude,
    };

    #[test]
    fn wrap_longitude_normalizes_bounds() {
        assert_eq!(wrap_longitude(190.0), -170.0);
        assert_eq!(wrap_longitude(-190.0), 170.0);
    }

    #[test]
    fn densify_track_preserves_last_point() {
        let track = vec![(179.0, 10.0), (-179.0, 11.0)];
        let dense = densify_track(&track);
        assert_eq!(dense.last().copied(), Some((-179.0, 11.0)));
        assert!(dense.len() > track.len());
    }

    #[test]
    fn orbit_segments_split_dateline_crossings() {
        let segments = orbit_segments(&[(179.0, 5.0), (-179.0, 6.0)]);
        assert!(segments.len() > 1);
        assert!(
            segments
                .iter()
                .any(|(start, end)| { start.0.abs() > 179.9 || end.0.abs() > 179.9 })
        );
    }

    #[test]
    fn orbit_display_points_expand_segments() {
        let points = orbit_display_points(&[((0.0, 0.0), (1.0, 1.0))]);
        assert!(points.len() > 2);
    }

    #[test]
    fn orbit_seam_points_cover_both_edges() {
        let points = orbit_seam_points(&[(179.0, 5.0), (-179.0, 6.0)]);
        assert!(points.iter().any(|point| point.0 == 180.0));
        assert!(points.iter().any(|point| point.0 == -180.0));
    }

    #[test]
    fn detects_eastbound_motion() {
        assert!(iss_moving_east(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]));
        assert!(!iss_moving_east(&[(2.0, 0.0), (1.0, 0.0), (0.0, 0.0)]));
    }
}
