use std::env;
use std::path::{Path, PathBuf};

use crate::workbuddy;
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub home: PathBuf,
    pub database_path: PathBuf,
    pub prices_path: PathBuf,
    pub settings_path: PathBuf,
    pub downloads_dir: PathBuf,
    pub opencode_path: PathBuf,
    pub zcode_path: PathBuf,
    pub workbuddy_roots: Vec<PathBuf>,
}

impl AppPaths {
    pub fn discover() -> Result<Self> {
        let home = match env::var_os("USERPROFILE") {
            Some(value) => PathBuf::from(value),
            None => return Err("USERPROFILE is not set".into()),
        };
        let appdata = env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"));
        let localdata = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Local"));
        Ok(Self::from_roots(&home, &appdata, &localdata))
    }

    pub fn from_roots(home: &Path, appdata: &Path, localdata: &Path) -> Self {
        let app_dir = appdata.join("quota");
        Self {
            home: home.to_path_buf(),
            database_path: localdata.join("quota").join("usage.db"),
            prices_path: app_dir.join("prices.toml"),
            settings_path: app_dir.join("settings.json"),
            downloads_dir: home.join("Downloads"),
            opencode_path: home
                .join(".local")
                .join("share")
                .join("opencode")
                .join("opencode.db"),
            zcode_path: home
                .join(".zcode")
                .join("cli")
                .join("db")
                .join("db.sqlite"),
            workbuddy_roots: workbuddy::default_roots(home),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_data_config_and_download_paths() {
        let home = Path::new("C:\\Users\\tester");
        let appdata = Path::new("C:\\Users\\tester\\AppData\\Roaming");
        let localdata = Path::new("C:\\Users\\tester\\AppData\\Local");
        let paths = AppPaths::from_roots(home, appdata, localdata);

        assert!(paths.database_path.ends_with(Path::new("quota").join("usage.db")));
        assert!(paths.database_path.starts_with(localdata));
        assert_eq!(
            paths.prices_path,
            appdata.join("quota").join("prices.toml")
        );
        assert_eq!(
            paths.settings_path,
            appdata.join("quota").join("settings.json")
        );
        assert_eq!(paths.downloads_dir, home.join("Downloads"));
        assert_eq!(
            paths.opencode_path,
            home.join(".local")
                .join("share")
                .join("opencode")
                .join("opencode.db")
        );
        assert_eq!(
            paths.zcode_path,
            home.join(".zcode")
                .join("cli")
                .join("db")
                .join("db.sqlite")
        );
        assert_eq!(paths.workbuddy_roots, workbuddy::default_roots(home));
    }
}
