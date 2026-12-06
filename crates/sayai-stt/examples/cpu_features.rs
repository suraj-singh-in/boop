//! Prints the CPU features whisper.cpp was compiled for (e.g. `AVX2 = 1 | AVX512 = 0`).
//! Release builds must not need AVX-512: a build that did crashed with 0xc000001d on
//! CPUs without it (scripts/build-installer.bat, .github/workflows/installers.yml).
//!
//!   cargo run --release -p sayai-stt --features whisper --example cpu_features

fn main() {
    println!("{}", whisper_rs::print_system_info());
}
