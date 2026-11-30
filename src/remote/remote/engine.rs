use anyhow::{Context, Result};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use crate::core::config::{read_entries_from, write_entries_to, LOCAL_CONFIG_PATH};

use crate::remote::remote::types::{RemoteAddOptions, RemoteInfo, SetUrlMode, SetUrlRequest};

/// Validates whether a given string is an acceptable remote name.
// Used by `add_remote` and `rename_remote`.
pub fn is_valid_remote_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.starts_with('-')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains(':')
        && !name.contains('\n')
        && !name.contains(' ')
        && !name.contains('\t')
}

/// Checks if a remote with the specified name is configured in `.git/config`.
// Used by `remote` command and remote helpers.
pub fn remote_exists(name: &str) -> Result<bool> {
    let config_path = &crate::core::repo::path(LOCAL_CONFIG_PATH);
    let entries = read_entries_from(config_path)?;
    let prefix = format!("remote.{}.", name);
    Ok(entries.iter().any(|(k, _)| k.starts_with(&prefix)))
}

/// Returns a sorted list of all unique remote names defined in the repository's `.git/config`.
// Used by `remote` list and verbose commands.
pub fn list_remote_names() -> Result<Vec<String>> {
    let config_path = &crate::core::repo::path(LOCAL_CONFIG_PATH);
    let entries = read_entries_from(config_path)?;
    let mut names = BTreeSet::new();

    for (k, _) in entries {
        if let Some(rest) = k.strip_prefix("remote.") {
            if let Some(idx) = rest.rfind('.') {
                let remote_name = &rest[..idx];
                if !remote_name.is_empty() {
                    names.insert(remote_name.to_string());
                }
            }
        }
    }

    Ok(names.into_iter().collect())
}

/// Returns every value of `remote.<name>.<key>` (`url`, `pushurl`, `fetch`) in the order the
/// repository's `.git/config` lists them; a remote can have several of each.
// Used by `remote_fetch_urls`, `remote_push_urls`, `set_remote_url` and `fetch` (its refspecs).
pub fn remote_config_values(name: &str, key: &str) -> Result<Vec<String>> {
    let config_path = &crate::core::repo::path(LOCAL_CONFIG_PATH);
    let full_key = format!("remote.{}.{}", name, key);
    Ok(read_entries_from(config_path)?
        .into_iter()
        .filter(|(k, _)| *k == full_key)
        .map(|(_, v)| v)
        .collect())
}

/// The URLs a remote fetches from: every `remote.<name>.url` (git fetches from the first).
// Used by `rgit remote get-url --all` and the fetch transport (`transport::first_fetch_url`).
pub fn remote_fetch_urls(name: &str) -> Result<Vec<String>> {
    remote_config_values(name, "url")
}

/// The URLs a remote pushes to: every `remote.<name>.pushurl`, or the fetch URLs when there
/// is none, as git does. `rgit push` pushes to each of them in turn.
// Used by `rgit remote -v`, `rgit remote get-url --push` and `push` (`transport::resolve_push_remotes`).
pub fn remote_push_urls(name: &str) -> Result<Vec<String>> {
    let push = remote_config_values(name, "pushurl")?;
    if push.is_empty() {
        remote_fetch_urls(name)
    } else {
        Ok(push)
    }
}

/// Retrieves the fetch URL and push URL of a remote: the first `url`, and the first
/// `pushurl` (else that same first `url`), which is what git uses when one URL is wanted.
// Used by `remote show` and `open`.
pub fn get_remote_urls(name: &str) -> Result<(Option<String>, Option<String>)> {
    let fetch_url = remote_fetch_urls(name)?.into_iter().next();
    let push_url = remote_push_urls(name)?.into_iter().next();
    Ok((fetch_url, push_url))
}

/// Adds a new remote: its URL, a fetch refspec per tracked branch (`-t`, else the
/// `+refs/heads/*:refs/remotes/<name>/*` wildcard) and `tagOpt` (`--tags` / `--no-tags`).
/// Fetching (`-f`) and the HEAD symref (`-m`) are left to the command, which runs them after.
// Used by `rgit remote add`.
pub fn add_remote(name: &str, url: &str, opts: &RemoteAddOptions) -> Result<()> {
    if !is_valid_remote_name(name) {
        anyhow::bail!("fatal: '{}' is not a valid remote name", name);
    }
    if remote_exists(name)? {
        anyhow::bail!("error: remote {} already exists.", name);
    }

    let config_path = &crate::core::repo::path(LOCAL_CONFIG_PATH);
    let mut entries = read_entries_from(config_path)?;

    entries.push((format!("remote.{}.url", name), url.to_string()));
    if opts.track.is_empty() {
        entries.push((format!("remote.{}.fetch", name), format!("+refs/heads/*:refs/remotes/{}/*", name)));
    } else {
        for branch in &opts.track {
            entries.push((format!("remote.{}.fetch", name), format!("+refs/heads/{}:refs/remotes/{}/{}", branch, name, branch)));
        }
    }
    if let Some(tag_opt) = &opts.tag_opt {
        entries.push((format!("remote.{}.tagOpt", name), tag_opt.clone()));
    }

    write_entries_to(config_path, &entries)?;
    Ok(())
}

/// Points `refs/remotes/<name>/HEAD` at `refs/remotes/<name>/<branch>` (a symbolic ref), even
/// before that branch is fetched, as `git remote add -m` does.
// Used by `rgit remote add -m`.
pub fn set_remote_head_symref(name: &str, branch: &str) -> Result<()> {
    let path = crate::core::repo::path(format!(".git/refs/remotes/{}/HEAD", name));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    fs::write(&path, format!("ref: refs/remotes/{}/{}\n", name, branch))
        .with_context(|| format!("Could not setup master '{}'", branch))?;
    Ok(())
}

/// Changes the URLs of an existing remote the way `git remote set-url` does: replaces the
/// only URL, or the one matching the regex `<oldurl>`; `--add` appends one; `--delete`
/// removes every URL matching a regex but refuses to remove all fetch URLs. `--push` works on
/// `pushurl` instead of `url`. Errors carry git's exact messages.
// Used by `rgit remote set-url`.
pub fn set_remote_url(req: &SetUrlRequest) -> Result<()> {
    let key = if req.push { "pushurl" } else { "url" };
    let full_key = format!("remote.{}.{}", req.name, key);
    let config_path = &crate::core::repo::path(LOCAL_CONFIG_PATH);
    let mut entries = read_entries_from(config_path)?;
    let current = remote_config_values(&req.name, key)?;
    let multiple = |new_url: &str| anyhow::anyhow!("warning: {} has multiple values\nfatal: could not set '{}' to '{}'", full_key, full_key, new_url);

    match &req.mode {
        SetUrlMode::Add { new_url } => {
            // Right after the remote's last entry, so the section stays in one piece.
            let at = entries.iter().rposition(|(k, _)| k.starts_with(&format!("remote.{}.", req.name))).map_or(entries.len(), |i| i + 1);
            entries.insert(at, (format!("remote.{}.{}", req.name, key), new_url.clone()));
        }
        SetUrlMode::Replace { new_url, old_pattern: None } => {
            if current.len() > 1 {
                return Err(multiple(new_url));
            }
            match entries.iter_mut().find(|(k, _)| *k == full_key) {
                Some(entry) => entry.1 = new_url.clone(),
                None => entries.push((full_key.clone(), new_url.clone())),
            }
        }
        SetUrlMode::Replace { new_url, old_pattern: Some(pattern) } => {
            let re = compile_url_pattern(pattern)?;
            let matches = current.iter().filter(|u| re.is_match(u)).count();
            if matches == 0 {
                anyhow::bail!("fatal: No such URL found: {}", pattern);
            }
            if matches > 1 {
                return Err(multiple(new_url));
            }
            if let Some(entry) = entries.iter_mut().find(|(k, v)| *k == full_key && re.is_match(v)) {
                entry.1 = new_url.clone();
            }
        }
        SetUrlMode::Delete { pattern } => {
            let re = compile_url_pattern(pattern)?;
            let keeps = current.iter().filter(|u| !re.is_match(u)).count();
            if keeps == 0 && !req.push {
                anyhow::bail!("fatal: Will not delete all non-push URLs");
            }
            let before = entries.len();
            entries.retain(|(k, v)| !(*k == full_key && re.is_match(v)));
            if entries.len() == before {
                anyhow::bail!("fatal: could not unset '{}'", full_key);
            }
        }
    }

    write_entries_to(config_path, &entries)?;
    Ok(())
}

/// Compiles a `set-url` URL pattern (git uses an extended regex, matched anywhere in the URL).
// Used by `set_remote_url`.
fn compile_url_pattern(pattern: &str) -> Result<regex::Regex> {
    regex::Regex::new(pattern).map_err(|_| anyhow::anyhow!("fatal: Invalid old URL pattern: {}", pattern))
}

/// Removes a remote from `.git/config`, purges tracking branch refs, and removes its ref directory.
// Used by `rgit remote remove` / `rm`.
pub fn remove_remote(name: &str) -> Result<()> {
    if !remote_exists(name)? {
        anyhow::bail!("fatal: No such remote: '{}'", name);
    }

    let config_path = &crate::core::repo::path(LOCAL_CONFIG_PATH);
    let mut entries = read_entries_from(config_path)?;

    let remote_prefix = format!("remote.{}.", name);
    entries.retain(|(k, _)| !k.starts_with(&remote_prefix));

    let mut branches_tracking = Vec::new();
    for (k, v) in &entries {
        if let Some(branch_part) = k.strip_prefix("branch.") {
            if let Some(branch_name) = branch_part.strip_suffix(".remote") {
                if v == name {
                    branches_tracking.push(branch_name.to_string());
                }
            }
        }
    }

    for b in branches_tracking {
        let b_remote = format!("branch.{}.remote", b);
        let b_merge = format!("branch.{}.merge", b);
        entries.retain(|(k, _)| k != &b_remote && k != &b_merge);
    }

    write_entries_to(config_path, &entries)?;

    let remotes_path = crate::core::repo::path(format!(".git/refs/remotes/{}", name));
    if remotes_path.exists() {
        fs::remove_dir_all(&remotes_path)
            .with_context(|| format!("Failed to remove remote refs directory: {}", remotes_path.display()))?;
    }

    Ok(())
}

/// Renames a remote in `.git/config`, renames its ref directory, and updates branch tracking entries.
// Used by `rgit remote rename`.
pub fn rename_remote(old_name: &str, new_name: &str) -> Result<()> {
    if !is_valid_remote_name(new_name) {
        anyhow::bail!("fatal: '{}' is not a valid remote name", new_name);
    }
    if !remote_exists(old_name)? {
        anyhow::bail!("fatal: No such remote: '{}'", old_name);
    }
    if remote_exists(new_name)? {
        anyhow::bail!("fatal: remote {} already exists.", new_name);
    }

    let config_path = &crate::core::repo::path(LOCAL_CONFIG_PATH);
    let mut entries = read_entries_from(config_path)?;

    let old_prefix = format!("remote.{}.", old_name);
    let new_prefix = format!("remote.{}.", new_name);
    let old_fetch_ref = format!("refs/remotes/{}/*", old_name);
    let new_fetch_ref = format!("refs/remotes/{}/*", new_name);

    for (k, v) in entries.iter_mut() {
        if let Some(rest) = k.strip_prefix(&old_prefix) {
            let is_fetch = rest == "fetch";
            let new_key = format!("{}{}", new_prefix, rest);
            *k = new_key;
            if is_fetch && v.contains(&old_fetch_ref) {
                *v = v.replace(&old_fetch_ref, &new_fetch_ref);
            }
        } else if k.starts_with("branch.") && k.ends_with(".remote") && v == old_name {
            *v = new_name.to_string();
        }
    }

    write_entries_to(config_path, &entries)?;

    let old_path = crate::core::repo::path(format!(".git/refs/remotes/{}", old_name));
    let new_path = crate::core::repo::path(format!(".git/refs/remotes/{}", new_name));
    if Path::new(&old_path).exists() {
        if let Some(parent) = Path::new(&new_path).parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&old_path, &new_path)
            .with_context(|| format!("Failed to rename remote directory {} to {}", old_path.display(), new_path.display()))?;
    }

    // `<new>/HEAD` still names the old remote (`ref: refs/remotes/<old>/main`); git retargets it.
    let head_path = new_path.join("HEAD");
    if let Ok(content) = fs::read_to_string(&head_path)
        && let Some(branch) = content.trim().strip_prefix(&format!("ref: refs/remotes/{}/", old_name))
    {
        fs::write(&head_path, format!("ref: refs/remotes/{}/{}\n", new_name, branch))
            .with_context(|| format!("Failed to write {}", head_path.display()))?;
    }

    Ok(())
}

/// Retrieves detailed information about a remote including URLs and tracking branches.
// Used by `rgit remote show`.
pub fn get_remote_info(name: &str) -> Result<RemoteInfo> {
    if !remote_exists(name)? {
        anyhow::bail!("fatal: No such remote: '{}'", name);
    }

    let (fetch_url, push_url) = get_remote_urls(name)?;
    let mut tracking_branches = Vec::new();

    let remotes_dir = crate::core::repo::path(format!(".git/refs/remotes/{}", name));
    if Path::new(&remotes_dir).exists() {
        collect_remote_branches(Path::new(&remotes_dir), "", &mut tracking_branches)?;
        tracking_branches.sort();
    }

    Ok(RemoteInfo {
        name: name.to_string(),
        fetch_url,
        push_url,
        tracking_branches,
    })
}

/// Recursively walks `.git/refs/remotes/<remote>/` to find all tracked branches.
// Used by `get_remote_info`.
fn collect_remote_branches(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_name = entry.file_name().to_string_lossy().to_string();
        let full_name = if prefix.is_empty() {
            file_name.clone()
        } else {
            format!("{}/{}", prefix, file_name)
        };

        if entry.metadata()?.is_dir() {
            collect_remote_branches(&entry.path(), &full_name, out)?;
        } else if file_name != "HEAD" {
            out.push(full_name);
        }
    }
    Ok(())
}

