//! Progress reporting: TTY status bar via indicatif, off when non-interactive.

use indicatif::{ProgressBar, ProgressStyle};
use std::io::IsTerminal;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressMode {
    Off,
    On,
}

impl ProgressMode {
    /// Resolve display mode from flags and stderr TTY state.
    ///
    /// - `--quiet` / `--no-progress` → Off
    /// - `--progress` → On
    /// - default → On iff stderr is a terminal
    pub fn resolve(force_on: bool, force_off: bool) -> Self {
        if force_off {
            return Self::Off;
        }
        if force_on {
            return Self::On;
        }
        if std::io::stderr().is_terminal() {
            Self::On
        } else {
            Self::Off
        }
    }
}

pub struct Progress {
    bar: Option<ProgressBar>,
}

impl Progress {
    pub fn new(mode: ProgressMode, total_bytes: u64) -> Self {
        let bar = match mode {
            ProgressMode::Off => None,
            ProgressMode::On => {
                let pb = ProgressBar::new(total_bytes);
                pb.set_style(
                    ProgressStyle::with_template(
                        "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})",
                    )
                    .unwrap_or_else(|_| ProgressStyle::default_bar())
                    .progress_chars("#>-"),
                );
                pb.enable_steady_tick(Duration::from_millis(100));
                Some(pb)
            }
        };
        Self { bar }
    }

    pub fn set_position(&self, done: u64) {
        if let Some(bar) = &self.bar {
            bar.set_position(done);
        }
    }

    pub fn finish(&self) {
        if let Some(bar) = &self.bar {
            bar.finish_and_clear();
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_flags() {
        assert_eq!(ProgressMode::resolve(true, false), ProgressMode::On);
        assert_eq!(ProgressMode::resolve(false, true), ProgressMode::Off);
        assert_eq!(ProgressMode::resolve(true, true), ProgressMode::Off);
    }
}
