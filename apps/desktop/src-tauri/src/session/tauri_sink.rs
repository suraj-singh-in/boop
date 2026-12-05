//! Sends coordinator events to the webviews and shows/hides the overlay.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sayai_core::events::{
    AudioLevel, CaptureState, InsertionResultEvent, TranscriptCompleted, TranscriptFinal,
    AUDIO_LEVEL, CAPTURE_STATE_CHANGED, INSERTION_RESULT, TRANSCRIPT_COMPLETED, TRANSCRIPT_FINAL,
};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::coordinator::EventSink;
use crate::overlay::{self, overlay_action, OverlayAction};
use crate::tray;

pub struct TauriSink<R: Runtime> {
    app: AppHandle<R>,
    /// Bumped on every show, so a delayed hide never hides a newer session's pill.
    generation: Arc<AtomicU64>,
}

impl<R: Runtime> TauriSink<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self {
            app,
            generation: Arc::new(AtomicU64::new(0)),
        }
    }
}

impl<R: Runtime> EventSink for TauriSink<R> {
    fn notice(&self, message: &str) {
        let _ = self.app.emit(
            sayai_core::events::NOTICE,
            sayai_core::events::Notice {
                message: message.to_string(),
            },
        );
    }

    fn capture_state(&self, state: &CaptureState) {
        // Emit failures only mean no window is listening yet.
        let _ = self.app.emit(CAPTURE_STATE_CHANGED, state);
        let _ = tray::set_tray_state(&self.app, tray::tray_state_for(state.status));
        // T-104: start/stop/error cues, when the user keeps them on.
        if let Some(settings) = self.app.try_state::<crate::model_root::SettingsState>() {
            crate::sounds::play_for(state.status, &settings.get().sounds);
        }
        match overlay_action(state.status) {
            OverlayAction::Show => {
                self.generation.fetch_add(1, Ordering::SeqCst);
                let _ = overlay::show(&self.app);
            }
            // Mini bar: the window stays; the overlay shows the idle bar instead.
            OverlayAction::HideAfter(_) | OverlayAction::Hide
                if overlay::mini_bar_on(&self.app) => {}
            OverlayAction::HideAfter(ms) => {
                let seen = self.generation.load(Ordering::SeqCst);
                let (app, generation) = (self.app.clone(), Arc::clone(&self.generation));
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(ms));
                    if generation.load(Ordering::SeqCst) == seen {
                        let _ = overlay::hide(&app);
                    }
                });
            }
            OverlayAction::Hide => {
                let _ = overlay::hide(&self.app);
            }
            OverlayAction::Keep => {}
        }
    }

    fn audio_level(&self, level: &AudioLevel) {
        let _ = self.app.emit(AUDIO_LEVEL, level);
    }

    fn insertion_result(&self, event: &InsertionResultEvent) {
        let _ = self.app.emit(INSERTION_RESULT, event);
    }

    fn transcript_final(&self, event: &TranscriptFinal) {
        let _ = self.app.emit(TRANSCRIPT_FINAL, event);
    }

    fn transcript_completed(&self, event: &TranscriptCompleted) {
        let _ = self.app.emit(TRANSCRIPT_COMPLETED, event);
    }
}
