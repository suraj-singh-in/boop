//! macOS voice control: enigo for input, `/usr/bin/open -a <path>` to open apps (no shell).

use std::process::Command;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::voice_control::ComputerAction;

use super::apps::AppEntry;
use super::{input, ComputerControl, Os};

pub struct MacControl;

impl ComputerControl for MacControl {
    fn knows_app(&self, name: &str) -> bool {
        super::apps::best_match(name, &super::apps::cached_apps()).is_some()
    }

    fn perform(&mut self, action: &ComputerAction) -> Result<String, SayAIError> {
        input::perform(action, Os::MacOs, &launch)
    }
}

fn launch(app: &AppEntry) -> Result<(), SayAIError> {
    let status = Command::new("/usr/bin/open")
        .arg("-a")
        .arg(&app.path)
        .status()
        .map_err(|e| {
            SayAIError::new(
                ErrorCode::Internal,
                format!("Couldn't open {}: {e}", app.name),
            )
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(SayAIError::new(
            ErrorCode::Internal,
            format!("Couldn't open {}. macOS refused to start it.", app.name),
        ))
    }
}
