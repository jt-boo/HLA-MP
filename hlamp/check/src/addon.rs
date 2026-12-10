//! Putting the HLA-MP addon into the game's addon folder and taking it out.
//!
//! The game loads local addons from `game/hlvr_addons/<name>/`. The addon is
//! copied, not linked: a symbolic link needs extra rights on Windows.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The addon's folder name, which is also the name `addon_enable` takes.
pub const NAME: &str = "hlamp";

/// The game's addon folder, `game/hlvr_addons`, under the game folder.
pub fn addons_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("game").join("hlvr_addons")
}

/// What [`install`] did, so [`Installed::remove`] can undo exactly that.
#[derive(Debug)]
pub struct Installed {
    /// The copied addon, `.../hlvr_addons/hlamp`.
    pub path: PathBuf,
    /// The addon folder, if `install` created it.
    created_addons_dir: Option<PathBuf>,
}

/// Copies the addon at `src` (a folder holding `addoninfo.txt`) to
/// `<addons_dir>/hlamp`, replacing an older copy there. Creates `addons_dir`
/// if it is missing.
pub fn install(src: &Path, addons_dir: &Path) -> io::Result<Installed> {
    if !src.join("addoninfo.txt").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not an addon (no addoninfo.txt)", src.display()),
        ));
    }
    let created_addons_dir = if addons_dir.is_dir() {
        None
    } else {
        fs::create_dir_all(addons_dir)?;
        Some(addons_dir.to_path_buf())
    };
    let dest = addons_dir.join(NAME);
    if dest.exists() {
        fs::remove_dir_all(&dest)?;
    }
    copy_dir(src, &dest)?;
    Ok(Installed {
        path: dest,
        created_addons_dir,
    })
}

impl Installed {
    /// Deletes the copied addon, and the addon folder too if `install`
    /// created it and nothing else is in it now.
    pub fn remove(self) -> io::Result<()> {
        if self.path.exists() {
            fs::remove_dir_all(&self.path)?;
        }
        if let Some(dir) = self.created_addons_dir {
            if fs::read_dir(&dir)?.next().is_none() {
                fs::remove_dir(&dir)?;
            }
        }
        Ok(())
    }
}

fn copy_dir(src: &Path, dest: &Path) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let to = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh empty folder under the system temp folder.
    fn temp_dir() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "hlamp-check-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_addon(root: &Path) -> PathBuf {
        let src = root.join("src").join(NAME);
        fs::create_dir_all(src.join("scripts").join("vscripts")).unwrap();
        fs::write(src.join("addoninfo.txt"), "\"AddonInfo\" {}").unwrap();
        fs::write(
            src.join("scripts").join("vscripts").join("hlamp_main.lua"),
            "print('hi')",
        )
        .unwrap();
        src
    }

    #[test]
    fn installs_into_a_new_addon_folder_and_removes_it_all() {
        let root = temp_dir();
        let src = fake_addon(&root);
        let addons = root.join("game").join("hlvr_addons");

        let inst = install(&src, &addons).unwrap();
        assert_eq!(inst.path, addons.join(NAME));
        let lua = addons.join(NAME).join("scripts/vscripts/hlamp_main.lua");
        assert_eq!(fs::read_to_string(&lua).unwrap(), "print('hi')");

        inst.remove().unwrap();
        assert!(!addons.exists(), "the folder it created is gone");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn keeps_an_existing_addon_folder_and_other_addons() {
        let root = temp_dir();
        let src = fake_addon(&root);
        let addons = root.join("hlvr_addons");
        fs::create_dir_all(addons.join("someone_elses")).unwrap();

        let inst = install(&src, &addons).unwrap();
        inst.remove().unwrap();
        assert!(addons.join("someone_elses").is_dir());
        assert!(!addons.join(NAME).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn replaces_an_older_copy() {
        let root = temp_dir();
        let src = fake_addon(&root);
        let addons = root.join("hlvr_addons");
        fs::create_dir_all(addons.join(NAME)).unwrap();
        fs::write(addons.join(NAME).join("stale.lua"), "old").unwrap();

        install(&src, &addons).unwrap();
        assert!(!addons.join(NAME).join("stale.lua").exists());
        assert!(addons.join(NAME).join("addoninfo.txt").is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_a_folder_that_is_not_an_addon() {
        let root = temp_dir();
        let err = install(&root, &root.join("hlvr_addons")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert!(!root.join("hlvr_addons").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_repo_addon_is_an_addon() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addon/hlamp");
        assert!(src.join("addoninfo.txt").is_file());
        assert!(src.join("scripts/vscripts/hlamp_main.lua").is_file());
    }
}
