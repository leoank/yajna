//! What starts a lesson's teacher, wakes it and says whether it works (ADR-0063): a session runner,
//! named by `~/.config/yajna/learn.toml`. Without one, the default, a lesson says what to type in a
//! session. The one there is, `saarthi`, is built with the feature `teacher`.

// without the one runner there is, what only it uses is not used
#![cfg_attr(not(feature = "teacher"), allow(dead_code))]

#[cfg(feature = "teacher")]
mod saarthi;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use serde::Deserialize;

use crate::user::config_dir;
use crate::vault::Res;

/// Why a runner did not do something.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Failed {
    /// it could not be asked: it may be the next time
    Unreached(String),
    /// it was, and said no
    Refused(String),
}

impl Failed {
    pub fn why(&self) -> &str {
        match self {
            Failed::Unreached(why) | Failed::Refused(why) => why,
        }
    }
}

/// Whether a session works on a turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Works {
    Busy,
    Idle,
    Ended,
}

/// A tool a session asks its owner to allow.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Held {
    pub id: String,
    pub tool: String,
    /// what it would do, as JSON
    pub input: String,
}

pub(crate) trait Driver: Send + Sync {
    /// Start a session in `cwd` on `prompt`; its ID.
    fn start(&self, cwd: &Path, prompt: &str, labels: &[(&str, &str)]) -> Result<String, Failed>;
    /// Start a session in `cwd` that has all that was said in `session` so far, on `prompt`; its ID. `session`
    /// goes on as if nothing had been asked.
    fn fork(
        &self,
        session: &str,
        cwd: &Path,
        prompt: &str,
        labels: &[(&str, &str)],
    ) -> Result<String, Failed>;
    /// The sessions that are there with this label, for a start whose answer was lost.
    fn find(&self, label: (&str, &str)) -> Result<Vec<String>, Failed>;
    /// Say something to a session that is there.
    fn prompt(&self, session: &str, text: &str) -> Result<(), Failed>;
    /// Take up a session that ended, with something to say to it.
    fn resume(&self, session: &str, text: &str) -> Result<(), Failed>;
    /// Whether a session works, when it is one this started and can be heard of.
    fn works(&self, session: &str) -> Option<Works>;
    /// The error a session's last turn ended on, as its harness said it: an account's limit, a model that is
    /// not there. `None` until it is read, which `tell` then says. Never the session's own words: a
    /// teacher's may be what the learner is not to see yet.
    fn error(&self, session: &str) -> Option<String>;
    /// What a session waits for its owner to allow.
    fn held(&self, session: &str) -> Vec<Held>;
    /// The owner's answer to something held.
    fn answer(&self, session: &str, held: &str, allow: bool) -> Result<(), Failed>;
    /// Why nothing is heard of the sessions now.
    fn silent(&self) -> Option<String>;
    /// Say on `tx` whenever a session's state changes, from now on.
    fn tell(&self, tx: Sender<()>);
    /// What a start from `root` would meet: whether each thing is as it should be, and what it is.
    fn check(&self, root: &Path) -> Vec<(bool, String)>;
}

/// `~/.config/yajna/learn.toml`, a machine's own: written by hand or by its configuration, never by
/// yajna. A file of its own, since an older yajna refuses a table of `config.toml` it does not know.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    /// `none`, the default, or `saarthi`
    pub teacher: Option<String>,
    /// the hub's address
    pub hub: Option<String>,
    /// the file with this machine's token at the hub
    pub token_file: Option<String>,
    /// the hub's name for this machine's node (default: this machine's name)
    pub node: Option<String>,
    /// the model a teacher runs on (default: the node's)
    pub model: Option<String>,
    /// how long `yajna learn wait` waits, in seconds
    pub wait: Option<u64>,
}

pub(crate) fn config_path() -> PathBuf {
    config_dir().join("learn.toml")
}

pub(crate) fn config() -> Res<Config> {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => read(&text).map_err(|why| format!("{}:{why}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The settings in `text`; what is wrong is said by its line and its name and not as it stands there: a
/// token may have been put where its file belongs.
fn read(text: &str) -> Res<Config> {
    toml::from_str(text).map_err(|e: toml::de::Error| {
        let at = e.span().map_or(0, |s| s.start.min(text.len()));
        let line = text.get(..at).map_or(0, |before| before.matches('\n').count());
        let said = text.lines().nth(line).unwrap_or("");
        let key = said.split('=').next().unwrap_or("").trim();
        // a word that could be a setting's name, and no token
        let word = |c: char| c.is_ascii_lowercase() || c == '_';
        let named = said.contains('=') && key.len() <= 12 && key.chars().all(word);
        let key = if named { format!("`{key}`") } else { "this line".to_string() };
        format!(
            "{}: {key} is no setting, or its value is not of the right kind; the settings are teacher, hub, \
             token_file, node, model and wait",
            line + 1
        )
    })
}

/// The runner the machine's configuration names; `None` for none. With `watch` it follows the
/// sessions it started, which a server needs and a command does not.
pub(crate) fn driver(cfg: &Config, watch: bool) -> Res<Option<Arc<dyn Driver>>> {
    match cfg.teacher.as_deref() {
        None | Some("none") => Ok(None),
        #[cfg(feature = "teacher")]
        Some("saarthi") => {
            let hub = saarthi::Hub::new(cfg)?;
            if watch {
                hub.watch();
            }
            Ok(Some(Arc::new(hub)))
        }
        #[cfg(not(feature = "teacher"))]
        Some("saarthi") => {
            let _ = watch;
            Err(
                "this yajna was built without saarthi: its teachers are started by hand"
                    .to_string(),
            )
        }
        Some(_) => Err(format!(
            "{}: teacher is \"none\" or \"saarthi\"",
            config_path().display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_that_is_wrong_is_said_without_its_value() {
        assert_eq!(read("wait = 5\n").unwrap().wait, Some(5));
        for (text, says) in [
            (
                "teacher = \"saarthi\"\ntoken = \"s3cret\"\n",
                "2: `token` is no setting",
            ),
            (
                "wait = \"s3cret\"\n",
                "1: `wait` is no setting, or its value is not of the right kind",
            ),
            ("hub = \"x\"\ns3cret\n", "2: this line"),
            ("token_file = \"s3cret\n", "1: `token_file`"),
            ("s3cret = 1\n", "1: this line"),
        ] {
            let why = read(text).unwrap_err();
            assert!(why.contains(says) && !why.contains("s3cret"), "{why}");
        }
    }
}
