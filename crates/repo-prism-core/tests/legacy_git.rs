//! 回归测试：旧版 git 不认识 `--path-format=absolute` 时必须仍能打开仓库。
//!
//! 用「子进程 + PATH 注入」而不是修改进程的 PATH：
//! 测试框架并行跑用例，改全局环境变量会让别的测试随机拿到这个假 git。
//! 子进程里只跑本用例（`--exact`），隔离且可重复。
//!
//! 假 git 做两件事：
//! 1. 任何参数里出现 `--path-format=` 就按老版本的样子报错退出；
//! 2. 否则按老版本的输出形状回三行，其中 `--git-common-dir` 是相对路径。

// 整个用例依赖 `/bin/sh` + PATH 注入，在 Windows 上不成立。
// 必须整文件剔除：只给测试函数加 #[cfg(unix)] 的话，下面的 import 与常量
// 在 Windows 上仍在编译单元里，会被 clippy 的 -D warnings 判为未使用。
#![cfg(unix)]

use std::path::Path;
use std::process::Command;

const CHILD_FLAG: &str = "REPO_PRISM_LEGACY_GIT_CHILD";
const REPO_ENV: &str = "REPO_PRISM_LEGACY_GIT_REPO";
const EXPECT_ENV: &str = "REPO_PRISM_LEGACY_GIT_EXPECT";
const TEST_NAME: &str = "opens_repo_when_git_has_no_path_format";

#[test]
fn opens_repo_when_git_has_no_path_format() {
    use std::os::unix::fs::PermissionsExt;

    if std::env::var_os(CHILD_FLAG).is_some() {
        // ---- 子进程分支：此时 PATH 的第一个目录是假 git ----
        let repo = std::env::var(REPO_ENV).expect("父进程必须传入仓库路径");
        let git = repo_prism_core::Git::open(&repo).expect("旧版 git 下也应能打开仓库");
        let expected = std::env::var(EXPECT_ENV).expect("父进程必须传入期望路径");
        assert_eq!(git.path(), Path::new(&expected));
        assert_eq!(git.spawns(), 1, "兼容性补救不得增加 spawn 次数");
        return;
    }

    // ---- 父进程分支：造一个会拒绝新选项的假 git ----
    let tmp = std::env::temp_dir().join(format!("repo-prism-legacy-git-{}", std::process::id()));
    let bin = tmp.join("bin");
    std::fs::create_dir_all(&bin).expect("创建临时 bin 目录");

    let fake_git = bin.join("git");
    let script = r#"#!/bin/sh
for arg in "$@"; do
  case "$arg" in
    --path-format=*)
      echo "error: unknown option \`$arg'" >&2
      exit 129
      ;;
  esac
done
printf '%s\n' /tmp/repo-prism-legacy-git-demo \
  /tmp/repo-prism-legacy-git-demo/.git \
  .git
"#;
    std::fs::write(&fake_git, script).expect("写假 git");
    std::fs::set_permissions(&fake_git, std::fs::Permissions::from_mode(0o755))
        .expect("假 git 必须可执行");

    let exe = std::env::current_exe().expect("取测试二进制路径");
    let original_path = std::env::var("PATH").unwrap_or_default();
    let output = Command::new(exe)
        .args(["--exact", TEST_NAME, "--nocapture"])
        .env(CHILD_FLAG, "1")
        .env(REPO_ENV, "/tmp/repo-prism-legacy-git-demo")
        .env(EXPECT_ENV, "/tmp/repo-prism-legacy-git-demo")
        .env("PATH", format!("{}:{}", bin.display(), original_path))
        .output()
        .expect("运行子进程");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "子进程应成功打开仓库；stderr:\n{stderr}"
    );

    let _ = std::fs::remove_dir_all(&tmp);
}
