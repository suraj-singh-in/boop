//! Post-processing hook (T-114): the user's own program gets the finished text on
//! stdin and its stdout replaces the text. Opt-in, runs on this computer only.
//!
//! Safety: the program is started directly (no shell, no arguments), without a console
//! window, with a time limit (it is killed when it runs over) and a cap on its output.
//! The text itself is never logged; only the status, exit code and duration are.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long the program may run before it is killed.
pub const HOOK_TIMEOUT: Duration = Duration::from_secs(10);
/// Largest output we accept.
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookError {
    /// The program does not exist or could not be started.
    Start,
    Timeout,
    /// Non-zero exit (`None` = ended by a signal).
    Failed(Option<i32>),
    /// Nothing but whitespace on stdout.
    Empty,
    NotUtf8,
    TooLarge,
}

impl std::fmt::Display for HookError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Start => write!(f, "the program could not be started"),
            Self::Timeout => write!(f, "the program took too long"),
            Self::Failed(Some(c)) => write!(f, "the program exited with code {c}"),
            Self::Failed(None) => write!(f, "the program was stopped"),
            Self::Empty => write!(f, "the program printed nothing"),
            Self::NotUtf8 => write!(f, "the program's output was not valid UTF-8"),
            Self::TooLarge => write!(f, "the program's output was too large"),
        }
    }
}

impl std::error::Error for HookError {}

/// Runs `program` with `text` on stdin and returns its trimmed stdout.
pub fn run_hook(program: &Path, text: &str, timeout: Duration) -> Result<String, HookError> {
    let started = Instant::now();
    let result = run(program, text, timeout);
    let duration_ms = started.elapsed().as_millis() as u64;
    match &result {
        Ok(_) => tracing::info!(target: "hook", status = "ok", duration_ms),
        Err(e) => tracing::warn!(target: "hook", status = %e, duration_ms),
    }
    result
}

fn run(program: &Path, text: &str, timeout: Duration) -> Result<String, HookError> {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|_| HookError::Start)?;

    // Feed stdin and drain stdout on their own threads so a program that reads
    // everything first, or writes a lot first, cannot deadlock us.
    let writer = child.stdin.take().map(|mut stdin| {
        let data = text.as_bytes().to_vec();
        // A program that exits without reading closes the pipe; that is fine.
        std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        })
    });
    let reader = child.stdout.take().map(|out| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = out.take(MAX_OUTPUT_BYTES as u64 + 1).read_to_end(&mut buf);
            buf
        })
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(HookError::Timeout);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(HookError::Start);
            }
        }
    };
    if let Some(w) = writer {
        let _ = w.join();
    }
    let bytes = reader.and_then(|r| r.join().ok()).unwrap_or_default();
    if !status.success() {
        return Err(HookError::Failed(status.code()));
    }
    if bytes.len() > MAX_OUTPUT_BYTES {
        return Err(HookError::TooLarge);
    }
    let out = String::from_utf8(bytes).map_err(|_| HookError::NotUtf8)?;
    let out = out.trim();
    if out.is_empty() {
        return Err(HookError::Empty);
    }
    Ok(out.to_string())
}

/// The test program `examples/hook_echo.rs`. `cargo test -p sayai-desktop` builds
/// examples into `<target>/<profile>/examples`; the test executable may sit in a
/// different build folder, so look in every ancestor of it.
#[cfg(test)]
pub(crate) fn test_program() -> std::path::PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let name = format!("hook_echo{}", std::env::consts::EXE_SUFFIX);
    exe.ancestors()
        .map(|a| a.join("examples").join(&name))
        .find(|p| p.exists())
        .unwrap_or_else(|| {
            panic!("{name} not built: run `cargo test -p sayai-desktop`, not only --lib")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);

    #[test]
    fn success_returns_the_programs_output() {
        let out = run_hook(&test_program(), "h\u{e9}llo world", LIMIT).unwrap();
        assert_eq!(out, "H\u{c9}LLO WORLD");
    }

    #[test]
    fn timeout_kills_the_program() {
        let t = Instant::now();
        let r = run_hook(&test_program(), "sleepy", Duration::from_millis(500));
        assert_eq!(r, Err(HookError::Timeout));
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn non_zero_exit_is_an_error() {
        assert_eq!(
            run_hook(&test_program(), "exit3", LIMIT),
            Err(HookError::Failed(Some(3)))
        );
    }

    #[test]
    fn empty_output_is_an_error() {
        assert_eq!(
            run_hook(&test_program(), "emptyout", LIMIT),
            Err(HookError::Empty)
        );
    }

    #[test]
    fn invalid_utf8_is_an_error() {
        assert_eq!(
            run_hook(&test_program(), "badutf", LIMIT),
            Err(HookError::NotUtf8)
        );
    }

    #[test]
    fn oversized_output_is_an_error() {
        assert_eq!(
            run_hook(&test_program(), "hugeout", LIMIT),
            Err(HookError::TooLarge)
        );
    }

    #[test]
    fn missing_program_is_an_error() {
        let p = Path::new(if cfg!(windows) {
            r"C:\definitely\missing\hook.exe"
        } else {
            "/definitely/missing/hook"
        });
        assert_eq!(run_hook(p, "x", LIMIT), Err(HookError::Start));
    }
}
