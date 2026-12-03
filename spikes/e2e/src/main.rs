//! T-005 throwaway spike: audio -> 16 kHz mono -> whisper-rs -> clipboard paste.
//! Not production code: unwraps and simple resampling are fine here.
//!
//! cargo run --release -- --model <ggml.bin> [--wav <file>] [--mic <secs>] [--paste]
//! --paste only fires if the foreground window is Notepad, so it can never type elsewhere.

use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

struct Args {
    model: String,
    wav: Option<String>,
    mic_secs: Option<u64>,
    paste: bool,
}

fn parse_args() -> Args {
    let mut a = Args { model: String::new(), wav: None, mic_secs: None, paste: false };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        match k.as_str() {
            "--model" => a.model = it.next().unwrap(),
            "--wav" => a.wav = it.next(),
            "--mic" => a.mic_secs = it.next().map(|s| s.parse().unwrap()),
            "--paste" => a.paste = true,
            other => panic!("unknown arg {other}"),
        }
    }
    assert!(!a.model.is_empty(), "--model is required");
    a
}

fn to_mono(samples: &[f32], channels: usize) -> Vec<f32> {
    samples.chunks(channels).map(|f| f.iter().sum::<f32>() / channels as f32).collect()
}

/// Linear-interpolation resampler with a box pre-filter. Good enough for a spike;
/// the real pipeline uses rubato (T-022).
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let win = ratio.ceil().max(1.0) as usize;
    let filtered: Vec<f32> = (0..input.len())
        .map(|i| {
            let lo = i.saturating_sub(win / 2);
            let hi = (i + win / 2 + 1).min(input.len());
            input[lo..hi].iter().sum::<f32>() / (hi - lo) as f32
        })
        .collect();
    let out_len = (input.len() as f64 / ratio) as usize;
    (0..out_len)
        .map(|n| {
            let pos = n as f64 * ratio;
            let i = pos as usize;
            let frac = (pos - i as f64) as f32;
            let a = filtered[i.min(filtered.len() - 1)];
            let b = filtered[(i + 1).min(filtered.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

fn read_wav(path: &str) -> (Vec<f32>, u32) {
    let mut r = hound::WavReader::open(path).unwrap();
    let spec = r.spec();
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => {
            let max = (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.unwrap() as f32 / max).collect()
        }
        hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap()).collect(),
    };
    println!(
        "wav: {} Hz, {} ch, {} bit, {:.2} s",
        spec.sample_rate,
        spec.channels,
        spec.bits_per_sample,
        raw.len() as f64 / spec.channels as f64 / spec.sample_rate as f64
    );
    (to_mono(&raw, spec.channels as usize), spec.sample_rate)
}

fn record_mic(secs: u64) -> (Vec<f32>, u32) {
    let host = cpal::default_host();
    let dev = host.default_input_device().expect("no input device");
    let cfg = dev.default_input_config().unwrap();
    let rate = cfg.sample_rate();
    let ch = cfg.channels() as usize;
    println!("mic: {:?}, {:?}", cfg.sample_format(), cfg);
    let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<f32>::new()));
    let b2 = buf.clone();
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => dev.build_input_stream(
            cfg.config(),
            move |d: &[f32], _| b2.lock().unwrap().extend_from_slice(d),
            |e| eprintln!("stream error: {e}"),
            None,
        ),
        cpal::SampleFormat::I16 => dev.build_input_stream(
            cfg.config(),
            move |d: &[i16], _| {
                b2.lock().unwrap().extend(d.iter().map(|s| *s as f32 / 32768.0))
            },
            |e| eprintln!("stream error: {e}"),
            None,
        ),
        f => panic!("unsupported sample format {f:?}"),
    }
    .unwrap();
    stream.play().unwrap();
    println!("recording {secs} s… speak now");
    std::thread::sleep(Duration::from_secs(secs));
    drop(stream);
    let data = buf.lock().unwrap().clone();
    let rate_hz: u32 = rate.into();
    (to_mono(&data, ch), rate_hz)
}

fn foreground_is_notepad() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
    let mut name = [0u16; 64];
    // SAFETY: plain Win32 calls with a valid buffer.
    let n = unsafe { GetClassNameW(GetForegroundWindow(), name.as_mut_ptr(), name.len() as i32) };
    let class = String::from_utf16_lossy(&name[..n.max(0) as usize]);
    println!("foreground window class: {class}");
    class == "Notepad"
}

fn paste(text: &str) {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};
    let mut cb = arboard::Clipboard::new().unwrap();
    let previous = cb.get_text().ok();
    cb.set_text(text.to_string()).unwrap();
    let mut e = Enigo::new(&Settings::default()).unwrap();
    e.key(Key::Control, Direction::Press).unwrap();
    e.key(Key::Unicode('v'), Direction::Click).unwrap();
    e.key(Key::Control, Direction::Release).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    if let Some(p) = previous {
        cb.set_text(p).unwrap();
    }
}

fn main() {
    let args = parse_args();
    let (mono, rate) = match (&args.wav, args.mic_secs) {
        (Some(w), _) => read_wav(w),
        (None, Some(s)) => record_mic(s),
        _ => panic!("give --wav or --mic"),
    };
    let audio = resample(&mono, rate, 16_000);
    let audio_secs = audio.len() as f64 / 16_000.0;

    let t0 = Instant::now();
    let ctx = WhisperContext::new_with_params(&args.model, WhisperContextParameters::default())
        .unwrap();
    let load = t0.elapsed();

    let t1 = Instant::now();
    let mut state = ctx.create_state().unwrap();
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("en"));
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_n_threads(std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(4));
    state.full(params, &audio).unwrap();
    let mut text = String::new();
    for seg in state.as_iter() {
        text.push_str(&seg.to_string());
    }
    let text = text.trim().to_string();
    let proc = t1.elapsed();

    println!("text: {text}");
    println!(
        "audio {:.2} s | load {} ms | process {} ms | RTF {:.3}",
        audio_secs,
        load.as_millis(),
        proc.as_millis(),
        proc.as_secs_f64() / audio_secs
    );

    if args.paste {
        println!("pasting in 3 s if Notepad is in front…");
        std::thread::sleep(Duration::from_secs(3));
        if foreground_is_notepad() {
            paste(&text);
            println!("pasted");
        } else {
            println!("skipped: foreground window is not Notepad");
        }
    }
}
