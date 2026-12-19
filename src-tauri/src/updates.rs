use crate::error::{invalid, CoreError, CoreResult};
use crate::model::{
    is_local_http_url, is_loopback_url, Flavor, ReleaseInfo, ReleaseManifest, UpdateCheckResult,
    OFFICIAL_CHANGELOG_API_URL, OFFICIAL_CHANGELOG_URL,
};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use url::Url;

const MAX_SOURCE_SIZE: usize = 1024 * 1024;
const MAX_REDIRECTS: usize = 10;
const MAX_CHANGELOG_ENTRIES: usize = 5_000;
const MAX_CHANGELOG_VERSIONS: usize = 10;
const MAX_MANIFEST_RELEASES: usize = 20;
const MAX_RELEASE_NOTES_CHARS: usize = 12_000;
const RELEASE_NOTES_SUFFIX: &str = "\n... Full list on the official changelog.";

pub async fn check_for_updates(source_url: &str) -> CoreResult<UpdateCheckResult> {
    let url = parse_manifest_url(source_url)?;
    let official_source = is_official_changelog(&url);
    let client = build_client(official_source)?;
    if official_source {
        let endpoint = Url::parse(OFFICIAL_CHANGELOG_API_URL).map_err(|_| {
            CoreError::InvalidInput("The official changelog URL is invalid.".into())
        })?;
        return check_changelog_endpoint(&client, &endpoint).await;
    }

    let bytes = fetch_bytes(&client, &url).await?;
    let manifest = parse_manifest(&bytes)?;
    Ok(update_result(manifest.releases, "the manifest"))
}

fn build_client(official_source: bool) -> CoreResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("AuiUpdater/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > MAX_REDIRECTS {
                attempt.error("too many redirects for the version source")
            } else if redirect_allowed(attempt.url(), attempt.previous(), official_source) {
                attempt.follow()
            } else {
                attempt.error("redirect refused by AuiUpdater source rules")
            }
        }))
        .build()
        .map_err(network_error)
}

fn network_error(error: reqwest::Error) -> CoreError {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        message.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    CoreError::Network(message)
}

async fn fetch_bytes(client: &reqwest::Client, url: &Url) -> CoreResult<Vec<u8>> {
    let mut response = client
        .get(url.clone())
        .send()
        .await
        .map_err(network_error)?
        .error_for_status()
        .map_err(network_error)?;

    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        if bytes.len().saturating_add(chunk.len()) > MAX_SOURCE_SIZE {
            return invalid("The version source exceeds the 1 MB limit.");
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn check_changelog_endpoint(
    client: &reqwest::Client,
    endpoint: &Url,
) -> CoreResult<UpdateCheckResult> {
    let bytes = fetch_bytes(client, endpoint).await?;
    let releases = parse_changelog(&bytes)?;
    Ok(update_result(releases, "the official changelog"))
}

fn update_result(releases: Vec<ReleaseInfo>, source: &str) -> UpdateCheckResult {
    let version_count = releases
        .iter()
        .map(|release| release.version.trim())
        .collect::<HashSet<_>>()
        .len();
    UpdateCheckResult {
        checked_at: chrono::Utc::now().to_rfc3339(),
        releases,
        message: if version_count == 0 {
            format!("No version found in {source}.")
        } else {
            format!("{version_count} version(s) found in {source}. No file was downloaded.")
        },
    }
}

fn is_official_changelog(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("atrocity.gg")
        && url.port().is_none()
        && url.path().trim_end_matches('/') == "/changelog"
}

fn redirect_allowed(url: &Url, previous: &[Url], official_source: bool) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    if official_source {
        return url.scheme() == "https"
            && url.host_str() == Some("atrocity.gg")
            && url.port().is_none()
            && url.path().trim_end_matches('/') == "/api/changelog";
    }
    if is_loopback_url(url) {
        return matches!(url.scheme(), "http" | "https") && previous.iter().all(is_loopback_url);
    }
    url.scheme() == "https"
}

pub fn parse_manifest(bytes: &[u8]) -> CoreResult<ReleaseManifest> {
    if bytes.len() > MAX_SOURCE_SIZE {
        return invalid("The version manifest exceeds the 1 MB limit.");
    }
    let mut manifest: ReleaseManifest = serde_json::from_slice(bytes)?;
    if manifest.releases.len() > MAX_MANIFEST_RELEASES {
        return invalid(format!(
            "The manifest contains too many releases (maximum {MAX_MANIFEST_RELEASES})."
        ));
    }
    let mut seen = HashSet::new();
    for release in &mut manifest.releases {
        release.version = release.version.trim().to_string();
        validate_release(release)?;
        let key = (release.flavor, release.version.clone());
        if !seen.insert(key) {
            return invalid(format!(
                "The manifest contains a duplicate release for {} {}",
                release.flavor, release.version
            ));
        }
    }
    Ok(manifest)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangelogEntry {
    id: u64,
    version: String,
    category: String,
    content: String,
    created_at: String,
    #[serde(default)]
    game: Option<String>,
}

struct ChangelogGroup {
    version: String,
    released_at: String,
    entries: Vec<ChangelogEntry>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GameScope {
    Both,
    Retail,
    Forever,
}

fn parse_game_scope(value: &str) -> Option<GameScope> {
    match value.trim().to_ascii_lowercase().as_str() {
        "retail" | "midnight" => Some(GameScope::Retail),
        "forever" => Some(GameScope::Forever),
        "both" => Some(GameScope::Both),
        _ => None,
    }
}

fn scope_matches(scope: GameScope, flavor: Flavor) -> bool {
    match scope {
        GameScope::Both => true,
        GameScope::Retail => flavor == Flavor::Retail,
        GameScope::Forever => flavor == Flavor::Forever,
    }
}

fn strip_bullet(line: &str) -> &str {
    let mut characters = line.char_indices();
    let Some((_, first)) = characters.next() else {
        return line;
    };
    if !matches!(first, '-' | '•' | '*') {
        return line;
    }
    let Some((index, second)) = characters.next() else {
        return line;
    };
    if second.is_whitespace() {
        line[index..].trim_start()
    } else {
        line
    }
}

fn content_line_scope_and_text(line: &str, inherited: GameScope) -> (GameScope, String) {
    let line = strip_bullet(line.trim());
    if line.starts_with('[') {
        if let Some(end) = line.find(']') {
            let tag = &line[1..end];
            let valid_suffix = line[end + 1..]
                .chars()
                .next()
                .map(|character| character.is_whitespace())
                .unwrap_or(true);
            if valid_suffix {
                if let Some(scope) = parse_game_scope(tag) {
                    return (scope, line[end + 1..].trim_start().to_string());
                }
            }
        }
    }

    // Some profile changes use "WoW: Retail: ..." or
    // "WoW: Forever, 1080p: ..." rather than bracketed markers.
    for (name, scope) in [
        ("Retail", GameScope::Retail),
        ("Midnight", GameScope::Retail),
        ("Forever", GameScope::Forever),
    ] {
        let prefix = format!("WoW: {name}");
        let matches_prefix = line
            .get(..prefix.len())
            .map(|candidate| candidate.eq_ignore_ascii_case(&prefix))
            .unwrap_or(false);
        if matches_prefix {
            let rest = &line[prefix.len()..];
            if let Some(rest) = rest.strip_prefix(':').or_else(|| rest.strip_prefix(',')) {
                return (scope, rest.trim_start().to_string());
            }
        }
    }

    (inherited, line.to_string())
}

fn filtered_lines(entry: &ChangelogEntry, flavor: Flavor) -> Vec<String> {
    let inherited = entry
        .game
        .as_deref()
        .and_then(parse_game_scope)
        .unwrap_or(GameScope::Both);
    if !scope_matches(inherited, flavor) {
        return Vec::new();
    }

    entry
        .content
        .lines()
        .filter_map(|line| {
            let (scope, text) = content_line_scope_and_text(line, inherited);
            if scope_matches(scope, flavor) && !text.trim().is_empty() {
                Some(text)
            } else {
                None
            }
        })
        .collect()
}

fn truncate_notes(notes: String) -> String {
    if notes.chars().count() <= MAX_RELEASE_NOTES_CHARS {
        return notes;
    }
    let suffix_length = RELEASE_NOTES_SUFFIX.chars().count();
    let content_length = MAX_RELEASE_NOTES_CHARS.saturating_sub(suffix_length);
    let mut truncated = notes.chars().take(content_length).collect::<String>();
    truncated.push_str(RELEASE_NOTES_SUFFIX);
    truncated
}

fn render_changelog_notes(entries: &[ChangelogEntry], flavor: Flavor) -> Option<String> {
    let mut summary = Vec::new();
    let mut sections = Vec::new();
    for entry in entries {
        let lines = filtered_lines(entry, flavor);
        if lines.is_empty() {
            continue;
        }
        if entry.category.eq_ignore_ascii_case("Summary") {
            summary.extend(lines);
        } else {
            let bullets = lines
                .iter()
                .map(|line| format!("- {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            sections.push(format!("{}\n{bullets}", entry.category));
        }
    }

    // As on the site, a summary alone is not enough to announce a version
    // for a game: at least one non-summary change must apply to it.
    if sections.is_empty() {
        return None;
    }
    if !summary.is_empty() {
        sections.insert(0, summary.join("\n"));
    }
    Some(truncate_notes(sections.join("\n\n")))
}

pub fn parse_changelog(bytes: &[u8]) -> CoreResult<Vec<ReleaseInfo>> {
    if bytes.len() > MAX_SOURCE_SIZE {
        return invalid("The changelog exceeds the 1 MB limit.");
    }
    let entries: Vec<ChangelogEntry> = serde_json::from_slice(bytes)?;
    if entries.is_empty() {
        return invalid("The official changelog contains no entries.");
    }
    if entries.len() > MAX_CHANGELOG_ENTRIES {
        return invalid("The changelog contains too many entries.");
    }

    let mut seen_ids = HashSet::new();
    let mut groups = Vec::<ChangelogGroup>::new();
    let mut group_indices = HashMap::<String, usize>::new();
    for entry in entries {
        if !seen_ids.insert(entry.id) {
            continue;
        }
        if let Some(game) = entry.game.as_deref() {
            if parse_game_scope(game).is_none() {
                return invalid(format!("A changelog game is unknown: {game}"));
            }
        }
        let version = entry.version.trim().to_string();
        if version.is_empty() {
            return invalid("A changelog version is empty.");
        }
        chrono::DateTime::parse_from_rfc3339(&entry.created_at)
            .map_err(|_| CoreError::InvalidInput("A changelog date is invalid.".into()))?;

        if let Some(&index) = group_indices.get(&version) {
            groups[index].entries.push(entry);
        } else {
            group_indices.insert(version.clone(), groups.len());
            groups.push(ChangelogGroup {
                version,
                released_at: entry.created_at.clone(),
                entries: vec![entry],
            });
        }
    }

    if groups.len() > MAX_CHANGELOG_VERSIONS {
        return invalid(format!(
            "The changelog contains too many versions (maximum {MAX_CHANGELOG_VERSIONS})."
        ));
    }

    let mut releases = Vec::new();
    for group in groups {
        for flavor in Flavor::ALL {
            let Some(notes) = render_changelog_notes(&group.entries, flavor) else {
                continue;
            };
            let release = ReleaseInfo {
                flavor,
                version: group.version.clone(),
                notes,
                released_at: Some(group.released_at.clone()),
                url: Some(OFFICIAL_CHANGELOG_URL.into()),
                sha256: None,
            };
            validate_release(&release)?;
            releases.push(release);
        }
    }
    if releases.is_empty() {
        return invalid("The changelog contains no usable changes.");
    }
    Ok(releases)
}

fn parse_manifest_url(value: &str) -> CoreResult<Url> {
    let value = value.trim();
    if value.is_empty() {
        return invalid(
            "No version source is configured. Choose the official changelog or add a URL in Settings.",
        );
    }
    let url = Url::parse(value)
        .map_err(|_| CoreError::InvalidInput("The version source URL is invalid.".into()))?;
    if url.scheme() != "https" && !is_local_http_url(&url) {
        return invalid("The version source must use HTTPS.");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return invalid("Credentials in the URL are not allowed.");
    }
    Ok(url)
}

fn validate_release(release: &ReleaseInfo) -> CoreResult<()> {
    let version = release.version.trim();
    if version.is_empty()
        || version.len() > 128
        || version.chars().any(|character| character.is_control())
    {
        return invalid("A source version is invalid.");
    }
    if let Some(released_at) = &release.released_at {
        chrono::DateTime::parse_from_rfc3339(released_at)
            .map_err(|_| CoreError::InvalidInput("A release date is invalid.".into()))?;
    }
    if let Some(url) = &release.url {
        let parsed = Url::parse(url)
            .map_err(|_| CoreError::InvalidInput("A release URL is invalid.".into()))?;
        if parsed.scheme() != "https" {
            return invalid("Release URLs must use HTTPS.");
        }
    }
    if let Some(hash) = &release.sha256 {
        if hash.len() != 64 || !hash.chars().all(|character| character.is_ascii_hexdigit()) {
            return invalid("A source SHA-256 is invalid.");
        }
    }
    Ok(())
}

/// True when `candidate` is a newer release than the installed version.
/// A flavor with nothing installed (no version read from its game folder)
/// has nothing to update, so no update is ever reported for it.
pub fn is_update_available(installed: Option<&str>, candidate: &str) -> bool {
    match installed
        .map(str::trim)
        .filter(|version| !version.is_empty())
    {
        Some(current) => is_newer_version(candidate, current),
        None => false,
    }
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let candidate = candidate.trim();
    let current = current.trim();
    if candidate.is_empty() {
        return false;
    }
    if current.is_empty() {
        return true;
    }

    match (numeric_version(candidate), numeric_version(current)) {
        (Some(candidate_parts), Some(current_parts)) => {
            let length = candidate_parts.len().max(current_parts.len());
            for index in 0..length {
                let candidate_part = candidate_parts.get(index).copied().unwrap_or(0);
                let current_part = current_parts.get(index).copied().unwrap_or(0);
                if candidate_part != current_part {
                    return candidate_part > current_part;
                }
            }
            false
        }
        _ => {
            let candidate = candidate.trim_start_matches(['v', 'V']);
            let current = current.trim_start_matches(['v', 'V']);
            candidate > current
        }
    }
}

fn numeric_version(value: &str) -> Option<Vec<u64>> {
    let value = value.trim().trim_start_matches(['v', 'V']);
    if value.is_empty() {
        return None;
    }
    value
        .split('.')
        .map(|part| {
            if part.is_empty() || !part.chars().all(|character| character.is_ascii_digit()) {
                None
            } else {
                part.parse::<u64>().ok()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGELOG_FIXTURE: &str = r#"[
        {"id":1,"version":"31.1","category":"Summary","content":"Fixes for both.","createdAt":"2026-12-14T20:52:12.370Z","game":"both"},
        {"id":2,"version":"31.1","category":"atrocityUI","content":"- [Forever] Forever fix\n- [Midnight] Retail fix\n- Shared fix","createdAt":"2026-12-14T20:52:12.370Z"},
        {"id":3,"version":"31.1","category":"atrocityEssentials","content":"- Retail entry","createdAt":"2026-12-14T20:52:12.370Z","game":"retail"},
        {"id":4,"version":"31.1","category":"Profile Changes","content":"- WoW: Retail: Retail profile\n- WoW: Forever: Forever profile\n- WoW: Retail, 1080p: Retail resolution","createdAt":"2026-12-14T20:52:12.370Z","game":"both"},
        {"id":2,"version":"99.0","category":"atrocityUI","content":"- Duplicate must be ignored","createdAt":"2026-12-14T20:52:12.370Z","game":"both"},
        {"id":5,"version":"30.0","category":"Summary","content":"Summary only must not create a release","createdAt":"2026-11-01T00:00:00Z","game":"both"}
    ]"#;

    #[test]
    fn parses_a_manifest_without_downloading() {
        let manifest = parse_manifest(
            br#"{"releases":[{"flavor":"retail","version":"1.2.3","notes":"Fixes","url":null,"sha256":null}]}"#,
        )
        .unwrap();
        assert_eq!(manifest.releases.len(), 1);
        assert_eq!(manifest.releases[0].version, "1.2.3");
        assert_eq!(manifest.releases[0].released_at, None);
    }

    #[test]
    fn normalizes_versions_before_validation_deduplication_and_counting() {
        let manifest = serde_json::json!({ "releases": [
            {"flavor":"retail","version":" \n1.0\t ","notes":"","url":null,"sha256":null},
            {"flavor":"forever","version":"1.0","notes":"","url":null,"sha256":null}
        ]});
        let parsed = parse_manifest(&serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(parsed
            .releases
            .iter()
            .all(|release| release.version == "1.0"));
        let result = update_result(parsed.releases, "test");
        assert!(result.message.starts_with("1 version(s)"));

        let duplicate = serde_json::json!({ "releases": [
            {"flavor":"retail","version":" 1.0 ","notes":"","url":null,"sha256":null},
            {"flavor":"retail","version":"1.0","notes":"","url":null,"sha256":null}
        ]});
        assert!(parse_manifest(&serde_json::to_vec(&duplicate).unwrap()).is_err());

        let control = serde_json::json!({ "releases": [
            {"flavor":"retail","version":"1.\u{0}0","notes":"","url":null,"sha256":null}
        ]});
        assert!(parse_manifest(&serde_json::to_vec(&control).unwrap()).is_err());
    }

    #[test]
    fn parses_official_changelog_and_filters_each_flavor() {
        let releases = parse_changelog(CHANGELOG_FIXTURE.as_bytes()).unwrap();
        assert_eq!(releases.len(), 2);
        assert!(releases.iter().all(|release| release.version == "31.1"));
        assert!(releases
            .iter()
            .all(|release| release.released_at.as_deref() == Some("2026-12-14T20:52:12.370Z")));
        assert!(releases
            .iter()
            .all(|release| release.url.as_deref() == Some(OFFICIAL_CHANGELOG_URL)));

        let retail = releases
            .iter()
            .find(|release| release.flavor == Flavor::Retail)
            .unwrap();
        assert!(retail.notes.contains("Fixes for both."));
        assert!(retail.notes.contains("Retail fix"));
        assert!(retail.notes.contains("Shared fix"));
        assert!(retail.notes.contains("Retail entry"));
        assert!(retail.notes.contains("Retail profile"));
        assert!(retail.notes.contains("1080p: Retail resolution"));
        assert!(!retail.notes.contains("Forever fix"));
        assert!(!retail.notes.contains("Forever profile"));
        assert!(!retail.notes.contains("Duplicate"));

        let forever = releases
            .iter()
            .find(|release| release.flavor == Flavor::Forever)
            .unwrap();
        assert!(forever.notes.contains("Forever fix"));
        assert!(forever.notes.contains("Shared fix"));
        assert!(forever.notes.contains("Forever profile"));
        assert!(!forever.notes.contains("Retail fix"));
        assert!(!forever.notes.contains("Retail entry"));
        assert!(!forever.notes.contains("Retail profile"));
    }

    #[test]
    fn rejects_empty_or_invalid_changelogs() {
        assert!(parse_changelog(b"[]").is_err());
        assert!(parse_changelog(b"not json").is_err());
        assert!(parse_changelog(
            br#"[{"id":1,"version":"1.0","category":"atrocityUI","content":"- Fix","createdAt":"invalid","game":"both"}]"#
        )
        .is_err());
        assert!(parse_changelog(
            br#"[{"id":1,"version":"1.0","category":"Summary","content":"Summary only","createdAt":"2026-01-01T00:00:00Z","game":"both"}]"#
        )
        .is_err());
        assert!(parse_changelog(
            br#"[{"id":1,"version":"1.0","category":"atrocityUI","content":"- Fix","createdAt":"2026-01-01T00:00:00Z","game":"foreverr"}]"#
        )
        .is_err());
    }

    #[test]
    fn recognizes_only_the_official_changelog_page() {
        assert!(is_official_changelog(
            &Url::parse(OFFICIAL_CHANGELOG_URL).unwrap()
        ));
        assert!(!is_official_changelog(
            &Url::parse("https://atrocity.gg/perks").unwrap()
        ));
        assert!(!is_official_changelog(
            &Url::parse("https://example.org/changelog").unwrap()
        ));
    }

    #[test]
    fn rejects_insecure_manifest_urls() {
        assert!(parse_manifest_url("http://example.com/manifest.json").is_err());
        assert!(parse_manifest_url("https://user:pass@example.com/manifest.json").is_err());
        assert!(parse_manifest_url("https://example.com/manifest.json").is_ok());
        assert!(parse_manifest_url("http://localhost:1234/manifest.json").is_ok());
    }

    #[test]
    fn validates_redirect_chain_and_loopback_urls() {
        fn url(value: &str) -> Url {
            Url::parse(value).unwrap()
        }

        assert!(redirect_allowed(
            &url("https://example.org/manifest.json"),
            &[],
            false
        ));
        assert!(!redirect_allowed(
            &url("http://example.org/manifest.json"),
            &[],
            false
        ));
        assert!(!redirect_allowed(
            &url("https://user:pass@example.org/manifest.json"),
            &[],
            false
        ));

        let remote = [url("https://remote.example/start")];
        assert!(!redirect_allowed(
            &url("http://127.0.0.1:1234/manifest.json"),
            &remote,
            false
        ));
        assert!(!redirect_allowed(
            &url("https://127.0.0.1:1234/manifest.json"),
            &remote,
            false
        ));

        let local = [url("http://127.0.0.1:1234/start")];
        assert!(redirect_allowed(
            &url("http://127.0.0.1:1234/next"),
            &local,
            false
        ));
        assert!(redirect_allowed(
            &url("http://[::1]:1234/next"),
            &local,
            false
        ));
        assert!(redirect_allowed(
            &url("https://remote.example/next"),
            &local,
            false
        ));

        let mixed = [
            url("http://127.0.0.1:1234/start"),
            url("https://remote.example/next"),
        ];
        assert!(!redirect_allowed(
            &url("http://127.0.0.1:1234/back"),
            &mixed,
            false
        ));
        assert!(parse_manifest_url("http://[::1]:1234/manifest.json").is_ok());

        assert!(redirect_allowed(
            &url(OFFICIAL_CHANGELOG_API_URL),
            &[],
            true
        ));
        assert!(!redirect_allowed(
            &url("https://atrocity.gg/perks"),
            &[],
            true
        ));
        assert!(!redirect_allowed(
            &url("https://example.org/api/changelog"),
            &[],
            true
        ));
        assert!(!redirect_allowed(
            &url("http://atrocity.gg/api/changelog"),
            &[],
            true
        ));
    }

    #[test]
    fn rejects_duplicate_and_excess_manifest_releases() {
        let release = serde_json::json!({
            "flavor": "retail",
            "version": "1.0",
            "notes": "Fix",
            "url": null,
            "sha256": null
        });
        let duplicate = serde_json::json!({ "releases": [release.clone(), release] });
        assert!(parse_manifest(&serde_json::to_vec(&duplicate).unwrap()).is_err());

        let releases = (0..=MAX_MANIFEST_RELEASES)
            .map(|index| {
                serde_json::json!({
                    "flavor": "retail",
                    "version": index.to_string(),
                    "notes": "",
                    "url": null,
                    "sha256": null
                })
            })
            .collect::<Vec<_>>();
        let excessive = serde_json::json!({ "releases": releases });
        assert!(parse_manifest(&serde_json::to_vec(&excessive).unwrap()).is_err());
    }

    #[test]
    fn rejects_excess_changelog_versions() {
        let entries = (0..=MAX_CHANGELOG_VERSIONS)
            .map(|index| {
                serde_json::json!({
                    "id": index + 1,
                    "version": format!("{index}.0"),
                    "category": "atrocityUI",
                    "content": "- Fix",
                    "createdAt": "2026-01-01T00:00:00Z",
                    "game": "both"
                })
            })
            .collect::<Vec<_>>();
        assert!(parse_changelog(&serde_json::to_vec(&entries).unwrap()).is_err());
    }

    #[test]
    fn notes_truncation_respects_the_hard_limit() {
        let notes = truncate_notes("x".repeat(MAX_RELEASE_NOTES_CHARS + 100));
        assert!(notes.chars().count() <= MAX_RELEASE_NOTES_CHARS);
        assert!(notes.ends_with(RELEASE_NOTES_SUFFIX));
    }

    #[test]
    fn fetches_a_manifest_from_loopback() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let address = server.server_addr().to_string();
        let client = std::thread::spawn(move || {
            let url = format!("http://{address}/manifest.json");
            tauri::async_runtime::block_on(check_for_updates(&url))
        });

        let request = server
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .expect("the client must contact the test server");
        assert_eq!(request.url(), "/manifest.json");
        assert_eq!(request.method(), &tiny_http::Method::Get);
        let body = r#"{"releases":[{"flavor":"retail","version":"2.0.0","notes":"Local","url":null,"sha256":null}]}"#;
        request
            .respond(tiny_http::Response::from_string(body))
            .unwrap();

        let result = client.join().unwrap().unwrap();
        assert_eq!(result.releases.len(), 1);
        assert_eq!(result.releases[0].version, "2.0.0");
    }

    #[test]
    fn stops_redirect_loops_after_ten_hops() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let address = server.server_addr().to_string();
        let client_address = address.clone();
        let server_thread = std::thread::spawn(move || {
            for index in 0..=MAX_REDIRECTS + 1 {
                let Some(request) = server.recv_timeout(Duration::from_secs(2)).unwrap() else {
                    break;
                };
                assert_eq!(request.url(), "/loop");
                if index <= MAX_REDIRECTS {
                    let location = format!("http://{address}/loop");
                    let header =
                        tiny_http::Header::from_bytes(&b"Location"[..], location.as_bytes())
                            .unwrap();
                    request
                        .respond(tiny_http::Response::empty(302).with_header(header))
                        .unwrap();
                } else {
                    let body = r#"{"releases":[{"flavor":"retail","version":"2.0.0","notes":"Loop broken","url":null,"sha256":null}]}"#;
                    request
                        .respond(tiny_http::Response::from_string(body))
                        .unwrap();
                }
            }
        });

        let url = format!("http://{client_address}/loop");
        let result = tauri::async_runtime::block_on(check_for_updates(&url));
        server_thread.join().unwrap();
        let error = result.unwrap_err().to_string();
        assert!(error.contains("too many redirects"), "{error}");
    }

    #[test]
    fn compares_numeric_versions() {
        assert!(is_newer_version("v31.2", "v31.1"));
        assert!(is_newer_version("1.0.1", "1.0"));
        assert!(!is_newer_version("1.0.0", "1.0"));
        assert!(!is_newer_version("1.0", "1.0.1"));
        assert!(is_newer_version("2.0", ""));
    }

    #[test]
    fn no_update_is_reported_without_an_installed_version() {
        // A flavor with nothing installed has nothing to update.
        assert!(!is_update_available(None, "31.1"));
        assert!(!is_update_available(Some(""), "31.1"));
        assert!(!is_update_available(Some("   "), "31.1"));
        assert!(is_update_available(Some("31"), "31.1"));
        assert!(!is_update_available(Some("31.1"), "31.1"));
        assert!(!is_update_available(Some("31.1"), "31"));
    }

    #[test]
    fn rejects_invalid_hashes() {
        let result = parse_manifest(
            br#"{"releases":[{"flavor":"retail","version":"1","notes":"","url":null,"sha256":"abc"}]}"#,
        );
        assert!(result.is_err());
    }
}
