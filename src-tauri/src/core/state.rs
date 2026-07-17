use crate::core::sysproxy::ProxyState;
use std::time::Instant;
use tokio::sync::Mutex;

/// A-1: Centralized state machine for proxy lifecycle management
#[derive(Debug, Clone)]
pub enum ProxyLifecycle {
    /// No proxy running
    Idle,
    /// Proxy is starting up
    Starting { mode: String, started_at: Instant },
    /// Proxy is running and healthy
    Running { mode: String, pid: Option<u32> },
    /// Proxy is shutting down
    Stopping,
    /// Proxy encountered an error
    Error { message: String },
}

impl ProxyLifecycle {
    pub fn is_running(&self) -> bool {
        matches!(self, ProxyLifecycle::Running { .. })
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, ProxyLifecycle::Idle)
    }

    pub fn mode(&self) -> Option<&str> {
        match self {
            ProxyLifecycle::Starting { mode, .. } => Some(mode),
            ProxyLifecycle::Running { mode, .. } => Some(mode),
            _ => None,
        }
    }
}

impl std::fmt::Display for ProxyLifecycle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProxyLifecycle::Idle => write!(f, "Idle"),
            ProxyLifecycle::Starting { mode, .. } => write!(f, "Starting({})", mode),
            ProxyLifecycle::Running { mode, pid } => write!(f, "Running({}, pid={:?})", mode, pid),
            ProxyLifecycle::Stopping => write!(f, "Stopping"),
            ProxyLifecycle::Error { message } => write!(f, "Error({})", message),
        }
    }
}

pub struct AppState {
    pub system_proxy: Mutex<SystemProxySession>,
    /// Serializes every lifecycle transaction, not just state transitions.
    pub operation: Mutex<()>,
    pub lifecycle: Mutex<ProxyLifecycle>,
    pub language: Mutex<String>,
}

#[derive(Debug, Default)]
pub struct SystemProxySession {
    pub snapshot: Option<ProxyState>,
    pub mutated: bool,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            system_proxy: Mutex::new(SystemProxySession::default()),
            operation: Mutex::new(()),
            lifecycle: Mutex::new(ProxyLifecycle::Idle),
            language: Mutex::new("en-US".to_string()),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{AppState, SystemProxySession};
    use std::sync::Arc;

    #[test]
    fn a_new_session_has_no_system_proxy_ownership() {
        let session = SystemProxySession::default();
        assert!(!session.mutated);
        assert!(session.snapshot.is_none());
    }

    #[tokio::test]
    async fn operation_mutex_serializes_lifecycle_transactions() {
        let state = Arc::new(AppState::new());
        let first = state.operation.lock().await;
        let contender = Arc::clone(&state);
        let blocked = tokio::time::timeout(std::time::Duration::from_millis(20), async move {
            let _second = contender.operation.lock().await;
        })
        .await;
        assert!(blocked.is_err());
        drop(first);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(20), state.operation.lock())
                .await
                .is_ok()
        );
    }
}
