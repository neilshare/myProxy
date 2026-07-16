pub mod config_gen;
pub mod http;
pub mod singbox;
pub mod state;
pub mod subscription;
pub mod sysproxy;
pub mod tun;

pub async fn cleanup_proxy_runtime(
    manager: &singbox::SingBoxManager,
    state: &state::AppState,
) -> Result<(), String> {
    let stop_result = manager.stop().await;
    let saved_state = state.saved_sysproxy_state.lock().await.take();
    let proxy_result = if let Some(saved) = saved_state {
        sysproxy::restore_proxy_state(Some(saved))
    } else {
        sysproxy::disable_system_proxy()
    };

    match (stop_result, proxy_result) {
        (Err(process_error), Err(proxy_error)) => Err(format!(
            "Failed to stop proxy process ({process_error}) and restore system proxy ({proxy_error})"
        )),
        (Err(error), _) | (_, Err(error)) => Err(error),
        _ => Ok(()),
    }
}
