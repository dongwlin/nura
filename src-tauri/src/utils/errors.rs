use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Uninitialized(&'static str),
    Unsupported(&'static str),
}

impl Display for AppError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Uninitialized(name) => write!(formatter, "{name} is not initialized"),
            Self::Unsupported(name) => write!(formatter, "{name} is not supported yet"),
        }
    }
}

impl Error for AppError {}

pub type AppResult<T> = Result<T, AppError>;
