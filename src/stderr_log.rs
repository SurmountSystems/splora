//! Stderr logger with optional jiff millisecond timestamps.
//!
//! Replaces `stderrlog`, which depends on unmaintained chrono
//! (RUSTSEC-2026-0543). Verbosity mapping matches that crate: 0 error, 1
//! warn, 2 info, 3 debug, 4+ trace.

use jiff::ZonedDateTime;
use log::{LevelFilter, Log, Metadata, Record};
use std::io::{self, Write};

/// Millisecond local timestamp on, or off.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Timestamp {
    /// No timestamp prefix.
    Off,
    /// Local time with millisecond precision and a numeric offset.
    Millisecond,
}

/// Logger settings stored on [`crate::config::Config`] after init.
#[derive(Clone, Debug)]
pub struct StdErrLog {
    verbosity: LevelFilter,
    timestamp: Timestamp,
    show_level: bool,
}

/// Creates a new stderr logger. Default verbosity is error, timestamps off.
pub fn new() -> StdErrLog {
    StdErrLog {
        verbosity: LevelFilter::Error,
        timestamp: Timestamp::Off,
        show_level: true,
    }
}

impl StdErrLog {
    /// 0 error, 1 warn, 2 info, 3 debug, 4 or more trace.
    pub fn verbosity(&mut self, verbosity: usize) -> &mut Self {
        self.verbosity = match verbosity {
            0 => LevelFilter::Error,
            1 => LevelFilter::Warn,
            2 => LevelFilter::Info,
            3 => LevelFilter::Debug,
            _ => LevelFilter::Trace,
        };
        self
    }

    /// Enable or disable the millisecond local timestamp prefix.
    pub fn timestamp(&mut self, timestamp: Timestamp) -> &mut Self {
        self.timestamp = timestamp;
        self
    }

    /// Install this logger as the process `log` backend.
    pub fn init(&mut self) -> Result<(), log::SetLoggerError> {
        log::set_max_level(self.verbosity);
        log::set_boxed_logger(Box::new(self.clone()))
    }
}

impl Log for StdErrLog {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.verbosity
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let mut line = String::new();
        if self.timestamp == Timestamp::Millisecond {
            line.push_str(&format_millisecond_timestamp(&ZonedDateTime::now()));
            line.push_str(" - ");
        }
        if self.show_level {
            line.push_str(record.level().as_str());
            line.push(' ');
        }
        let _ = writeln!(io::stderr(), "{}{}", line, record.args());
    }

    fn flush(&self) {
        let _ = io::stderr().flush();
    }
}

/// Local timestamp matching stderrlog's millisecond chrono format.
pub fn format_millisecond_timestamp(now: &ZonedDateTime) -> String {
    let subsec_ns = now.timestamp().subsec_nanosecond();
    let millis = u32::try_from(subsec_ns.unsigned_abs())
        .unwrap_or(0)
        .min(999_999_999)
        / 1_000_000;
    format!(
        "{}.{:03}{}",
        now.strftime("%Y-%m-%dT%H:%M:%S"),
        millis,
        now.offset()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    #[test]
    fn millisecond_timestamp_has_fraction_and_offset() {
        let zone = TimeZone::fixed(jiff::tz::offset(-5));
        let now = date(2024, 6, 19)
            .at(15, 22, 45, 123_000_000)
            .to_zoned_datetime(zone)
            .expect("fixed offset zoned datetime");
        let formatted = format_millisecond_timestamp(&now);
        assert!(formatted.contains("2024-06-19T15:22:45.123"), "{formatted}");
        assert!(formatted.contains("-05"), "{formatted}");
    }

    #[test]
    fn verbosity_zero_is_error() {
        let mut log = new();
        log.verbosity(0);
        assert_eq!(log.verbosity, LevelFilter::Error);
        log.verbosity(4);
        assert_eq!(log.verbosity, LevelFilter::Trace);
    }
}
