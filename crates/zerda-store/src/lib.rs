//! 工作区集合、环境、文件夹及应用偏好的本地存储。写入时原子替换目标文件。
#![deny(missing_docs)]

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use zerda_model::{Body, Draft, Environment, Protocol};
use zerda_settings::Settings;

/// 返回当前用户的默认集合路径，不创建目录。
pub fn path() -> io::Result<PathBuf> {
    let home = std::env::home_dir()
        .filter(|dir| !dir.as_os_str().is_empty())
        .ok_or_else(|| io::Error::other("无法定位用户目录"))?;
    Ok(home.join(".config/zerda/requests.json"))
}

/// 文件不存在时由调用方选择默认值，读取或解析失败则保留错误。
fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    match File::open(path) {
        Ok(file) => Ok(Some(serde_json::from_reader(io::BufReader::new(file))?)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

/// 读取集合，兼容仅用正文类型标识 GraphQL 的旧格式。文件不存在时返回空集合。
pub fn read(path: &Path) -> io::Result<Vec<Draft>> {
    let mut requests = read_json::<Vec<Draft>>(path)?.unwrap_or_default();
    for draft in &mut requests {
        if draft.body == Body::GraphQL {
            draft.protocol = Protocol::GraphQL;
        }
    }
    Ok(requests)
}

/// 按原有顺序将列表保存为 JSON 数组。
pub fn save(path: &Path, requests: &[impl serde::Serialize]) -> io::Result<()> {
    save_json(path, requests)
}

/// Writes `value` as indented JSON, replacing `path` only once the whole file is on disk.
pub fn save_json(path: &Path, value: &(impl serde::Serialize + ?Sized)) -> io::Result<()> {
    write_atomic(path, |writer| {
        Ok(serde_json::to_writer_pretty(writer, value)?)
    })
}

/// 完整写入原始字节后再替换目标文件。
pub fn save_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic(path, |writer| writer.write_all(bytes))
}

fn write_atomic(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("无效的集合路径"))?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    {
        let mut writer = io::BufWriter::new(&mut file);
        write(&mut writer)?;
        writer.flush()?;
    }
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// 返回与集合文件同目录的环境文件路径。
pub fn environment_path(requests: &Path) -> PathBuf {
    requests.with_file_name("zerda.environments.json")
}

/// 返回与集合文件同目录的文件夹排序文件路径。
pub fn folder_path(requests: &Path) -> PathBuf {
    requests.with_file_name("zerda.folders.json")
}

/// The folders of the collection in the order they are shown, without the default one. A file
/// that is missing or unreadable holds no folders: the collection then takes them from its
/// requests, which is all an older workspace knows.
pub fn folders(requests: &Path) -> Vec<String> {
    read_json(&folder_path(requests))
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Preferences of the application, next to the default collection.
pub fn settings_path() -> io::Result<PathBuf> {
    Ok(path()?.with_file_name("settings.json"))
}

/// Reads the preferences from `path`, or the defaults when it does not exist yet.
pub fn read_settings(path: &Path) -> io::Result<Settings> {
    Ok(read_json::<Settings>(path)?.unwrap_or_default().sanitized())
}

/// The preferences of this user. A file that cannot be read falls back to the defaults, so a
/// broken file never keeps the application from starting.
pub fn settings() -> Settings {
    settings_path()
        .and_then(|path| read_settings(&path))
        .unwrap_or_default()
}

/// 将应用偏好原子写入指定路径。
pub fn save_settings(path: &Path, settings: &Settings) -> io::Result<()> {
    save_json(path, settings)
}

/// 读取集合对应的环境列表，仅缺失文件时使用默认环境，空列表视为无效数据。
pub fn environments(requests: &Path) -> io::Result<Vec<Environment>> {
    let list = read_json(&environment_path(requests))?.unwrap_or_else(Environment::defaults);
    if list.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "环境列表为空"));
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_legacy_graphql_and_bearer_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("zerda.requests.json");
        fs::write(&path, r#"[{"body":"GraphQL","bearer":true}]"#).unwrap();
        let drafts = read(&path).unwrap();
        assert_eq!(drafts[0].protocol, Protocol::GraphQL);
        assert_eq!(drafts[0].auth, zerda_model::Auth::Bearer);
        save(&path, &drafts).unwrap();
        assert_eq!(read(&path).unwrap(), drafts);
    }

    #[test]
    fn replaces_collection_without_persisting_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("zerda/requests.json");
        let mut examples = Draft::examples();
        examples[0].token = "private".into();
        save(&path, &examples).unwrap();
        assert!(!fs::read_to_string(&path).unwrap().contains("private"));
        examples[0].token.clear();
        save(&path, &examples[..1]).unwrap();
        assert_eq!(read(&path).unwrap(), examples[..1]);
    }

    #[test]
    fn only_missing_environments_use_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("requests.json");
        assert_eq!(environments(&path).unwrap(), Environment::defaults());
        fs::write(environment_path(&path), "[]").unwrap();
        assert_eq!(
            environments(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        fs::write(environment_path(&path), "[").unwrap();
        assert!(environments(&path).is_err());
    }

    #[test]
    fn rejects_broken_collection() {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), "[{").unwrap();
        assert!(read(file.path()).is_err());
    }

    #[test]
    fn folders_keep_their_order_and_fall_back_to_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("zerda/requests.json");
        assert!(folders(&path).is_empty());
        save(&folder_path(&path), &["用户服务", "开发测试"]).unwrap();
        assert_eq!(folders(&path), ["用户服务", "开发测试"]);
        fs::write(folder_path(&path), "{").unwrap();
        assert!(folders(&path).is_empty());
    }

    #[test]
    fn settings_fall_back_to_defaults_and_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("zerda/settings.json");
        assert_eq!(read_settings(&path).unwrap(), Settings::default());
        let settings = Settings {
            radius: 18,
            appearance: zerda_settings::Appearance::Dark,
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        assert_eq!(read_settings(&path).unwrap(), settings);
        fs::write(&path, "{").unwrap();
        assert!(read_settings(&path).is_err());
    }
}
