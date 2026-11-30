//! Picking the transport for a remote: one place that turns a remote name, path or URL into
//! a `Transport`, so `fetch`, `push`, `clone` and `request-pull` agree on how to reach it.

pub mod types;

use std::path::Path;
use anyhow::Result;

use crate::remote::bundle::engine::is_bundle_file;
use crate::remote::github::parse_github_remote;
use crate::remote::push::engine::{repo_dir_at, resolve_remote_repo_path};
use crate::remote::transport::types::{Remote, Transport};

/// Resolves a remote given as a configured name (`origin`), a path or a URL, for fetching.
/// The URL is the first `remote.<spec>.url` when configured (git fetches from the first of
/// several), else `spec` itself. A path that exists on disk is a bundle (by its signature) or
/// a repository; anything else GitHub recognizes is a GitHub repository, reached over smart
/// HTTP unless `rgit.httpTransport=api` picks the REST API; any other `http(s)://` URL is
/// smart HTTP; the rest fails with the usual "does not appear to be a git repository" errors.
// Used by `fetch`, `push`, `clone` and `request-pull`.
pub fn resolve_remote(spec: &str) -> Result<Remote> {
    let configured_url = first_fetch_url(spec)?;
    resolve_remote_at(spec, configured_url)
}

/// Resolves every place `rgit push <spec>` sends to: one `Remote` per push URL of a
/// configured remote (`remote.<spec>.pushurl`, else its `url`s; git pushes to each in turn),
/// or the single remote `resolve_remote` gives for a path, a URL or a remote without URLs.
// Used by `push`.
pub fn resolve_push_remotes(spec: &str) -> Result<Vec<Remote>> {
    let urls = crate::remote::remote::engine::remote_push_urls(spec).unwrap_or_default();
    if urls.is_empty() {
        return Ok(vec![resolve_remote(spec)?]);
    }
    urls.into_iter().map(|url| resolve_remote_at(spec, Some(url))).collect()
}

/// The first `remote.<spec>.url` of the repository's config, falling back to the global
/// config like other lookups; `None` when `spec` is not a configured remote.
// Used by `resolve_remote`, `resolve_remote_repo_path` and `request-pull`.
pub fn first_fetch_url(spec: &str) -> Result<Option<String>> {
    if let Some(url) = crate::remote::remote::engine::remote_fetch_urls(spec)?.into_iter().next() {
        return Ok(Some(url));
    }
    crate::core::config::get_config_value(&format!("remote.{}.url", spec))
}

/// Picks the transport for `spec` reached at `configured_url` (or at `spec` itself).
// Used by `resolve_remote` and `resolve_push_remotes`.
fn resolve_remote_at(spec: &str, configured_url: Option<String>) -> Result<Remote> {
    let url = configured_url.clone().unwrap_or_else(|| spec.to_string());
    let path = Path::new(&url);
    let local = || match &configured_url {
        Some(u) => repo_dir_at(Path::new(u)),
        None => resolve_remote_repo_path(spec),
    };

    let transport = if path.exists() && is_bundle_file(path) {
        Transport::Bundle { path: path.to_path_buf() }
    } else if path.exists() {
        Transport::Local { git_dir: local()? }
    } else if let Some((owner, repo)) = parse_github_remote(&url) {
        if github_uses_smart_http() {
            Transport::SmartHttp { url: github_https_url(&url, &owner, &repo) }
        } else {
            Transport::GitHubApi { owner, repo }
        }
    } else if url.starts_with("https://") || url.starts_with("http://") {
        Transport::SmartHttp { url }
    } else {
        // Not on disk and not GitHub: this reports the missing path the way it always has.
        Transport::Local { git_dir: local()? }
    };

    Ok(Remote { spec: spec.to_string(), configured_url, transport })
}

/// The error a command gives when it can only work with repositories and got a bundle
/// (`push` to a bundle, `request-pull` against one): the same as for any other file.
// Used by `push` and `request-pull`.
pub fn not_a_repository(path: &Path) -> anyhow::Error {
    anyhow::anyhow!("fatal: '{}' does not appear to be a git repository", path.display())
}

/// Whether GitHub remotes use git's smart-HTTP protocol (the default) instead of the REST
/// API transport: `rgit config --global rgit.httpTransport api` switches back to the API
/// (any other value, or none, means smart HTTP).
// Used by `resolve_remote` and `clone`.
pub fn github_uses_smart_http() -> bool {
    !crate::core::config::get_config_value("rgit.httptransport")
        .ok()
        .flatten()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("api"))
}

/// The https URL of a GitHub repository: the URL itself when it already is one, else
/// `https://github.com/<owner>/<repo>.git` (for `git@github.com:` and shorthand remotes).
// Used by `resolve_remote`, `clone` and `ls-remote`.
pub fn github_https_url(url: &str, owner: &str, repo: &str) -> String {
    if url.starts_with("https://") || url.starts_with("http://") {
        url.to_string()
    } else {
        format!("https://github.com/{}/{}.git", owner, repo)
    }
}
