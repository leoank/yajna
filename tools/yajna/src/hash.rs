//! Hashes: SHA-256, which pages record, and the one that names files outside the notebook.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::Path;

use sha2::{Digest, Sha256};

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn sha256_file(path: &Path) -> io::Result<String> {
    let mut sha = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut sha)?;
    Ok(format!("{:x}", sha.finalize()))
}

/// What names a file kept for `what` outside the notebook: the index, the ledger of writes applied,
/// a run's worktree.
pub(crate) fn name_of(what: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    what.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The standard library does not promise that its hasher says the same in every release. When this
    /// fails, a new toolchain would leave the index, the ledger and the worktrees of runs there are now
    /// unfound: keep the old hash, do not change the numbers.
    #[test]
    fn a_name_is_the_same_as_it_ever_was() {
        assert_eq!(name_of("yajna"), 0x8d8689164bed46e9);
        #[cfg(unix)]
        assert_eq!(name_of(Path::new("/home/ada/mylab")), 0x2c0100fe4806bab6);
        #[cfg(unix)]
        assert_eq!(
            name_of((PathBuf::from("/a/.git"), Some(PathBuf::from("notes")))),
            0xd41e824cc4ae0b59
        );
        assert_eq!(
            name_of((&"gpu1".to_string(), &"~/mylab".to_string())),
            0x03e21ec60b26dc43
        );
    }
}
