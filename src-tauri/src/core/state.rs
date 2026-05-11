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
    pub saved_sysproxy_state: Mutex<Option<ProxyState>>,
    pub lifecycle: Mutex<ProxyLifecycle>,
    pub language: Mutex<String>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            saved_sysproxy_state: Mutex::new(None),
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
