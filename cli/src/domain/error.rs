use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("session introuvable : '{0}'")]
    SessionNotFound(String),

    #[error("toutes les sessions du programme sont déjà validées")]
    AllSessionsCompleted,

    #[error("configuration invalide : {0}")]
    InvalidConfig(String),
}
