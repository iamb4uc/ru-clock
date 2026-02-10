use std::time::Duration;

use reqwest::blocking::Client;
use serde::Deserialize;

pub fn geocode(query: &str) -> Result<Option<(f64, f64, String)>, String> {
    if query.trim().is_empty() {
        return Ok(None);
    }

    let client = Client::builder()
        .user_agent("ru-clock/0.1 (https://github.com/)")
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| format!("geocode client: {e}"))?;

    let resp = client
        .get("https://nominatim.openstreetmap.org/search")
        .query(&[("q", query), ("format", "jsonv2"), ("limit", "1")])
        .send()
        .map_err(|e| format!("geocode net: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("geocode http {}", resp.status()));
    }

    let results: Vec<Nominatim> = resp.json().map_err(|e| format!("geocode parse: {e}"))?;

    if let Some(first) = results.into_iter().next() {
        Ok(Some((first.lat, first.lon, first.display_name)))
    } else {
        Ok(None)
    }
}

#[derive(Debug, Deserialize)]
struct Nominatim {
    lat: f64,
    lon: f64,
    display_name: String,
}
