//! TASK-022 验收：真实 git 仓库上的逐行归属读取。
//! 关键断言：`blame()` 恰好 1 次子进程，且不污染 `snapshot()` 的 spawn 契约。

use repo_prism_core::Git;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempRepo(PathBuf);
impl TempRepo {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("rp-blame-{nanos}-{seq}"));
        fs::create_dir_all(&p).unwrap();
        let r = Self(p);
        r.git(&["init"]);
        r.git(&["config", "user.name", "Blame Test"]);
        r.git(&["config", "user.email", "blame@test.local"]);
        r
    }
    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .args(["-c", "init.defaultBranch=main", "-C"])
            .arg(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    }
}
impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn blame_reports_each_line_with_its_commit() {
    let repo = TempRepo::new();
    fs::write(repo.0.join("a.txt"), "first\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "c1"]);
    let sha = repo.git(&["rev-parse", "HEAD"]).trim().to_string();

    let git = Git::open(&repo.0).unwrap();
    let entries = git.blame("HEAD", "a.txt").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].line, 1);
    assert_eq!(entries[0].text, "first");
    assert_eq!(entries[0].commit, sha);
    assert_eq!(entries[0].author, "Blame Test");
    assert_eq!(
        entries[0].short_commit,
        sha.chars().take(7).collect::<String>()
    );
}

#[test]
fn blame_is_exactly_one_subprocess_and_does_not_touch_snapshot_contract() {
    let repo = TempRepo::new();
    fs::write(repo.0.join("a.txt"), "x\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "c1"]);

    let git = Git::open(&repo.0).unwrap();
    assert_eq!(git.spawns(), 1, "open 只有一次 rev-parse");
    let before_snapshot = git.spawns();
    git.snapshot().unwrap();
    assert_eq!(git.spawns() - before_snapshot, 2, "snapshot 必须仍是 2 次");

    let before_blame = git.spawns();
    let entries = git.blame("HEAD", "a.txt").unwrap();
    assert_eq!(git.spawns() - before_blame, 1, "blame 必须恰好 1 次子进程");
    assert_eq!(entries.len(), 1);
}

#[test]
fn blame_on_missing_file_returns_empty_not_error() {
    let repo = TempRepo::new();
    fs::write(repo.0.join("a.txt"), "x\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "c1"]);
    let git = Git::open(&repo.0).unwrap();
    assert!(git.blame("HEAD", "missing.txt").unwrap().is_empty());
}
