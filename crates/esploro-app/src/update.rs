use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use rune::{AppHandle, MessageButton, MessageDialog, Tx};

use crate::Esploro;

const RELEASES: &str = "https://github.com/matija/esploro/releases";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const SIGNED: &str = "=identifier \"app.esploro\" and anchor apple generic \
    and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
    and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
    and certificate leaf[subject.OU] = \"7FBV4ZK9AA\"";

#[derive(Default)]
pub struct Updates {
    pub available: Option<String>,
    pub installing: bool,
    checking: bool,
    app: Option<AppHandle<Esploro>>,
}

pub fn start(app: AppHandle<Esploro>) {
    let handle = app.clone();
    app.update(|s: &mut Esploro, _tx: &mut Tx| {
        s.updates.app = Some(handle);
    });
    if bundle().is_none() {
        return;
    }
    std::thread::spawn(move || {
        loop {
            if let Ok(Some(version)) = newer() {
                app.update(move |s: &mut Esploro, _tx: &mut Tx| {
                    if s.updates.available.as_deref() != Some(version.as_str()) {
                        s.updates.available = Some(version.clone());
                    }
                });
            }
            std::thread::sleep(DAY);
        }
    });
}

impl Updates {
    pub fn check(&mut self) {
        let Some(handle) = self.app.clone().filter(|_| !self.checking) else {
            return;
        };
        if self.installing {
            return;
        }
        self.checking = true;
        std::thread::spawn(move || {
            let found = newer();
            handle.update(move |s: &mut Esploro, _tx: &mut Tx| {
                s.updates.checking = false;
                match found {
                    Ok(Some(version)) => {
                        let answer = MessageDialog::new(format!("Esploro {version} is available"))
                            .detail(format!(
                                "You have {CURRENT}. Esploro will restart when the update is ready."
                            ))
                            .button(MessageButton::default_action("Update"))
                            .button(MessageButton::cancel("Later"))
                            .show();
                        s.updates.available = Some(version);
                        if answer == Some(0) {
                            s.updates.install();
                        }
                    }
                    Ok(None) => {
                        MessageDialog::new("Esploro is up to date")
                            .detail(format!("{CURRENT} is the latest version."))
                            .show();
                    }
                    Err(why) => {
                        MessageDialog::new("Couldn’t check for updates")
                            .detail(why)
                            .show();
                    }
                }
            });
        });
    }

    pub fn install(&mut self) {
        let (Some(handle), Some(version)) = (self.app.clone(), self.available.clone()) else {
            return;
        };
        if std::mem::replace(&mut self.installing, true) {
            return;
        }
        std::thread::spawn(move || {
            let done = replace(&version);
            handle.update(move |s: &mut Esploro, tx: &mut Tx| match done {
                Ok(()) => tx.relaunch(),
                Err(why) => {
                    s.updates.installing = false;
                    MessageDialog::new("Couldn’t update Esploro")
                        .detail(why)
                        .show();
                }
            });
        });
    }
}

fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe
        .ancestors()
        .find(|p| p.extension() == Some(OsStr::new("app")))?;
    Some(bundle.to_path_buf())
}

fn latest_from_redirect(page: &str) -> Option<String> {
    let (_, tag) = page.trim().rsplit_once("/tag/")?;
    let tag = tag.split(['?', '#']).next().unwrap_or(tag);
    let version = tag.strip_prefix('v').unwrap_or(tag);
    parts(version).is_some().then(|| version.to_string())
}

fn newer() -> Result<Option<String>, String> {
    let page = run(Command::new("/usr/bin/curl")
        .args(["-fsS", "--max-time", "20", "-o", "/dev/null"])
        .args(["-w", "%{redirect_url}"])
        .arg(format!("{RELEASES}/latest")))?;
    let latest =
        latest_from_redirect(&page).ok_or("GitHub didn’t say what the latest version is.")?;
    Ok((parts(&latest) > parts(CURRENT)).then_some(latest))
}

fn parts(version: &str) -> Option<[u32; 3]> {
    let parts: Result<Vec<u32>, _> = version.split('.').map(str::parse).collect();
    parts.ok()?.try_into().ok()
}

fn asset_name() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "Esploro-arm64.zip"
    } else {
        "Esploro-x64.zip"
    }
}

fn replace(version: &str) -> Result<(), String> {
    let bundle = bundle().ok_or("Esploro isn’t running from an app.")?;
    let work = bundle.with_file_name(".Esploro-update");
    fs::remove_dir_all(&work).ok();
    fs::create_dir(&work).map_err(
        |_| "Your account can’t change the folder Esploro is in. Download the new version instead.",
    )?;
    let done = fetch(version, &work).and_then(|new| swap(&new, &bundle, &work.join("old.app")));
    if bundle.exists() {
        fs::remove_dir_all(&work).ok();
    }
    done
}

fn fetch(version: &str, work: &Path) -> Result<PathBuf, String> {
    let zip = work.join("Esploro.zip");
    run(Command::new("/usr/bin/curl")
        .args(["-fsSL", "--proto", "=https", "--max-time", "900", "-o"])
        .arg(&zip)
        .arg(format!("{RELEASES}/download/{version}/{}", asset_name())))?;
    run(Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .args([&zip, work]))?;
    let new = work.join("Esploro.app");
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "-R", SIGNED])
        .arg(&new))
    .map_err(|why| format!("The download isn’t signed by the makers of Esploro. {why}"))?;
    let got = run(Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleShortVersionString", "raw"])
        .arg(new.join("Contents/Info.plist")))?;
    if got.trim() != version {
        return Err(format!("The download is version {} instead.", got.trim()));
    }
    Ok(new)
}

fn swap(new: &Path, bundle: &Path, old: &Path) -> Result<(), String> {
    let failed = |e| format!("Couldn’t replace the old version: {e}");
    fs::rename(bundle, old).map_err(failed)?;
    fs::rename(new, bundle)
        .inspect_err(|_| drop(fs::rename(old, bundle)))
        .map_err(failed)
}

fn run(command: &mut Command) -> Result<String, String> {
    let out = command.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parts("0.13.10") > parts("0.13.9"));
        assert!(parts("1.0.0") > parts("0.20.3"));
        assert_eq!(parts("0.2"), None);
        assert_eq!(parts("0.2.0-beta"), None);
    }

    #[test]
    fn latest_version_comes_from_the_release_redirect() {
        assert_eq!(
            latest_from_redirect("https://github.com/matija/esploro/releases/tag/0.13.0"),
            Some("0.13.0".into())
        );
        assert_eq!(
            latest_from_redirect("https://github.com/matija/esploro/releases/tag/v0.14.1"),
            Some("0.14.1".into())
        );
        assert_eq!(
            latest_from_redirect("https://github.com/matija/esploro/releases"),
            None
        );
    }

    #[test]
    fn a_swap_that_fails_leaves_the_old_app_in_place() {
        let dir = std::env::temp_dir().join(format!("esploro-swap-{}", std::process::id()));
        let (new, app, old) = (
            dir.join("new"),
            dir.join("Esploro.app"),
            dir.join("old.app"),
        );
        fs::create_dir_all(app.join("mine")).unwrap();
        assert!(swap(&new, &app, &old).is_err());
        assert!(app.join("mine").exists());
        fs::create_dir_all(new.join("theirs")).unwrap();
        swap(&new, &app, &old).unwrap();
        assert!(app.join("theirs").exists() && old.join("mine").exists());
        fs::remove_dir_all(&dir).ok();
    }
}
