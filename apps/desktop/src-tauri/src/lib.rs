//! SayAI desktop shell: wires Tauri to the SayAI crates.

/// Starts the Tauri application. Exits the process if the runtime cannot start.
pub fn run() {
    if let Err(err) = tauri::Builder::default().run(tauri::generate_context!()) {
        // No logger exists yet at this point; stderr is the only channel.
        eprintln!("SayAI failed to start: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    // Scripts, the installer and the credential-vault service name rely on these values.
    #[test]
    fn app_identity_matches_spec() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], "app.sayai.desktop");
        assert_eq!(conf["productName"], "SayAI");
    }
}
