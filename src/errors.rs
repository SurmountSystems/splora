//! Indexer error types. Replaces the unmaintained `error-chain` crate.
//!
//! The tuple `Error(ErrorKind, _)` shape, `ResultExt::chain_err`, `bail!`,
//! `ensure!`, and `ChainedError::display_chain` match the old generated API
//! so call sites do not change.

use std::error::Error as StdError;
use std::fmt;

/// The kind of an indexer error.
#[derive(Debug)]
pub enum ErrorKind {
    /// Connection error.
    Connection(String),
    /// Interruption by external signal.
    Interrupt(i32),
    /// Too many unspent transaction outputs.
    TooManyUtxos(usize),
    /// Too many history transactions.
    TooManyTxs(usize),
    /// Client-proxied bitcoind RPC occupancy. REST maps this to HTTP 503.
    DaemonBusy(String),
    /// Client-proxied bitcoind RPC transport failure or timeout. REST maps this to HTTP 504.
    DaemonUnavailable(String),
    /// Checkpoint proof cache is held by another request. Electrum maps this to JSON-RPC busy.
    HeaderProofBusy,
    /// Electrum client error.
    #[cfg(feature = "electrum-discovery")]
    ElectrumClient(electrum_client::Error),
    /// String message, formerly error-chain's implicit `Msg` variant.
    Msg(String),
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::Connection(msg) => write!(f, "Connection error: {msg}"),
            ErrorKind::Interrupt(sig) => write!(f, "Interrupted by signal {sig}"),
            ErrorKind::TooManyUtxos(limit) => write!(
                f,
                "Too many unspent transaction outputs (>{limit}). Contact support to raise limits."
            ),
            ErrorKind::TooManyTxs(limit) => write!(
                f,
                "Too many history transactions (>{limit}). Contact support to raise limits."
            ),
            ErrorKind::DaemonBusy(msg) => write!(f, "Daemon is busy: {msg}"),
            ErrorKind::DaemonUnavailable(msg) => write!(f, "Daemon is unavailable: {msg}"),
            ErrorKind::HeaderProofBusy => write!(f, "Checkpoint proof busy, retry later"),
            #[cfg(feature = "electrum-discovery")]
            ErrorKind::ElectrumClient(e) => write!(f, "Electrum client error: {e:?}"),
            ErrorKind::Msg(s) => write!(f, "{s}"),
        }
    }
}

/// Indexer error. First field is the kind. Second field is the optional cause.
#[derive(Debug)]
pub struct Error(pub ErrorKind, pub Option<Box<dyn StdError + Send + Sync>>);

/// Convenient wrapper around `std::result::Result`.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Constructs an error from a kind.
    pub fn from_kind(kind: ErrorKind) -> Error {
        Error(kind, None)
    }

    /// Returns the kind of the error.
    pub fn kind(&self) -> &ErrorKind {
        &self.0
    }

    /// Short description. Matches the old error-chain `description()` strings.
    pub fn description(&self) -> &str {
        match &self.0 {
            ErrorKind::Connection(_) => "Connection error",
            ErrorKind::Interrupt(_) => "Interruption by external signal",
            ErrorKind::TooManyUtxos(_) => {
                "Too many unspent transaction outputs. Contact support to raise limits."
            }
            ErrorKind::TooManyTxs(_) => {
                "Too many history transactions. Contact support to raise limits."
            }
            ErrorKind::DaemonBusy(_) => "Daemon RPC concurrency limit reached",
            ErrorKind::DaemonUnavailable(_) => "Daemon RPC unavailable",
            ErrorKind::HeaderProofBusy => "Checkpoint proof busy, retry later",
            #[cfg(feature = "electrum-discovery")]
            ErrorKind::ElectrumClient(_) => "Electrum client error",
            ErrorKind::Msg(s) => s,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.1
            .as_ref()
            .map(|e| e.as_ref() as &(dyn StdError + 'static))
    }
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Self {
        Error::from_kind(kind)
    }
}

impl From<String> for ErrorKind {
    fn from(s: String) -> Self {
        ErrorKind::Msg(s)
    }
}

impl From<&str> for ErrorKind {
    fn from(s: &str) -> Self {
        ErrorKind::Msg(s.to_owned())
    }
}

impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::from_kind(s.into())
    }
}

impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error::from_kind(s.into())
    }
}

#[cfg(feature = "electrum-discovery")]
impl From<electrum_client::Error> for Error {
    fn from(e: electrum_client::Error) -> Self {
        Error::from_kind(ErrorKind::ElectrumClient(e))
    }
}

/// Additional methods for `Result` and `Option`.
pub trait ResultExt<T> {
    /// If this is `Err`/`None`, evaluate `callback` as a new kind and box the
    /// original error as the cause.
    fn chain_err<F, EK>(self, callback: F) -> Result<T>
    where
        F: FnOnce() -> EK,
        EK: Into<ErrorKind>;
}

impl<T, E> ResultExt<T> for std::result::Result<T, E>
where
    E: StdError + Send + Sync + 'static,
{
    fn chain_err<F, EK>(self, callback: F) -> Result<T>
    where
        F: FnOnce() -> EK,
        EK: Into<ErrorKind>,
    {
        self.map_err(move |e| Error(callback().into(), Some(Box::new(e))))
    }
}

impl<T> ResultExt<T> for Option<T> {
    fn chain_err<F, EK>(self, callback: F) -> Result<T>
    where
        F: FnOnce() -> EK,
        EK: Into<ErrorKind>,
    {
        self.ok_or_else(move || Error::from_kind(callback().into()))
    }
}

/// Prints the error and its cause chain.
pub struct DisplayChain<'a>(&'a Error);

impl fmt::Display for DisplayChain<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)?;
        let mut source = StdError::source(self.0);
        while let Some(err) = source {
            write!(f, "\nCaused by: {err}")?;
            source = err.source();
        }
        Ok(())
    }
}

/// Display of the full cause chain. Product call sites use `display_chain`.
pub trait ChainedError {
    /// Object that prints this error and every cause.
    fn display_chain(&self) -> DisplayChain<'_>;
}

impl ChainedError for Error {
    fn display_chain(&self) -> DisplayChain<'_> {
        DisplayChain(self)
    }
}

/// Returns from the function with an error.
macro_rules! bail {
    ($e:expr) => {
        return Err(::std::convert::Into::into($e));
    };
    ($fmt:expr, $($arg:tt)+) => {
        return Err(format!($fmt, $($arg)+).into());
    };
}
pub(crate) use bail;

/// Returns from the function with an error if the condition is false.
macro_rules! ensure {
    ($cond:expr, $e:expr) => {
        if !$cond {
            bail!($e);
        }
    };
    ($cond:expr, $fmt:expr, $($arg:tt)+) => {
        if !$cond {
            bail!($fmt, $($arg)+);
        }
    };
}
pub(crate) use ensure;
