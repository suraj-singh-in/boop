//! Records 5 s from the default (or given) microphone and writes a 16 kHz mono WAV.
//!
//!     cargo run -p sayai-audio --example record_5s [-- <out.wav> [device-id]]
//!
//! Prints the available devices, level updates, VAD events and the output path.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use sayai_audio::{list_input_devices, AudioSource, CapturePump, CpalSource, PumpEvent};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let out = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("sayai_record_5s.wav"));
    let device_id = args.next();

    for d in list_input_devices()? {
        let mark = if d.is_default { "*" } else { " " };
        println!("{mark} {}  [{}]", d.name, d.id);
    }

    let stream = CpalSource::new(device_id).open()?;
    let mut pump = CapturePump::new(stream.reader);
    println!("recording 5 s at {} Hz… speak now", pump.sample_rate_hz());

    let mut events = Vec::new();
    let mut loudest = f32::MIN;
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(15));
        pump.poll(&mut events);
        for e in events.drain(..) {
            match e {
                PumpEvent::Level { peak_dbfs, .. } => loudest = loudest.max(peak_dbfs),
                PumpEvent::Error(err) => return Err(err.into()),
                other => println!("{other:?}"),
            }
        }
    }
    drop(stream.guard);
    pump.poll(&mut events);

    let audio = pump.finish()?;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: sayai_audio::STT_SAMPLE_RATE_HZ,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&out, spec)?;
    for s in &audio {
        w.write_sample((s.clamp(-1.0, 1.0) * 32_767.0) as i16)?;
    }
    w.finalize()?;
    println!(
        "wrote {} ({:.2} s, loudest {:.1} dBFS)",
        out.display(),
        audio.len() as f32 / 16_000.0,
        loudest
    );
    Ok(())
}
