//! 媒体流式写出的集成测试（TASK-025 / ADR-004）。
//!
//! 这里钉住的四条性质，都是「播放器能不能安全用这个文件」的前提：
//!
//! 1. 阈值内写出的是 **git 对象库里的原始字节**，经过一次真实的 git 往返；
//! 2. 超限时只起一次子进程、目标文件根本不存在（反证「没有读内容」）；
//! 3. 写出路径由调用方指定，测试一律给仓库外的临时目录，仓库状态不受影响；
//! 4. 一个真的 1 秒视频（ffmpeg 生成）写出后仍能被 ffprobe 识别为视频流。

mod common;

use common::TempRepo;
use repo_prism_core::{BlobWrite, Git, MEDIA_CAP_BYTES};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEQ: AtomicU64 = AtomicU64::new(0);

/// 仓库外的目标目录。故意不放进 TempRepo 里面，否则测不出「临时文件在仓库外」。
fn outside_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("repoprism-media-out-{tag}-{nanos}-{seq}"));
    fs::create_dir_all(&path).expect("create output dir");
    path
}

fn tool_available(name: &str) -> bool {
    Command::new(name)
        .arg("-version")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

#[test]
fn streams_blob_bytes_to_a_path_outside_the_repo() {
    let repo = TempRepo::new("media-bytes");
    let payload: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
    repo.write_bytes("assets/clip.bin", &payload);
    repo.commit("add clip");

    let git = Git::open(repo.path()).expect("open");
    let out = outside_dir("bytes").join("clip.bin");
    let before = git.spawns();
    let result = git
        .write_blob_to("HEAD", "assets/clip.bin", &out, MEDIA_CAP_BYTES)
        .expect("write_blob_to");
    assert_eq!(result, BlobWrite::Written { size: 4096 });
    assert_eq!(
        git.spawns() - before,
        2,
        "写出是 -s(1) + blob(1)，与预览同形"
    );

    assert_eq!(fs::read(&out).expect("written file"), payload);
    assert_eq!(
        repo.git(&["status", "--porcelain"]),
        "",
        "写出不能改动被观察的仓库"
    );
    fs::remove_dir_all(out.parent().unwrap()).ok();
}

#[test]
fn over_cap_reads_nothing_and_creates_nothing() {
    let repo = TempRepo::new("media-cap");
    repo.write_bytes("clip.bin", &[7u8; 1024]);
    repo.commit("add clip");

    let git = Git::open(repo.path()).expect("open");
    let dir = outside_dir("cap");
    let out = dir.join("clip.bin");
    let before = git.spawns();
    let result = git
        .write_blob_to("HEAD", "clip.bin", &out, 16)
        .expect("write_blob_to");
    assert_eq!(result, BlobWrite::TooLarge { size: 1024 });
    assert!(result.too_large());
    assert_eq!(result.size(), 1024, "超限也必须报告真实大小");
    assert_eq!(
        git.spawns() - before,
        1,
        "超限只做一次大小查询；起第二次就说明内容被读了"
    );
    assert!(!out.exists(), "超限不能留下任何临时文件");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_revision_fails_instead_of_writing_an_empty_file() {
    let repo = TempRepo::new("media-missing");
    repo.write("clip.bin", "x");
    repo.commit("add clip");

    let git = Git::open(repo.path()).expect("open");
    let dir = outside_dir("missing");
    let out = dir.join("clip.bin");
    assert!(git
        .write_blob_to("HEAD", "not-there.bin", &out, MEDIA_CAP_BYTES)
        .is_err());
    assert!(!out.exists(), "失败路径不能留下空文件");
    fs::remove_dir_all(&dir).ok();
}

/// ADR-004 的验收出口：真的视频、真的提交、真的写盘、真的还能解码。
/// ffmpeg / ffprobe 缺席时跳过（CI 的必须项由上面三条无外部依赖的测试守）。
#[test]
fn a_real_one_second_video_survives_the_streaming_path() {
    if !tool_available("ffmpeg") || !tool_available("ffprobe") {
        eprintln!("skip: ffmpeg/ffprobe not available");
        return;
    }

    let repo = TempRepo::new("media-video");
    let status = Command::new("ffmpeg")
        .current_dir(repo.path())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=160x120:rate=10",
            "-c:v",
            "mpeg4",
            "-pix_fmt",
            "yuv420p",
            "-y",
            "clip.mp4",
        ])
        .status()
        .expect("spawn ffmpeg");
    assert!(status.success(), "ffmpeg must generate the fixture");
    repo.commit("add video");

    let out_dir = outside_dir("video");
    let out = out_dir.join("clip.mp4");
    let git = Git::open(repo.path()).expect("open");
    assert_eq!(
        git.write_blob_to("HEAD", "clip.mp4", &out, MEDIA_CAP_BYTES)
            .expect("write video"),
        BlobWrite::Written {
            size: fs::metadata(repo.path().join("clip.mp4")).unwrap().len(),
        }
    );

    let probe = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "csv=p=0",
        ])
        .arg(&out)
        .output()
        .expect("spawn ffprobe");
    assert!(probe.status.success());
    assert!(
        String::from_utf8_lossy(&probe.stdout).contains("video"),
        "写出的文件必须仍是可解码的视频流"
    );
    assert_eq!(
        repo.git(&["status", "--porcelain"]),
        "",
        "播放准备过程不得改动仓库"
    );
    fs::remove_dir_all(&out_dir).ok();
}
