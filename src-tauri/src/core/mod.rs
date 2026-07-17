pub mod config_gen;
pub mod http;
pub mod rule_tag;
pub mod singbox;
pub mod state;
pub mod storage;
pub mod subscription;
pub mod sysproxy;
pub mod tun;

pub async fn cleanup_proxy_runtime(
    app: &tauri::AppHandle,
    manager: &singbox::SingBoxManager,
    state: &state::AppState,
) -> Result<(), String> {
    let stop_result = manager.stop().await;
    let proxy_result = {
        let mut session = state.system_proxy.lock().await;
        if !session.mutated {
            Ok(())
        } else if let Some(saved) = session.snapshot.clone() {
            match sysproxy::restore_proxy_state(Some(saved)) {
                Ok(()) => {
                    sysproxy::remove_persisted_proxy_state(app)?;
                    session.snapshot = None;
                    session.mutated = false;
                    Ok(())
                }
                Err(error) => Err(error),
            }
        } else {
            Err("System proxy ownership exists without a restorable snapshot".to_string())
        }
    };

    match (stop_result, proxy_result) {
        (Err(process_error), Err(proxy_error)) => Err(format!(
            "Failed to stop proxy process ({process_error}) and restore system proxy ({proxy_error})"
        )),
        (Err(error), _) | (_, Err(error)) => Err(error),
        _ => Ok(()),
    }
}
