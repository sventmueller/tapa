//! The error of the release, deploy and the steps they take.

use std::fmt;
use std::path::PathBuf;
use std::process::ExitStatus;

#[derive(Debug)]
pub(crate) enum Error {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Spawn {
        command: String,
        source: std::io::Error,
    },
    Failed {
        command: String,
        status: ExitStatus,
    },
    Parse {
        what: String,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A refusal or finding with no error below it.
    Message(String),
    Context {
        message: String,
        source: Box<Error>,
    },
}

impl Error {
    pub(crate) fn parse(what: impl Into<String>, source: impl std::error::Error + Send + Sync + 'static) -> Error {
        Error::Parse {
            what: what.into(),
            source: Box::new(source),
        }
    }
}

// Display shows the whole chain, unlike the usual convention, so an error formatted into a message loses no cause.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Error::Spawn { command, source } => write!(f, "{command}: {source}"),
            Error::Failed { command, status } => write!(f, "{command} failed with {status}"),
            Error::Parse { what, source } => write!(f, "{what}: {source}"),
            Error::Message(message) => f.write_str(message),
            Error::Context { message, source } => write!(f, "{message}: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } | Error::Spawn { source, .. } => Some(source),
            Error::Parse { source, .. } => Some(source.as_ref()),
            Error::Context { source, .. } => Some(source.as_ref()),
            Error::Failed { .. } | Error::Message(_) => None,
        }
    }
}

impl From<String> for Error {
    fn from(message: String) -> Error {
        Error::Message(message)
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Error {
        Error::Message(message.to_string())
    }
}

impl From<Error> for String {
    fn from(error: Error) -> String {
        error.to_string()
    }
}

#[cfg(test)]
impl Error {
    /// Causes included.
    pub(crate) fn contains(&self, text: &str) -> bool {
        self.to_string().contains(text)
    }
}

pub(crate) trait Context<T> {
    fn context(self, message: impl Into<String>) -> Result<T, Error>;
    fn with_context(self, message: impl FnOnce() -> String) -> Result<T, Error>;
}

impl<T, E: Into<Error>> Context<T> for Result<T, E> {
    fn context(self, message: impl Into<String>) -> Result<T, Error> {
        self.with_context(|| message.into())
    }

    fn with_context(self, message: impl FnOnce() -> String) -> Result<T, Error> {
        self.map_err(|source| Error::Context {
            message: message(),
            source: Box::new(source.into()),
        })
    }
}

/// After the task's own outcome was settled, which a cleanup's failure must not replace.
pub(crate) fn report_cleanup<E: fmt::Display>(what: &str, result: Result<(), E>) {
    if let Err(error) = result {
        eprintln!("xtask: {what} failed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;

    #[test]
    fn an_error_names_its_causes_and_keeps_them_as_sources() {
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "gone");
        let read: Result<(), Error> = Err(Error::Io {
            path: "/dist/appcast.xml".into(),
            source: io,
        });
        let error = read.context("checking the feed").unwrap_err();
        assert_eq!(error.to_string(), "checking the feed: /dist/appcast.xml: gone");
        let cause = error.source().expect("the read error");
        assert_eq!(cause.to_string(), "/dist/appcast.xml: gone");
        assert_eq!(cause.source().expect("the io error").to_string(), "gone");
        assert_eq!(String::from(Error::from("refused")), "refused");
        let json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let parsed = Error::parse("notarytool's answer", json);
        assert!(parsed.to_string().starts_with("notarytool's answer: "), "{parsed}");
        assert!(parsed.source().is_some());
    }
}
