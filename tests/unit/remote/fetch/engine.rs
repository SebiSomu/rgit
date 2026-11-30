use super::*;

fn specs(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn no_refspecs_allow_every_branch() {
    assert!(refspecs_allow_branch(&[], "main"));
    assert!(refspecs_allow_branch(&[], "feature/x"));
}

#[test]
fn wildcard_refspec_allows_every_branch() {
    let s = specs(&["+refs/heads/*:refs/remotes/origin/*"]);
    assert!(refspecs_allow_branch(&s, "main"));
    assert!(refspecs_allow_branch(&s, "feature/x"));
}

#[test]
fn tracked_branches_only() {
    // `rgit remote add -t main -t dev origin <url>`
    let s = specs(&["+refs/heads/main:refs/remotes/origin/main", "+refs/heads/dev:refs/remotes/origin/dev"]);
    assert!(refspecs_allow_branch(&s, "main"));
    assert!(refspecs_allow_branch(&s, "dev"));
    assert!(!refspecs_allow_branch(&s, "devel"));
    assert!(!refspecs_allow_branch(&s, "feature/x"));
}

#[test]
fn glob_in_the_middle_and_negative_refspecs() {
    let s = specs(&["refs/heads/release-*-lts:refs/remotes/o/release-*-lts", "^refs/heads/release-9-lts"]);
    assert!(refspecs_allow_branch(&s, "release-8-lts"));
    assert!(!refspecs_allow_branch(&s, "release-9-lts"));
    assert!(!refspecs_allow_branch(&s, "release-8"));
    // Only negative refspecs: everything else is still fetched.
    assert!(refspecs_allow_branch(&specs(&["^refs/heads/wip"]), "main"));
    assert!(!refspecs_allow_branch(&specs(&["^refs/heads/wip"]), "wip"));
}

#[test]
fn non_head_sources_do_not_match_by_accident() {
    let s = specs(&["+refs/tags/*:refs/tags/*"]);
    assert!(!refspecs_allow_branch(&s, "main"));
}
