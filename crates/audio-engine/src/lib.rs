use rustfft::{num_complex::Complex, FftPlanner};
use std::fs::File;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const FFT_SIZE: usize = 2048;
const EQ_CENTER_FREQS: [f32; 5] = [60.0, 250.0, 1000.0, 4000.0, 12000.0];

pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: usize,
    pub mono: Vec<f32>,
    pub duration_sec: f32,
}

/// Decode file audio (MP3, WAV, FLAC, OGG, M4A) menjadi PCM mono f32.
pub fn decode_audio_file(path: &Path) -> Result<DecodedAudio, String> {
    let file = File::open(path).map_err(|e| format!("Gagal membuka file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Format audio tidak didukung: {e}"))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "Tidak ada track audio ditemukan".to_string())?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Gagal inisialisasi decoder: {e}"))?;

    let mut mono = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(_)) => break,
            Err(e) => return Err(format!("Error membaca packet: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(format!("Error decode: {e}")),
        };

        let spec = *decoded.spec();
        let ch_count = spec.channels.count().max(1);
        let buf = sample_buf.get_or_insert_with(|| SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
        buf.copy_interleaved_ref(decoded);

        let samples = buf.samples();
        for frame in samples.chunks(ch_count) {
            let sum: f32 = frame.iter().sum();
            mono.push(sum / ch_count as f32);
        }
    }

    let duration_sec = mono.len() as f32 / sample_rate as f32;
    Ok(DecodedAudio { sample_rate, channels, mono, duration_sec })
}

/// Ekstrak peaks (0.0..=1.0) untuk SoundCloud-style waveform seek bar.
pub fn extract_waveform_peaks(mono: &[f32], num_peaks: usize) -> Vec<f32> {
    if mono.is_empty() || num_peaks == 0 {
        return vec![0.1; num_peaks];
    }
    let block_size = (mono.len() / num_peaks).max(1);
    let stride = (block_size / 64).max(1);
    let mut peaks = vec![0.0_f32; num_peaks];
    let mut max_peak = 0.001_f32;

    for (i, peak) in peaks.iter_mut().enumerate() {
        let start = i * block_size;
        let end = (start + block_size).min(mono.len());
        let mut sum_sq = 0.0_f32;
        let mut count = 0usize;
        let mut j = start;
        while j < end {
            let s = mono[j];
            sum_sq += s * s;
            count += 1;
            j += stride;
        }
        let rms = if count > 0 { (sum_sq / count as f32).sqrt() } else { 0.0 };
        *peak = rms;
        if rms > max_peak {
            max_peak = rms;
        }
    }

    for p in &mut peaks {
        *p = (*p / max_peak).powf(0.78).clamp(0.08, 1.0);
    }
    peaks
}

pub struct SpectrumAnalyzer {
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    hann: Vec<f32>,
    prev_mag: Vec<f32>,
}

impl SpectrumAnalyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let hann = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect();
        Self {
            fft,
            hann,
            prev_mag: vec![0.0; FFT_SIZE / 2],
        }
    }

    /// Hitung spektrum bar ter-smoothing + 5-Band EQ pada posisi `time_sec`.
    pub fn analyze_bars(
        &mut self,
        audio: &DecodedAudio,
        time_sec: f32,
        num_bars: usize,
        min_freq: f32,
        max_freq: f32,
        eq_bands: [f32; 5],
        smoothing: f32,
        sensitivity: f32,
    ) -> Vec<f32> {
        let center = (time_sec * audio.sample_rate as f32) as isize;
        let start = center - (FFT_SIZE as isize / 2);

        let mut buffer: Vec<Complex<f32>> = (0..FFT_SIZE)
            .map(|i| {
                let idx = start + i as isize;
                let s = if idx >= 0 && (idx as usize) < audio.mono.len() {
                    audio.mono[idx as usize]
                } else {
                    0.0
                };
                Complex::new(s * self.hann[i], 0.0)
            })
            .collect();

        self.fft.process(&mut buffer);

        let sm = smoothing.clamp(0.0, 0.95);
        let bin_count = FFT_SIZE / 2;
        let mut norm_bins = vec![0.0_f32; bin_count];

        for b in 0..bin_count {
            let mag = buffer[b].norm() / (FFT_SIZE as f32 * 0.5);
            self.prev_mag[b] = sm * self.prev_mag[b] + (1.0 - sm) * mag;
            let db = 20.0 * (self.prev_mag[b] + 1e-12).log10();
            norm_bins[b] = ((db + 100.0) / 70.0).clamp(0.0, 1.0);
        }

        let nyquist = audio.sample_rate as f32 * 0.5;
        let min_f = min_freq.max(20.0);
        let max_f = max_freq.min(nyquist).max(min_f + 50.0);

        (0..num_bars)
            .map(|i| {
                let t0 = i as f32 / num_bars as f32;
                let t1 = (i + 1) as f32 / num_bars as f32;
                let f_start = min_f * (max_f / min_f).powf(t0);
                let f_end = min_f * (max_f / min_f).powf(t1);
                let f_center = (f_start * f_end).sqrt();

                let b0 = ((f_start / nyquist) * bin_count as f32).floor().max(0.0) as usize;
                let b1 = (((f_end / nyquist) * bin_count as f32).floor() as usize)
                    .max(b0)
                    .min(bin_count - 1);

                let sum: f32 = norm_bins[b0..=b1].iter().sum();
                let avg = sum / (b1 - b0 + 1) as f32;
                (avg * eq_gain_at_freq(f_center, eq_bands) * sensitivity).clamp(0.0, 1.5)
            })
            .collect()
    }
}

fn eq_gain_at_freq(freq_hz: f32, bands: [f32; 5]) -> f32 {
    let lf = freq_hz.max(20.0).log10();
    let log_f = EQ_CENTER_FREQS.map(|f| f.log10());
    if lf <= log_f[0] {
        return bands[0];
    }
    if lf >= log_f[4] {
        return bands[4];
    }
    for i in 0..4 {
        if lf >= log_f[i] && lf <= log_f[i + 1] {
            let t = (lf - log_f[i]) / (log_f[i + 1] - log_f[i]);
            let mu = (1.0 - (t * std::f32::consts::PI).cos()) * 0.5;
            return bands[i] * (1.0 - mu) + bands[i + 1] * mu;
        }
    }
    1.0
}

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::io::BufReader;

pub struct AudioPlayer {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    sink: Option<Sink>,
}

impl AudioPlayer {
    pub fn new() -> Result<Self, String> {
        let (stream, handle) =
            OutputStream::try_default().map_err(|e| format!("Audio output error: {e}"))?;
        Ok(Self {
            _stream: stream,
            handle,
            sink: None,
        })
    }

    pub fn play_file(&mut self, path: &Path) -> Result<(), String> {
        self.stop();
        let file = File::open(path).map_err(|e| format!("Gagal buka audio: {e}"))?;
        let source = Decoder::new(BufReader::new(file))
            .map_err(|e| format!("Gagal decode playback: {e}"))?;
        let sink =
            Sink::try_new(&self.handle).map_err(|e| format!("Gagal buat audio sink: {e}"))?;
        sink.append(source);
        sink.play();
        self.sink = Some(sink);
        Ok(())
    }

    pub fn toggle_pause(&self) -> bool {
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                return true;
            } else {
                sink.pause();
                return false;
            }
        }
        false
    }

    pub fn is_playing(&self) -> bool {
        self.sink
            .as_ref()
            .map(|s| !s.is_paused() && !s.empty())
            .unwrap_or(false)
    }

    pub fn position_sec(&self) -> f32 {
        self.sink
            .as_ref()
            .map(|s| s.get_pos().as_secs_f32())
            .unwrap_or(0.0)
    }

    pub fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
    }

    pub fn seek(&self, sec: f32) -> Result<(), String> {
        if let Some(sink) = &self.sink {
            sink.try_seek(std::time::Duration::from_secs_f32(sec.max(0.0)))
                .map_err(|e| format!("Gagal seek: {e:?}"))?;
        }
        Ok(())
    }
}