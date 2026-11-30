use super::*;

#[test]
fn case_only_differences() {
    assert!(differs_only_in_case("docs/rules.md", "docs/RULES.md"));
    assert!(differs_only_in_case("Docs/rules.md", "docs/rules.md"));
    assert!(differs_only_in_case("readme.MD", "README.md"));
    assert!(differs_only_in_case("ÉTÉ.txt", "été.txt"));
}

#[test]
fn not_case_only() {
    assert!(!differs_only_in_case("docs/rules.md", "docs/rules.md"));
    assert!(!differs_only_in_case("docs/rules.md", "docs/rule.md"));
    assert!(!differs_only_in_case("docs/rules.md", "notes/RULES.md"));
}

#[test]
fn a_separate_file_on_a_case_sensitive_filesystem_is_not_a_case_only_rename() {
    let dir = tempfile::tempdir().unwrap();
    let lower = dir.path().join("rules.md");
    let upper = dir.path().join("RULES.md");
    std::fs::write(&lower, "a").unwrap();
    // On a case-insensitive filesystem this writes the same file; then the check is true.
    std::fs::write(&upper, "b").unwrap();
    let separate = std::fs::read_dir(dir.path()).unwrap().count() == 2;
    assert_eq!(is_case_only_rename(lower.to_str().unwrap(), upper.to_str().unwrap()), !separate);
}

#[test]
fn a_missing_destination_is_not_a_case_only_rename() {
    let dir = tempfile::tempdir().unwrap();
    let lower = dir.path().join("only.md");
    assert!(!is_case_only_rename(lower.to_str().unwrap(), dir.path().join("ONLY-NOT-HERE.md").to_str().unwrap()));
}
