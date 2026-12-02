use laravel::errors::Status;

/// Why a short URL can't be created, or why the configuration is invalid.
///
/// The messages are the PHP package's, so logs and API responses read the same in both stacks.
/// Returned from a handler with `?`, each one responds with its status.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
pub enum ShortUrlError {
    #[error("No destination URL has been set.")]
    #[status(422)]
    MissingDestination,

    #[error("The destination URL must begin with an allowed prefix: {0}")]
    #[status(422)]
    SchemeNotAllowed(String),

    #[error("The redirect status code must be a valid redirect HTTP status code.")]
    #[status(422)]
    InvalidRedirectStatus,

    #[error("The activation date must not be in the past.")]
    #[status(422)]
    ActivationInThePast,

    #[error("The deactivation date must not be in the past.")]
    #[status(422)]
    DeactivationInThePast,

    #[error("The deactivation date must not be before the activation date.")]
    #[status(422)]
    DeactivationBeforeActivation,

    #[error("A short URL with this key already exists.")]
    #[status(409)]
    KeyTaken,

    #[error("{0}")]
    #[status(500)]
    InvalidConfig(String),
}
