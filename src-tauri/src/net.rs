// Small HTTPS GET for desktop widgets. Only the free, key-less public APIs
// that SPINNAKER's widgets use are allowed, so a page cannot turn this into
// a general proxy. Responses are capped at 2 MB.
use std::io::Read;
use std::time::Duration;

const ALLOWED: &[&str] = &[
    "https://api.frankfurter.dev/v1/",
    "https://api.coingecko.com/api/v3/",
    "https://zenquotes.io/api/",
    "https://api.wikimedia.org/feed/v1/wikipedia/",
    "https://date.nager.at/api/v3/",
    "https://earthquake.usgs.gov/earthquakes/feed/v1.0/",
    "https://air-quality-api.open-meteo.com/v1/",
    "https://hacker-news.firebaseio.com/v0/",
    "https://uselessfacts.jsph.pl/api/v2/",
    "https://images-api.nasa.gov/search?",
    "https://api.wheretheiss.at/v1/",
    "https://api.open-meteo.com/v1/forecast?",
    "https://ipwho.is/",
    "https://query1.finance.yahoo.com/v8/finance/chart/",
    "https://api.mymemory.translated.net/get?",
    "https://news.google.com/rss",
    "https://hn.algolia.com/api/v1/search",
    "https://api.spaceflightnewsapi.net/v4/articles/",
    "https://ll.thespacedevs.com/2.2.0/launch/upcoming/",
    "https://v2.jokeapi.dev/joke/",
    "https://api.alternative.me/fng/",
    "https://services.swpc.noaa.gov/products/",
];

#[tauri::command]
pub async fn http_get(url: String) -> Result<String, String> {
    if !ALLOWED.iter().any(|a| url.starts_with(a)) || url.contains("..") || url.contains('@') {
        return Err("This address is not on the widget list".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let resp = ureq::get(&url)
            .set("User-Agent", "SPINNAKER-widgets")
            .set("Accept", "application/json, application/rss+xml, application/xml;q=0.9, */*;q=0.5")
            .timeout(Duration::from_secs(20))
            .call()
            .map_err(|e| e.to_string())?;
        let mut body = String::new();
        resp.into_reader().take(2_000_000).read_to_string(&mut body).map_err(|e| e.to_string())?;
        Ok(body)
    })
    .await
    .map_err(|e| e.to_string())?
}
