pub mod cli;
pub mod engine;
pub mod types;

use anyhow::Result;
use std::fs;
use std::path::Path;
use crate::remote::remote::engine::{
    add_remote,
    get_remote_info,
    list_remote_names,
    remote_exists,
    remote_fetch_urls,
    remote_push_urls,
    remove_remote,
    rename_remote,
    set_remote_head_symref,
    set_remote_url,
};
use crate::remote::remote::types::{RemoteAction, RemoteAddOptions, SetUrlMode, SetUrlRequest};

/// `rgit remote [-v | --verbose]`
/// `rgit remote add [-f] [-t <branch>]... [-m <branch>] [--tags | --no-tags] <name> <url>`
/// `rgit remote remove <name>` / `rm <name>`
/// `rgit remote rename <old> <new>`
/// `rgit remote get-url [--push] [--all] <name>`
/// `rgit remote set-url [--push] <name> <newurl> [<oldurl>]`
/// `rgit remote set-url --add [--push] <name> <newurl>`
/// `rgit remote set-url --delete [--push] <name> <url>`
/// `rgit remote show <name>`
///
/// Manages the set of tracked repositories (remotes) in `.git/config`.
/// Handles listing with verbose URLs, adding remotes with default fetch refspecs,
/// deleting/renaming remote references and tracking branches, and querying remote metadata.
// Used by CLI command dispatch (`cli.rs`).
pub fn remote(verbose: bool, action: Option<RemoteAction>) -> Result<()> {
    match action {
        None => list_remotes(verbose),
        Some(RemoteAction::Add { fetch, track, master, tags, no_tags, name, url }) => {
            let tag_opt = if tags {
                Some("--tags".to_string())
            } else if no_tags {
                Some("--no-tags".to_string())
            } else {
                None
            };
            add_remote_cmd(&name, &url, &RemoteAddOptions { fetch, track, master, tag_opt })
        }
        Some(RemoteAction::Remove { name }) | Some(RemoteAction::Rm { name }) => remove_remote_cmd(&name),
        Some(RemoteAction::Rename { old_name, new_name }) => rename_remote_cmd(&old_name, &new_name),
        Some(RemoteAction::GetUrl { push, all, name }) => get_url_cmd(&name, push, all),
        Some(RemoteAction::SetUrl { push, add, delete, name, new_url, old_url }) => set_url_cmd(push, add, delete, name, new_url, old_url),
        Some(RemoteAction::Show { name }) => show_remote_cmd(&name),
    }
}

/// Lists all configured remote names; with `verbose`, git's `<name>\t<url> (fetch)` line for
/// the first fetch URL and a `(push)` line for every push URL.
fn list_remotes(verbose: bool) -> Result<()> {
    let remotes = list_remote_names()?;

    for name in &remotes {
        if verbose {
            if let Some(url) = remote_fetch_urls(name)?.first() {
                println!("{}\t{} (fetch)", name, url);
            }
            for url in remote_push_urls(name)? {
                println!("{}\t{} (push)", name, url);
            }
        } else {
            println!("{}", name);
        }
    }

    Ok(())
}

/// Adds a new remote entry to the repository config, then fetches it (`-f`) and sets its
/// HEAD (`-m`), in git's order and with git's messages and exit codes (3 when the remote
/// exists, 1 when the fetch fails; the remote stays configured then, as in git).
fn add_remote_cmd(name: &str, url: &str, opts: &RemoteAddOptions) -> Result<()> {
    if remote_exists(name)? {
        crate::ui::die(3, &format!("error: remote {} already exists.", name));
    }
    if let Err(e) = add_remote(name, url, opts) {
        crate::ui::die(128, &e.to_string());
    }
    if opts.fetch {
        println!("Updating {}", name);
        if let Err(e) = crate::remote::fetch::fetch(Some(name.to_string()), None) {
            eprintln!("{}", e);
            crate::ui::die(1, &format!("error: Could not fetch {}", name));
        }
    }
    if let Some(master) = &opts.master {
        set_remote_head_symref(name, master)?;
    }
    Ok(())
}

/// Removes a remote, its configuration, and associated remote-tracking branches.
fn remove_remote_cmd(name: &str) -> Result<()> {
    remove_remote(name)?;
    Ok(())
}

/// Renames an existing remote, its ref directories, and any tracking branch associations.
fn rename_remote_cmd(old_name: &str, new_name: &str) -> Result<()> {
    rename_remote(old_name, new_name)?;
    Ok(())
}

/// Prints the first fetch URL of a remote, the first push URL with `--push`, or all of them
/// with `--all`. A remote without any URL prints its own name, as git does.
fn get_url_cmd(name: &str, push: bool, all: bool) -> Result<()> {
    if !remote_exists(name)? {
        crate::ui::die(2, &format!("error: No such remote '{}'", name));
    }

    let mut urls = if push { remote_push_urls(name)? } else { remote_fetch_urls(name)? };
    if urls.is_empty() {
        urls.push(name.to_string());
    }
    let shown = if all { urls.len() } else { 1 };
    for url in urls.iter().take(shown) {
        println!("{}", url);
    }
    Ok(())
}

/// Changes, adds (`--add`) or deletes (`--delete`) URLs of an existing remote, for fetching
/// or (`--push`) pushing, with git's checks, messages and exit codes.
fn set_url_cmd(push: bool, add: bool, delete: bool, name: String, new_url: String, old_url: Option<String>) -> Result<()> {
    if (add || delete) && old_url.is_some() {
        crate::ui::die_raw(
            129,
            "usage: rgit remote set-url [--push] <name> <newurl> [<oldurl>]\n   or: rgit remote set-url --add <name> <newurl>\n   or: rgit remote set-url --delete <name> <url>\n",
        );
    }
    if add && delete {
        crate::ui::die(128, "fatal: --add --delete doesn't make sense");
    }
    if !remote_exists(&name)? {
        crate::ui::die(2, &format!("error: No such remote '{}'", name));
    }

    let mode = if add {
        SetUrlMode::Add { new_url }
    } else if delete {
        SetUrlMode::Delete { pattern: new_url }
    } else {
        SetUrlMode::Replace { new_url, old_pattern: old_url }
    };
    if let Err(e) = set_remote_url(&SetUrlRequest { name, push, mode }) {
        crate::ui::die(128, &e.to_string());
    }
    Ok(())
}

/// Shows detailed information about a remote repository.
fn show_remote_cmd(name: &str) -> Result<()> {
    let info = get_remote_info(name)?;

    println!("* remote {}", info.name);
    println!("  Fetch URL: {}", info.fetch_url.as_deref().unwrap_or("(none)"));
    println!("  Push  URL: {}", info.push_url.as_deref().unwrap_or("(none)"));

    let head_path = crate::core::repo::path(format!(".git/refs/remotes/{}/HEAD", name));
    let head_branch = if Path::new(&head_path).exists() {
        fs::read_to_string(&head_path)
            .ok()
            .map(|s| s.trim().strip_prefix(&format!("ref: refs/remotes/{}/", name)).unwrap_or(s.trim()).to_string())
    } else {
        None
    };

    if let Some(hb) = head_branch {
        println!("  HEAD branch: {}", hb);
    } else {
        println!("  HEAD branch: (unknown)");
    }

    if info.tracking_branches.is_empty() {
        println!("  Remote branch(es): (none)");
    } else {
        println!("  Remote branch(es):");
        for b in &info.tracking_branches {
            println!("    {} tracked", b);
        }
    }

    Ok(())
}
