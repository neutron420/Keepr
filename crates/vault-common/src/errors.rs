use thiserror::Error;

pub type VaultResult<T> = Result<T, VaultError>;

#[derive(Error, Debug)]
pub enum VaultError {
    #[error("Authentication failed: invalid password, key file, or recovery code")]
    InvalidCredentials,

    #[error("Vault file is corrupted or tampered: {0}")]
    Corrupted(String),

    #[error("Header validation failed: {0}")]
    InvalidHeader(String),

    #[error("Invalid KDF parameter: {0}")]
    InvalidKdfParam(String),

    #[error("AEAD authentication tag mismatch or decryption failure")]
    AeadError,

    #[error("Recovery code format or checksum is invalid")]
    InvalidRecoveryCode,

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization / CBOR error: {0}")]
    Serialization(String),

    #[error("Project '{0}' was not found")]
    ProjectNotFound(String),

    #[error("Project '{0}' already exists")]
    ProjectAlreadyExists(String),

    #[error("Secret key '{0}' was not found")]
    SecretNotFound(String),

    #[error("Duplicate secret key '{0}' in project")]
    DuplicateSecretKey(String),

    #[error("Session is locked or inactive")]
    SessionLocked,

    #[error("Unauthorized action or operation: {0}")]
    Unauthorized(String),

    #[error("Environment file parsing error on line {line}: {reason}")]
    EnvParseError { line: usize, reason: String },

    #[error("Platform security error: {0}")]
    Platform(String),

    #[error("Feature not supported or disabled: {0}")]
    Unsupported(String),
}
