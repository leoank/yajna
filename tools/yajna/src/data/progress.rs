//! The progress bar a long transfer draws on a terminal.

use std::cell::Cell;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

use crate::data::human;

// --- progress --------------------------------------------------------------------------

/// A one-line bar on stderr for a transfer that may take a while: drawn when stderr is a
/// terminal and the transfer has run for half a second, at most ten times a second, and
/// cleared when it ends so the lines saying what was done stay the record.
/// `YAJNA_PROGRESS=0` turns it off, `1` draws it always and at once (the tests).
pub(crate) struct Progress {
    pub(crate) label: String,
    pub(crate) total: Option<u64>,
    pub(crate) done: Cell<u64>,
    pub(crate) start: Instant,
    pub(crate) drawn: Cell<Option<Instant>>,
    pub(crate) on: bool,
    pub(crate) eager: bool,
}

impl Progress {
    pub(crate) fn new(label: impl Into<String>, total: Option<u64>) -> Self {
        use std::io::IsTerminal;
        let (on, eager) = match std::env::var("YAJNA_PROGRESS").as_deref() {
            Ok("1") => (true, true),
            Ok("0") => (false, false),
            _ => (std::io::stderr().is_terminal(), false),
        };
        Progress {
            label: label.into(),
            total,
            done: Cell::new(0),
            start: Instant::now(),
            drawn: Cell::new(None),
            on,
            eager,
        }
    }

    pub(crate) fn add(&self, n: u64) {
        self.done.set(self.done.get() + n);
        if !self.on {
            return;
        }
        let now = Instant::now();
        let due = match self.drawn.get() {
            Some(t) => now - t >= Duration::from_millis(100),
            None => self.eager || now - self.start >= Duration::from_millis(500),
        };
        if due {
            self.drawn.set(Some(now));
            self.draw(now);
        }
    }

    /// Take the bar off the line, for a message; the next `add` draws it again.
    pub(crate) fn clear(&self) {
        if self.drawn.take().is_some() {
            let mut e = std::io::stderr().lock();
            let _ = write!(e, "\r\x1b[K");
            let _ = e.flush();
        }
    }

    pub(crate) fn draw(&self, now: Instant) {
        let done = self.done.get();
        let secs = (now - self.start).as_secs_f64();
        let rate = if secs >= 0.1 {
            format!(", {}/s", human((done as f64 / secs) as u64))
        } else {
            String::new()
        };
        let line = match self.total {
            Some(total) if total > 0 => {
                let frac = (done as f64 / total as f64).min(1.0);
                let fill = (frac * 24.0) as usize;
                let pct = (frac * 100.0) as u32;
                format!(
                    "{} [{}{}] {pct:>3}% {} of {}{rate}",
                    self.label,
                    "#".repeat(fill),
                    "-".repeat(24 - fill),
                    human(done.min(total)),
                    human(total)
                )
            }
            _ => format!("{} {}{rate}", self.label, human(done)),
        };
        let mut e = std::io::stderr().lock();
        let _ = write!(e, "\r{line}\x1b[K");
        let _ = e.flush();
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if self.drawn.get().is_some() {
            self.draw(Instant::now());
            let mut e = std::io::stderr().lock();
            let _ = write!(e, "\r\x1b[K");
            let _ = e.flush();
        }
    }
}

/// A reader or writer that counts what passes through it on a `Progress`.
pub(crate) struct Counted<'b, T> {
    pub(crate) inner: T,
    pub(crate) bar: &'b Progress,
}

impl<T: Read> Read for Counted<'_, T> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.bar.add(n as u64);
        Ok(n)
    }
}

impl<T: Write> Write for Counted<'_, T> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.bar.add(n as u64);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}
