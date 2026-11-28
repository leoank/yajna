# ADR-0044: Counter IDs are allocated under a lock on `counters.yaml` itself

Status: accepted
Date: 2026-11-28
Amends: ADR-0036 (the counter lock "beside `notes/counters.yaml`")

## Context
Counter IDs (`PRJ`, `PRO`, `MAT`, `EQP`, `BLD`, `REV`) are the last number of their prefix in
`notes/counters.yaml`, plus one. The CLI read the file, added one and wrote it back with no
lock. ADR-0036 adds a second writer, the socket service, and asks for a lock the CLI takes
too. EXP-20261128-qdp45p ran 16 `yajna new` at once in fresh labs: unlocked, all 20 trials
gave pages that shared IDs, and in 7 the counters of other prefixes were lost, because a
process read the file while another had truncated it to write it, and wrote back only its
own counter. No command failed.

## Decision
- Every change to `counters.yaml` (`Vault::update_counters`: allocating, `renumber`'s bump,
  the ID migration) holds an exclusive `std::fs::File::lock` (flock on Unix, `LockFileEx`
  on Windows) on `counters.yaml` itself from the read to the write. Reading takes a shared
  lock.
- The new text is written over the old and the file is then cut to its length. Counters
  only grow, so the file is never empty or short at any moment, even to a reader that
  takes no lock.
- With the lock, the same 20 trials gave 16 distinct IDs and intact counters every time.

## Alternatives considered
- **A lock file beside `counters.yaml`**, as ADR-0036 wrote. Every existing notebook would
  show it as untracked until its `.gitignore` learned it, for no gain over locking the file
  that is changed.
- **A lock file in the index cache.** The CLI and a service started by launchd or systemd
  may not share `HOME`, `XDG_CACHE_HOME` or `YAJNA_CACHE`, and then not the lock.
- **Write a temporary file and rename it over `counters.yaml`.** Atomic for readers, but a
  process waiting on the old file's lock would then hold the lock on a file no longer at
  the path and read stale counters; it needs a reopen-and-compare loop the write-over does
  not.

## Consequences
- Two processes, or two threads each with its own handle, never get the same number.
- flock is advisory: an editor or a git checkout replacing `counters.yaml` during an
  allocation is not stopped by it. On NFS (a cluster's home), Linux maps flock to NFS's
  byte-range locks, which the server must support.
