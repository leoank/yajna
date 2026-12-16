//! Watch a directory recursively with notify's recommended watcher, as yajna-serve builds it,
//! and write one line per event path: unix time in ns, kind, rescan flag, path.
//! usage: watchprobe <dir> <out file>; prints "ready <seconds>" on stderr once watching.
use notify::{Event, RecursiveMode, Watcher};
use std::io::Write;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("dir");
    let out = args.next().expect("out file");
    let (tx, rx) = std::sync::mpsc::channel();
    let t0 = Instant::now();
    let mut w = notify::recommended_watcher(move |r: notify::Result<Event>| {
        let _ = tx.send((SystemTime::now(), r));
    })
    .expect("watcher");
    w.watch(dir.as_ref(), RecursiveMode::Recursive).expect("watch");
    eprintln!("ready {:.3}", t0.elapsed().as_secs_f64());
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).expect("out"));
    for (t, r) in rx {
        let ns = t.duration_since(UNIX_EPOCH).unwrap().as_nanos();
        match r {
            Ok(e) => {
                let rescan = e.need_rescan();
                if e.paths.is_empty() {
                    let _ = writeln!(f, "{ns}\t{:?}\t{rescan}\t-", e.kind);
                }
                for p in &e.paths {
                    let _ = writeln!(f, "{ns}\t{:?}\t{rescan}\t{}", e.kind, p.display());
                }
            }
            Err(e) => {
                let _ = writeln!(f, "{ns}\terror {e}\ttrue\t-");
            }
        }
        let _ = f.flush();
    }
}
