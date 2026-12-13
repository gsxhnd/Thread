//! 应用级目录解析与旧目录迁移。
//!
//! 所有平台统一使用 `<用户目录>/.config/thread`，不再使用 macOS 的
//! `~/Library/Application Support/thread`。配置文件（`config.toml`）与本地
//! 运行数据（`thread.db`、`logs/`、`bodies/`、`proxy/`、`secrets/`、`trash/`）
//! 都在这一个目录下，方便备份、Git 忽略与跨平台一致。
//!
//! 首次以新目录启动时会把平台旧目录里的内容搬过来；旧目录本身不会被删除，
//! 迁移失败只记录警告，不影响启动。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const APP_DIR_NAME: &str = "thread";

/// 应用根目录：`<用户目录>/.config/thread`（全平台一致）。
pub fn app_dir() -> PathBuf {
    let base = dirs::home_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join(".config").join(APP_DIR_NAME);
    let _ = fs::create_dir_all(&dir);
    dir
}

/// 旧版本使用过的平台目录（已存在的才返回，且不含新目录本身）。
fn legacy_dirs() -> Vec<PathBuf> {
    let current = app_dir();
    let mut candidates: Vec<PathBuf> = Vec::new();
    for base in [dirs::data_dir(), dirs::config_dir()].into_iter().flatten() {
        let dir = base.join(APP_DIR_NAME);
        if dir != current && !candidates.contains(&dir) {
            candidates.push(dir);
        }
    }
    candidates.retain(|dir| dir.is_dir());
    candidates
}

/// 新目录里已有这些条目时视为「已经在用新布局」，不再迁移，避免覆盖新数据。
fn already_migrated(dir: &Path) -> bool {
    ["config.toml", "thread.db", "proxy", "secrets"]
        .iter()
        .any(|entry| dir.join(entry).exists())
}

/// 迁移结果：搬过来的顶层条目与需要提示的问题。
#[derive(Debug, Default, Clone)]
pub struct MigrationReport {
    pub moved: Vec<String>,
    pub warnings: Vec<String>,
}

/// 把旧平台目录的内容搬到 `~/.config/thread`。
///
/// 只在新目录还没有任何数据时执行；逐个顶层条目 `rename`，跨设备时退化为
/// 复制（复制成功也不删除源，保留一份原始数据）。整个过程幂等且只跑一次。
pub fn migrate_legacy_app_dir() -> MigrationReport {
    static DONE: OnceLock<MigrationReport> = OnceLock::new();
    DONE.get_or_init(run_migration).clone()
}

fn run_migration() -> MigrationReport {
    let mut report = MigrationReport::default();
    let target = app_dir();
    if already_migrated(&target) {
        return report;
    }

    for legacy in legacy_dirs() {
        let entries = match fs::read_dir(&legacy) {
            Ok(entries) => entries,
            Err(error) => {
                report
                    .warnings
                    .push(format!("无法读取旧目录 {}：{error}", legacy.display()));
                continue;
            }
        };

        for entry in entries.flatten() {
            let name = entry.file_name();
            let destination = target.join(&name);
            if destination.exists() {
                report.warnings.push(format!(
                    "{} 已存在，保留旧文件 {}",
                    destination.display(),
                    entry.path().display()
                ));
                continue;
            }
            match move_entry(&entry.path(), &destination) {
                Ok(()) => report.moved.push(name.to_string_lossy().into_owned()),
                Err(error) => report
                    .warnings
                    .push(format!("迁移 {} 失败：{error}", entry.path().display())),
            }
        }

        if !report.moved.is_empty() {
            report.warnings.push(format!(
                "已从 {} 迁移 {} 个条目；旧目录保留未删除，确认无误后可自行移除",
                legacy.display(),
                report.moved.len()
            ));
        }
    }

    report
}

/// 优先 `rename`（同盘原子操作）；失败则复制，源保留不动。
fn move_entry(source: &Path, destination: &Path) -> std::io::Result<()> {
    if fs::rename(source, destination).is_ok() {
        return Ok(());
    }
    copy_recursive(source, destination)
}

fn copy_recursive(source: &Path, destination: &Path) -> std::io::Result<()> {
    let metadata = fs::metadata(source)?;
    if metadata.is_dir() {
        fs::create_dir_all(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &destination.join(entry.file_name()))?;
        }
        return Ok(());
    }
    fs::copy(source, destination).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_dir_is_dot_config_thread() {
        let dir = app_dir();
        assert!(dir.ends_with(Path::new(".config").join(APP_DIR_NAME)));
    }

    #[test]
    fn copy_recursive_duplicates_nested_trees() {
        let root = std::env::temp_dir().join(format!("thread-paths-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let source = root.join("src/nested");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("a.txt"), "hello").unwrap();
        let destination = root.join("dst");
        copy_recursive(&root.join("src"), &destination).unwrap();
        assert_eq!(
            fs::read_to_string(destination.join("nested/a.txt")).unwrap(),
            "hello"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
