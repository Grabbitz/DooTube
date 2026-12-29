//! Opt-in lookups: send just artist and title, match duration locally.
use crate::power_services::http_agent;
use serde_json::Value;
use std::{sync::LazyLock, time::Duration};
use url::Url;

static HTTP: LazyLock<ureq::Agent> = LazyLock::new(|| http_agent(Duration::from_secs(6)));

pub struct Match {
    pub source: &'static str,
    pub text: String,
    pub times: Vec<u64>,
}

fn get(url: Url) -> Option<Value> {
    let mut response = HTTP
        .get(url.as_str())
        .header(
            "User-Agent",
            concat!(
                "DooTube/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/Grabbitz/DooTube)"
            ),
        )
        .call()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(2_000_000)
        .read_to_string()
        .ok()?;
    serde_json::from_str(&body).ok()
}

fn clean_title(title: &str) -> &str {
    let title = title.trim();
    for suffix in [
        "(official music video)",
        "(official video)",
        "(official audio)",
        "(lyrics)",
        "[official mv]",
        "(lyric video)",
    ] {
        if let Some(i) = title.len().checked_sub(suffix.len())
            && title
                .get(i..)
                .is_some_and(|s| s.eq_ignore_ascii_case(suffix))
        {
            return title[..i].trim_end();
        }
    }
    title
}

fn lrc(input: &str) -> Option<Match> {
    let mut rows = Vec::new();
    for line in input.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some((stamp, tail)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
            let Some((min, sec)) = stamp.split_once(':') else {
                break;
            };
            let (Ok(m), Ok(s)) = (min.parse::<u32>(), sec.parse::<f64>()) else {
                break;
            };
            if !(0.0..60.).contains(&s) {
                break;
            }
            stamps.push(u64::from(m) * 60000 + (s * 1000.).round() as u64);
            rest = tail.trim_start();
        }
        if !rest.is_empty() {
            for t in stamps {
                if rows.len() >= 1000 {
                    return None;
                }
                rows.push((t, rest));
            }
        }
    }
    if rows.len() < 2 {
        return None;
    }
    rows.sort_by_key(|row| row.0);
    let (times, lines): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    let text = lines.join("\n");
    Some(Match {
        source: "LRCLIB",
        text,
        times,
    })
}

fn plain(value: &Value, source: &'static str) -> Option<Match> {
    let text = value.as_str()?.trim();
    (!text.is_empty() && text.len() <= 100_000).then(|| Match {
        source,
        text: text.to_owned(),
        times: vec![],
    })
}

fn best(data: &Value, title: &str, artist: &str, duration: u32) -> Option<Match> {
    let mut choices = Vec::new();
    for item in data.as_array()? {
        let (Some(name), Some(by)) = (item["trackName"].as_str(), item["artistName"].as_str())
        else {
            continue;
        };
        if clean_title(name).to_lowercase() != title.to_lowercase()
            || by.trim().to_lowercase() != artist.to_lowercase()
        {
            continue;
        }
        let delta = (item["duration"].as_f64().unwrap_or_default() - duration as f64).abs();
        if duration != 0 && delta > 5. {
            continue;
        }
        choices.push((delta, item));
    }
    choices.sort_by(|a, b| a.0.total_cmp(&b.0));
    choices
        .iter()
        .find_map(|(_, item)| lrc(item["syncedLyrics"].as_str()?))
        .or_else(|| {
            choices
                .iter()
                .find_map(|(_, item)| plain(&item["plainLyrics"], "LRCLIB"))
        })
}

#[derive(Clone, Copy)]
pub enum Provider {
    Lrclib,
    Ovh,
}

pub fn lookup(provider: Provider, title: &str, artist: &str, duration: u32) -> Option<Match> {
    let title = clean_title(title);
    let artist = artist
        .trim()
        .strip_suffix(" - Topic")
        .unwrap_or(artist.trim());
    if title.is_empty() || artist.is_empty() || title.len() + artist.len() > 1024 {
        return None;
    }
    if matches!(provider, Provider::Lrclib) {
        let url = Url::parse_with_params(
            "https://lrclib.net/api/search",
            [("track_name", title), ("artist_name", artist)],
        )
        .ok()?;
        return best(&get(url)?, title, artist, duration);
    }
    let mut url = Url::parse("https://api.lyrics.ovh/v1").ok()?;
    url.path_segments_mut().ok()?.extend([artist, title]);
    plain(&get(url)?["lyrics"], "lyrics.ovh")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_recording_and_orders_repeated_timestamps() {
        let data = serde_json::json!([
            {"trackName":"เพลง", "artistName":"Other", "duration": 140, "syncedLyrics":"[00:01]Wrong\n[00:02]artist"},
            {"trackName":"เพลง", "artistName":"Band", "duration": 200, "syncedLyrics":"[00:01]Wrong\n[00:02]length"},
            {"trackName":"เพลง", "artistName":"Band", "duration": 140, "plainLyrics":"plain"},
            {"trackName":"เพลง", "artistName":"Band", "duration": 141, "syncedLyrics":"[ar:Band]\n[00:01.50][01:04]One\n[00:03.025]Two"}
        ]);
        let hit = best(&data, clean_title("เพลง (Official Video)"), "band", 140).unwrap();
        assert_eq!(hit.times, [1500, 3025, 64000]);
        assert_eq!(hit.text, "One\nTwo\nOne");
        assert!(best(&data, "เพลง (Live)", "band", 140).is_none());
        assert!(best(&data, "เพลง", "Band", 80).is_none());
    }
    #[test]
    fn malformed_timing_keeps_plain_text() {
        let data = serde_json::json!([{"trackName":"Song", "artistName":"Band", "syncedLyrics":"[00:NaN]Bad", "plainLyrics":"words"}]);
        let hit = best(&data, "Song", "Band", 0).unwrap();
        assert_eq!(hit.text, "words");
        assert!(hit.times.is_empty());
    }
}
