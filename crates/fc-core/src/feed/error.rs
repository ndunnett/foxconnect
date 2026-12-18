use std::path::PathBuf;

#[derive(Debug)]
pub enum ParseError {
    Pattern {
        pattern: Box<str>,
        err: glob::PatternError,
    },
    Glob {
        err: glob::GlobError,
    },
    FileOpen {
        path: PathBuf,
        err: std::io::Error,
    },
    Duplicate {
        name: Box<str>,
    },
    NoName {
        path: PathBuf,
    },
    NameSplit {
        name: Box<str>,
    },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ParseError: ")?;

        match self {
            Self::Pattern { pattern, err } => {
                write!(f, "failed to parse glob pattern '{pattern}': {err}")
            }
            Self::Glob { err } => write!(f, "{err}"),
            Self::FileOpen { path, err } => {
                write!(
                    f,
                    "failed to open file at '{path}': {err}",
                    path = path.display()
                )
            }
            Self::Duplicate { name } => write!(f, "duplicate block: {name}"),
            Self::NoName { path } => write!(f, "block missing NAME in {}", path.display()),
            Self::NameSplit { name } => write!(f, "failed to split name '{name}'"),
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Pattern { err, .. } => Some(err),
            Self::Glob { err } => Some(err),
            Self::FileOpen { err, .. } => Some(err),
            _ => None,
        }
    }
}
