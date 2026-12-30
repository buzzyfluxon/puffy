// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use std::cmp::Ordering;
use std::io::Read;
use std::time::Duration;

const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";

pub(crate) fn client(seconds: u64) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(seconds))
        .https_only(true)
        .user_agent(AGENT)
        .build()
        .map_err(|error| error.to_string())
}

pub(crate) fn get(
    client: &reqwest::blocking::Client,
    url: &str,
    limit: u64,
) -> Result<Vec<u8>, String> {
    let answer = client
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| plain(&error))?;
    read(answer, limit)
}

pub(crate) fn read(answer: reqwest::blocking::Response, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    answer
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("The answer is larger than expected.".into());
    }
    Ok(bytes)
}

pub(crate) fn text(
    client: &reqwest::blocking::Client,
    url: &str,
    limit: u64,
) -> Result<String, String> {
    get(client, url, limit).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn plain(error: &reqwest::Error) -> String {
    match error.status() {
        Some(status) => format!("The server answered {status}."),
        None if error.is_timeout() => "The server took too long to answer.".into(),
        None if error.is_connect() => "The server could not be reached.".into(),
        None => "The answer could not be read.".into(),
    }
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .split(|letter: char| !letter.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(u64::MAX))
        .collect()
}

pub fn compare(a: &str, b: &str) -> Ordering {
    let (a, b) = (numbers(a), numbers(b));
    let at = |list: &[u64], index: usize| list.get(index).copied().unwrap_or(0);
    (0..a.len().max(b.len()))
        .map(|index| at(&a, index).cmp(&at(&b, index)))
        .find(|order| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

pub fn is_newer(latest: &str, installed: &str) -> bool {
    !numbers(latest).is_empty()
        && !numbers(installed).is_empty()
        && compare(latest, installed).is_gt()
}

pub(crate) fn us_date(raw: &str) -> Option<String> {
    let mut parts = raw.trim().split('/');
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let year: u32 = parts.next()?.parse().ok()?;
    let real = (1..=12).contains(&month) && (1..=31).contains(&day) && (1990..2200).contains(&year);
    (parts.next().is_none() && real).then(|| format!("{year}-{month:02}-{day:02}"))
}

pub(crate) fn unescape(text: &str) -> String {
    text.replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

pub(crate) fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut inside = false;
    for letter in html.chars() {
        match letter {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(letter),
            _ => {}
        }
    }
    unescape(&out.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub(crate) fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<(&'a str, &'a str)> {
    let rest = &text[text.find(start)? + start.len()..];
    let stop = rest.find(end)?;
    Some((&rest[..stop], &rest[stop + end.len()..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(is_newer("621.47", "617.42"));
        assert!(!is_newer("1.6.8", "1.14.5"), "an older list is no update");
        assert!(!is_newer("2.0", "2.0.0.0"));
        assert!(!is_newer("Unknown", "1.0") && !is_newer("1.0", ""));
        assert_eq!(compare("v3.2.38", "3.2.38"), Ordering::Equal);
    }

    #[test]
    fn dates_of_the_catalog() {
        assert_eq!(us_date("10/2/2025").as_deref(), Some("2025-10-02"));
        assert_eq!(us_date("n/a"), None);
        assert_eq!(us_date("13/40/2025"), None);
    }

    #[test]
    fn html_to_text() {
        assert_eq!(
            strip_tags("<a>\n Upgrade &amp;  <b>Servicing</b></a>"),
            "Upgrade & Servicing"
        );
        assert_eq!(between("a[b]c", "[", "]"), Some(("b", "c")));
        assert_eq!(between("a[b", "[", "]"), None);
    }
}
