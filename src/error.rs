//! Error type returned by fallible [`Lootr`](crate::Lootr) operations.

use std::{error::Error, fmt};

/// Errors that can occur when working with a [`Lootr`](crate::Lootr) bag.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LootrError {
    /// The requested branch path does not exist.
    ///
    /// Contains the full requested path.
    BranchNotFound(String),
}

impl fmt::Display for LootrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LootrError::BranchNotFound(path) => write!(f, "this branch does not exist: {path}"),
        }
    }
}

impl Error for LootrError {}
