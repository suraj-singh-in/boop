//! T-108 spike: is Parakeet (sherpa-onnx, CPU) faster than Whisper on CPU here?
//! Usage: parakeet-spike <model dir> <wav 16 kHz mono> [threads]
use std::time::Instant;

use sherpa_rs::transducer::{TransducerConfig, TransducerRecognizer};

fn read_wav(path: &str) -> (u32, Vec<f32>) {
    let mut r = hound::WavReader::open(path).expect("wav");
    let spec = r.spec();
    let ch = usize::from(spec.channels);
    let s: Vec<f32> = r
        .samples::<i16>()
        .map(|x| f32::from(x.unwrap()) / 32768.0)
        .collect();
    (spec.sample_rate, s.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = &args[1];
    let threads: i32 = args.get(3).and_then(|t| t.parse().ok()).unwrap_or(4);
    let (rate, audio) = read_wav(&args[2]);
    let secs = audio.len() as f64 / f64::from(rate);

    let t = Instant::now();
    let mut rec = TransducerRecognizer::new(TransducerConfig {
        encoder: format!("{dir}/encoder.int8.onnx"),
        decoder: format!("{dir}/decoder.int8.onnx"),
        joiner: format!("{dir}/joiner.int8.onnx"),
        tokens: format!("{dir}/tokens.txt"),
        num_threads: threads,
        sample_rate: 16_000,
        feature_dim: 80,
        decoding_method: "greedy_search".into(),
        model_type: "nemo_transducer".into(),
        ..Default::default()
    })
    .expect("load");
    println!("load    {} ms", t.elapsed().as_millis());

    for i in 0..4 {
        let t = Instant::now();
        let text = rec.transcribe(rate, &audio);
        let ms = t.elapsed().as_millis();
        println!(
            "run {i}   {ms} ms for {secs:.2} s (RTF {:.3}) threads {threads}",
            ms as f64 / 1000.0 / secs
        );
        if i == 0 {
            println!("text    {}", text.trim());
        }
    }
}
