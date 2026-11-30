use super::three_commits;
use crate::harness::Repo;
use insta::assert_snapshot;

#[test]
fn objects_and_trees() {
    let mut r = Repo::init();
    r.write("f.txt", "plumbing\n").write("d/g.txt", "nested\n");
    r.run("hash-object f.txt").run("hash-object -w f.txt").run("cat-file -p 'HEAD'");
    r.run("add .").run("write-tree").run("ls-files -s").run("ls-files").run("ls-files --stage d");
    r.run("commit -m tree");
    r.run("ls-tree HEAD").run("ls-tree --name-only HEAD").run("ls-tree -r HEAD").run("ls-tree HEAD d");
    r.run("cat-file -t HEAD").run("cat-file -s HEAD").run("cat-file -p HEAD").run("cat-file -p HEAD:d/g.txt").run("cat-file -e HEAD");
    r.run("cat-file -t 0000000000000000000000000000000000000000");
    r.run("cat-file -e 0000000000000000000000000000000000000000").run("cat-file -e nope").run("cat-file -p HEAD^{tree}");
    r.run("ls-tree HEAD d/").run("ls-tree -r --name-only HEAD");
    assert_snapshot!(r.finish());
}

#[test]
fn commit_tree_and_refs() {
    let mut r = three_commits();
    r.run("rev-parse HEAD^{tree}");
    let tree = r.read(".git/refs/heads/main");
    let _ = tree;
    r.run_stdin("commit-tree HEAD^{tree} -p HEAD -m 'manual commit'", "");
    r.run("update-ref refs/heads/manual HEAD~1").run("show-ref refs/heads/manual");
    r.run("update-ref -d refs/heads/manual").run("show-ref refs/heads/manual");
    r.run("symbolic-ref HEAD").run("symbolic-ref HEAD refs/heads/other").run("symbolic-ref --short HEAD").run("symbolic-ref HEAD refs/heads/main");
    r.run("pack-refs --all").run("show-ref");
    r.run("check-ref-format refs/heads/ok").run("check-ref-format 'refs/heads/bad..x'").run("check-ref-format --branch main").run("check-ref-format --normalize 'refs//heads/x'");
    assert_snapshot!(r.finish());
}

#[test]
fn index_plumbing() {
    let mut r = three_commits();
    r.write("new.txt", "n\n");
    r.run("update-index --add new.txt").run("ls-files -s").run("update-index --remove new.txt").run("ls-files");
    r.run("update-index --chmod=+x a.txt").run("ls-files -s a.txt");
    r.run("read-tree HEAD~2").run("ls-files -s").run("read-tree HEAD").run("checkout-index -a -f").run("diff-files").run("diff-index HEAD");
    r.write("a.txt", "x\n").run("diff-files --name-only").run("diff-index --cached HEAD").run("diff-tree HEAD~1 HEAD").run("diff-tree -r --root HEAD~2");
    assert_snapshot!(r.finish());
}

#[test]
fn mktree_mktag_merge_file() {
    let mut r = three_commits();
    r.run("ls-tree HEAD");
    let listing = {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_rgit")).args(["ls-tree", "HEAD"]).current_dir(r.path()).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    r.run_stdin("mktree", &listing);
    r.write("base", "a\nb\nc\n").write("ours", "a\nB\nc\n").write("theirs", "a\nb\nC\n").write("conf", "a\nX\nc\n");
    r.run("merge-file -p ours base theirs").run("merge-file -p conf base ours").run("merge-file -p --diff3 conf base ours").run("merge-file -p --union conf base ours");
    r.run("merge-tree --write-tree main main~1");
    r.run("stripspace").run_stdin("stripspace", "  a  \n\n\n# c\nb\n").run_stdin("stripspace -s", "keep\n# drop\n").run_stdin("stripspace -c", "x\n\ny\n");
    r.run_stdin("column --mode=column --width=20", "a\nb\nc\nd\ne\nf\n");
    // `var -l` lists platform defaults (editor, shell), so only portable variables are pinned.
    r.run("var GIT_AUTHOR_IDENT").run("var GIT_DEFAULT_BRANCH").run("var GIT_PAGER");
    assert_snapshot!(r.finish());
}

#[test]
fn fast_export_import() {
    let mut r = three_commits();
    r.run("fast-export --all");
    let stream = std::process::Command::new(env!("CARGO_BIN_EXE_rgit")).args(["fast-export", "--all"]).current_dir(r.path()).output().unwrap();
    let stream = String::from_utf8_lossy(&stream.stdout).to_string();
    r.run("init ../imported");
    r.run_stdin("fast-import --quiet", &stream);
    r.run("log --format=%s");
    let mut i = Repo::init();
    i.run_stdin("fast-import", &stream).run("log --all --format='%s'").run("fsck");
    assert_snapshot!("fast_export_import", r.finish());
    assert_snapshot!("fast_import_into_empty", i.finish());
}

#[test]
fn autocrlf_line_endings() {
    // core.autocrlf=true: CRLF in the working tree is stored as LF, and LF from the
    // repository is written out as CRLF, so a fresh checkout shows nothing modified.
    let mut r = Repo::init();
    r.run("config core.autocrlf true");
    r.write("crlf.txt", "one\r\ntwo\r\n").write("lf.txt", "plain\n");
    r.run("add .").run("commit -m eol").run("status");
    r.run("cat-file -p HEAD:crlf.txt").run("ls-files -s");
    r.remove("crlf.txt").remove("lf.txt");
    r.run("restore crlf.txt lf.txt").run("status");
    assert_eq!(r.read("crlf.txt"), "one\r\ntwo\r\n");
    assert_eq!(r.read("lf.txt"), "plain\r\n");
    r.write("crlf.txt", "one\r\nTWO\r\n").run("diff");
    assert_snapshot!(r.finish());
}

#[test]
fn commit_tree_resolves_revisions() {
    // The tree and every -p may be any revision; the commit records their hashes.
    let mut r = three_commits();
    r.run("commit-tree HEAD^{tree} -p HEAD -p HEAD~1 -m 'two parents'");
    // doctor reads every object: a commit with "parent HEAD" in it would be an error here.
    r.run("doctor");
    r.run("commit-tree nope -m x").run("commit-tree HEAD -p nope -m x").run("commit-tree HEAD -p HEAD^{tree} -m x");
    assert_snapshot!(r.finish());
}
