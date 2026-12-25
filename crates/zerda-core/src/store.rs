use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::model::{Draft, Environment};
use crate::settings::Settings;

pub fn path() -> io::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("无法定位用户目录"))?;
    Ok(home.join(".config/zerda/requests.json"))
}

pub fn read(path: &Path) -> io::Result<Vec<Draft>> {
    match File::open(path) {
        Ok(file) => {
            let mut requests: Vec<Draft> = serde_json::from_reader(io::BufReader::new(file))?;
            for draft in &mut requests {
                if draft.body == crate::model::Body::GraphQL {
                    draft.protocol = crate::model::Protocol::GraphQL;
                }
            }
            Ok(requests)
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

pub fn save(path: &Path, requests: &[impl serde::Serialize]) -> io::Result<()> {
    save_json(path, requests)
}

/// Writes `value` as indented JSON, replacing `path` only once the whole file is on disk.
pub fn save_json(path: &Path, value: &(impl serde::Serialize + ?Sized)) -> io::Result<()> {
    write_atomic(path, |writer| {
        Ok(serde_json::to_writer_pretty(writer, value)?)
    })
}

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

pub fn environment_path(requests: &Path) -> PathBuf {
    requests.with_file_name("zerda.environments.json")
}

pub fn folder_path(requests: &Path) -> PathBuf {
    requests.with_file_name("zerda.folders.json")
}

/// The folders of the collection in the order they are shown, without the default one. A file
/// that is missing or unreadable holds no folders: the collection then takes them from its
/// requests, which is all an older workspace knows.
pub fn folders(requests: &Path) -> Vec<String> {
    File::open(folder_path(requests))
        .ok()
        .and_then(|file| serde_json::from_reader(io::BufReader::new(file)).ok())
        .unwrap_or_default()
}

/// Preferences of the application, next to the default collection.
pub fn settings_path() -> io::Result<PathBuf> {
    Ok(path()?.with_file_name("settings.json"))
}

/// Reads the preferences from `path`, or the defaults when it does not exist yet.
pub fn read_settings(path: &Path) -> io::Result<Settings> {
    match File::open(path) {
        Ok(file) => {
            let settings: Settings = serde_json::from_reader(io::BufReader::new(file))?;
            Ok(settings.sanitized())
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(err) => Err(err),
    }
}

/// The preferences of this user. A file that cannot be read falls back to the defaults, so a
/// broken file never keeps the application from starting.
pub fn settings() -> Settings {
    settings_path()
        .and_then(|path| read_settings(&path))
        .unwrap_or_default()
}

pub fn save_settings(path: &Path, settings: &Settings) -> io::Result<()> {
    save_json(path, settings)
}

pub fn environments(requests: &Path) -> io::Result<Vec<Environment>> {
    match File::open(environment_path(requests)) {
        Ok(file) => {
            let list: Vec<Environment> = serde_json::from_reader(io::BufReader::new(file))?;
            if list.is_empty() {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "环境列表为空"));
            }
            Ok(list)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Environment::defaults()),
        Err(e) => Err(e),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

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
            appearance: crate::settings::Appearance::Dark,
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        assert_eq!(read_settings(&path).unwrap(), settings);
        fs::write(&path, "{").unwrap();
        assert!(read_settings(&path).is_err());
    }
}
