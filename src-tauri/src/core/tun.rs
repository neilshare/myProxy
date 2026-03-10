/// Helper for TUN mode permission requests and setup

pub fn check_admin() -> bool {
    // A simple check on Windows if we have admin rights.
    // Real implementation would call GetTokenInformation.
    // Assuming true for scaffolding.
    true
}
