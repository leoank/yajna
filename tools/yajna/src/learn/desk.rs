//! What a checkout knows of a lesson's teacher besides the lesson: the last block it was shown, whether
//! it is waiting now, and when it last ran a command. In `.yajna/learn/` of the checkout, where
//! whatever sees the lesson's files sees it, and never committed.

use std::fs::{self, File, OpenOptions};
use std::path::PathBuf;
use std::time::SystemTime;

use crate::vault::{At, Res, Vault};

pub(crate) struct Desk {
    dir: PathBuf,
    id: String,
}

impl Desk {
    pub fn of(vault: &Vault, id: &str) -> Desk {
        Desk {
            dir: vault.root.join(".yajna/learn"),
            id: id.to_string(),
        }
    }

    pub(super) fn file(&self, what: &str) -> PathBuf {
        self.dir.join(format!("{}.{what}", self.id))
    }

    /// The directory, which git does not look into.
    pub(super) fn make(&self) -> Res<()> {
        fs::create_dir_all(&self.dir).at(&self.dir)?;
        let ignore = self.dir.join(".gitignore");
        if !ignore.exists() {
            fs::write(&ignore, "*\n").at(&ignore)?;
        }
        Ok(())
    }

    /// The number of the last block of the learner's that the teacher has been shown.
    pub fn shown(&self) -> u64 {
        let text = fs::read_to_string(self.file("shown")).unwrap_or_default();
        text.trim().parse().unwrap_or(0)
    }

    /// The teacher ran a command now, and has been shown the learner's blocks up to `n`.
    pub fn called(&self, n: u64) -> Res<()> {
        self.make()?;
        let path = self.file("shown");
        fs::write(&path, format!("{n}\n")).at(&path)
    }

    /// When the teacher last ran a command.
    #[allow(dead_code)] // the app's, with the driver that has no session to ask
    pub fn last_call(&self) -> Option<SystemTime> {
        fs::metadata(self.file("shown")).ok()?.modified().ok()
    }

    /// The file a waiting teacher holds the lock of.
    pub fn waiting_file(&self) -> Res<File> {
        self.make()?;
        let path = self.file("wait");
        let mut open = OpenOptions::new();
        open.create(true).truncate(false).write(true);
        open.open(&path).at(&path)
    }

    /// Whether a teacher waits for the learner now.
    #[allow(dead_code)] // the app's
    pub fn is_waiting(&self) -> bool {
        File::open(self.file("wait")).is_ok_and(|f| f.try_lock_shared().is_err())
    }
}
