use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("user tidak ditemukan")]
    UserNotFound,

    #[error("username atau email sudah digunakan")]
    Duplicate,

    #[error("email atau password salah")]
    InvalidCredentials,

    #[error("terjadi kesalahan pada server")]
    Internal(#[from] anyhow::Error),
}
