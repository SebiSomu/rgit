use clap::Subcommand;

/// Subcommands supported by the `remote` command for managing tracking repositories.
// Used by: src/cli.rs, src/remote/remote.rs
// Used by command/helper: CLI argument parser and the `remote` command dispatcher
#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum RemoteAction {
    /// Add a remote named <name> for the repository at <url>
    Add {
        /// Run `rgit fetch <name>` right after the remote is set up
        #[arg(short = 'f', long = "fetch")]
        fetch: bool,
        /// Track only <branch> instead of every branch (repeatable)
        #[arg(short = 't', long = "track", value_name = "branch")]
        track: Vec<String>,
        /// Point refs/remotes/<name>/HEAD at <branch>
        #[arg(short = 'm', long = "master", value_name = "branch")]
        master: Option<String>,
        /// Always fetch every tag from this remote (remote.<name>.tagOpt = --tags)
        #[arg(long = "tags", conflicts_with = "no_tags")]
        tags: bool,
        /// Never fetch tags from this remote (remote.<name>.tagOpt = --no-tags)
        #[arg(long = "no-tags")]
        no_tags: bool,
        name: String,
        url: String,
    },
    /// Remove the remote, its remote-tracking branches and its config
    Remove {
        name: String,
    },
    /// Same as `remove`
    Rm {
        name: String,
    },
    /// Rename a remote and its remote-tracking branches
    Rename {
        old_name: String,
        new_name: String,
    },
    /// Print the URL(s) of a remote
    GetUrl {
        /// Print push URLs instead of fetch URLs
        #[arg(long = "push")]
        push: bool,
        /// Print every URL, not only the first
        #[arg(long = "all")]
        all: bool,
        name: String,
    },
    /// Change, add or delete URLs of a remote
    SetUrl {
        /// Change push URLs (remote.<name>.pushurl) instead of fetch URLs
        #[arg(long = "push")]
        push: bool,
        /// Add <newurl> next to the existing URLs
        #[arg(long = "add")]
        add: bool,
        /// Delete every URL matching the regex <newurl>
        #[arg(long = "delete")]
        delete: bool,
        name: String,
        new_url: String,
        /// Replace only the URL matching this regex
        old_url: Option<String>,
    },
    /// Show a remote's URLs, HEAD branch and remote branches
    Show {
        name: String,
    },
}

/// Options of `rgit remote add` beyond the name and URL: the branches to track (`-t`), the
/// branch `refs/remotes/<name>/HEAD` names (`-m`), the tag policy and whether to fetch now.
// Used by: src/remote/remote.rs, src/remote/remote/engine.rs
// Used by command/helper: the `remote add` command and the `add_remote` helper
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteAddOptions {
    pub fetch: bool,
    pub track: Vec<String>,
    pub master: Option<String>,
    pub tag_opt: Option<String>,
}

/// What `rgit remote set-url` changes: fetch URLs (`url`) or push URLs (`pushurl`), and
/// whether it replaces one URL, adds one (`--add`) or deletes matching ones (`--delete`).
// Used by: src/remote/remote.rs, src/remote/remote/engine.rs
// Used by command/helper: the `remote set-url` command and the `set_remote_url` helper
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetUrlRequest {
    pub name: String,
    pub push: bool,
    pub mode: SetUrlMode,
}

/// The three forms of `rgit remote set-url`, as git has them.
// Used by: src/remote/remote.rs, src/remote/remote/engine.rs
// Used by command/helper: the `remote set-url` command and the `set_remote_url` helper
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetUrlMode {
    /// `set-url <name> <newurl> [<oldurl>]`: replace the only URL, or the one matching `old`.
    Replace { new_url: String, old_pattern: Option<String> },
    /// `set-url --add <name> <newurl>`: append a URL.
    Add { new_url: String },
    /// `set-url --delete <name> <url>`: remove every URL matching the pattern.
    Delete { pattern: String },
}

/// Detailed information about a configured remote repository.
// Used by: src/remote/remote/engine.rs
// Used by command/helper: `get_remote_info` helper and the `remote show` command
#[derive(Debug, Clone)]
pub struct RemoteInfo {
    pub name: String,
    pub fetch_url: Option<String>,
    pub push_url: Option<String>,
    pub tracking_branches: Vec<String>,
}
