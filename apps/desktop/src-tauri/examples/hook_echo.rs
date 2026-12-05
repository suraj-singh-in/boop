//! Test program for the post-processing hook (T-114). Reads stdin and, depending on
//! words in it, behaves badly; otherwise prints the text in upper case.
#![allow(clippy::print_stdout)]

use std::io::{Read, Write};

fn main() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let mut out = std::io::stdout();
    if input.contains("sleepy") {
        std::thread::sleep(std::time::Duration::from_secs(30));
    } else if input.contains("exit3") {
        std::process::exit(3);
    } else if input.contains("emptyout") {
        // prints nothing
    } else if input.contains("badutf") {
        let _ = out.write_all(&[0xff, 0xfe, 0x41]);
    } else if input.contains("hugeout") {
        let chunk = vec![b'a'; 64 * 1024];
        for _ in 0..20 {
            if out.write_all(&chunk).is_err() {
                break;
            }
        }
    } else {
        let _ = out.write_all(input.to_uppercase().as_bytes());
    }
}
