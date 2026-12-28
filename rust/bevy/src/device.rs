//! The sound device: opens it, notices when it goes away, and carries on with the next one.
use crate::{real_seconds, CapturedSound, NatureAudio};
use bevy::{prelude::*, time::Real};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize,
};
use nature_sound::Mixer;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

/// Samples per buffer to ask for. At 48 kHz this is 10.7 ms: quick, without asking too much.
const BUFFER: u32 = 512;
/// Seconds between attempts to find a sound device.
const RETRY: f32 = 2.0;

#[derive(Default)]
pub(crate) struct Device {
    stream: Option<cpal::Stream>,
    lost: Arc<AtomicBool>,
    wait: f32,
    told: bool,
}

/// The rate the current device likes best.
pub(crate) fn usual_rate() -> Option<u32> {
    cpal::default_host().default_output_device()?.default_output_config().ok().map(|c| c.sample_rate())
}

pub(crate) fn keep_open(device: Option<NonSendMut<Device>>, mut audio: ResMut<NatureAudio>, time: Option<Res<Time<Real>>>) {
    let Some(mut d) = device else { return };
    if d.lost.swap(false, Ordering::Relaxed) {
        warn!("the sound device went away; looking for another");
        d.stream = None;
        d.wait = 0.0;
    }
    if d.stream.is_some() {
        return;
    }
    d.wait -= real_seconds(time.as_deref());
    if d.wait > 0.0 {
        return;
    }
    d.wait = RETRY;
    match open(&mut audio, &d.lost) {
        Ok((stream, name)) => {
            info!("nature sounds play on {name}");
            d.stream = Some(stream);
            d.told = false;
        }
        Err(e) => {
            if !std::mem::replace(&mut d.told, true) {
                warn!("no sound for now, will keep trying: {e}");
            }
        }
    }
}

fn open(audio: &mut NatureAudio, lost: &Arc<AtomicBool>) -> Result<(cpal::Stream, String), String> {
    let device = cpal::default_host().default_output_device().ok_or("there is no sound device")?;
    let best = device.default_output_config().map_err(|e| e.to_string())?;
    let have = audio.config.sample_rate;
    // keep the present rate if the device can do it, so that nothing has to start over
    let config = if best.sample_rate() == have {
        best
    } else {
        device
            .supported_output_configs()
            .ok()
            .and_then(|mut all| all.find(|c| c.channels() == best.channels() && c.sample_format() == best.sample_format() && (c.min_sample_rate()..=c.max_sample_rate()).contains(&have)))
            .map(|c| c.with_sample_rate(have))
            .unwrap_or(best)
    };
    if config.sample_rate() != have {
        audio.restart(config.sample_rate());
    }
    // the engine has limits of its own, and a wrong rate would change every pitch
    if !audio.mixer.lock().is_ok_and(|m| m.sample_rate() == config.sample_rate()) {
        return Err(format!("a sample rate of {} Hz is not supported", config.sample_rate()));
    }
    let mut c: StreamConfig = config.config();
    if let SupportedBufferSize::Range { min, max } = *config.buffer_size() {
        c.buffer_size = BufferSize::Fixed(BUFFER.clamp(min, max.max(min)));
    }
    let make = |c: StreamConfig| match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, c, audio.mixer.clone(), lost.clone()),
        SampleFormat::F64 => stream::<f64>(&device, c, audio.mixer.clone(), lost.clone()),
        SampleFormat::I16 => stream::<i16>(&device, c, audio.mixer.clone(), lost.clone()),
        SampleFormat::U16 => stream::<u16>(&device, c, audio.mixer.clone(), lost.clone()),
        SampleFormat::I24 => stream::<cpal::I24>(&device, c, audio.mixer.clone(), lost.clone()),
        SampleFormat::I32 => stream::<i32>(&device, c, audio.mixer.clone(), lost.clone()),
        SampleFormat::U8 => stream::<u8>(&device, c, audio.mixer.clone(), lost.clone()),
        f => Err(format!("the sound format {f} is not supported")),
    };
    // some systems refuse a chosen buffer size, so fall back to theirs
    let stream = make(c).or_else(|_| make(StreamConfig { buffer_size: BufferSize::Default, ..c }))?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, format!("{device} at {} Hz", config.sample_rate())))
}

fn stream<T: SizedSample + FromSample<f32>>(device: &cpal::Device, c: StreamConfig, mixer: Arc<Mutex<Mixer>>, lost: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let channels = c.channels.max(1) as usize;
    device
        .build_output_stream(
            c,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| match mixer.try_lock() {
                Ok(mut m) => fill(&mut m, out, channels),
                Err(_) => out.fill(T::from_sample(0.0)), // only while the device is being changed
            },
            move |e: cpal::Error| match e.kind() {
                ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated | ErrorKind::HostUnavailable | ErrorKind::BackendError => lost.store(true, Ordering::Relaxed),
                _ => {}
            },
            None,
        )
        .map_err(|e| e.to_string())
}

/// Spreads stereo over however many speakers there are.
fn fill<T: SizedSample + FromSample<f32>>(m: &mut Mixer, out: &mut [T], channels: usize) {
    let mut buf = [0f32; 512];
    for out in out.chunks_mut(256 * channels) {
        let n = out.len().div_ceil(channels) * 2;
        m.render(&mut buf[..n]);
        for (f, s) in out.chunks_mut(channels).zip(buf.as_chunks::<2>().0) {
            if channels == 1 {
                f[0] = T::from_sample((s[0] + s[1]) * 0.5);
                continue;
            }
            for (i, x) in f.iter_mut().enumerate() {
                *x = T::from_sample(s.get(i).copied().unwrap_or(0.0));
            }
        }
    }
}

/// Without a device the sounds still have to move on, or cues would never come and nothing would ever end.
pub(crate) fn without_device(device: Option<NonSend<Device>>, audio: Res<NatureAudio>, time: Option<Res<Time<Real>>>, captured: Option<ResMut<CapturedSound>>, mut part: Local<f32>) {
    if device.is_some_and(|d| d.stream.is_some()) {
        return;
    }
    let Ok(mut m) = audio.mixer.try_lock() else { return };
    let want = real_seconds(time.as_deref()) * m.sample_rate() as f32 + *part;
    *part = want.fract();
    let n = want as usize * 2;
    if let Some(mut c) = captured {
        let from = c.0.len();
        c.0.resize(from + n, 0.0);
        m.render(&mut c.0[from..]);
    } else {
        let mut buf = [0.0; 1024];
        let mut left = n;
        while left > 0 {
            let k = left.min(buf.len());
            m.render(&mut buf[..k]);
            left -= k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nature_sound::*;

    #[test]
    fn sound_fits_any_number_of_speakers() {
        let made = |channels: usize, frames: usize| {
            let mut b = Bank::new();
            b.add(packs::FIRE).unwrap();
            let (mut c, mut m) = engine(Config::default(), b);
            c.play(Sound::Fire(Fire::default()), Place::at([2.0, 0.0, 0.0])).unwrap();
            let mut out = vec![0i16; channels * frames];
            fill(&mut m, &mut out, channels);
            out
        };
        let (mono, two, six) = (made(1, 20_000), made(2, 20_000), made(6, 20_000));
        for i in 0..20_000 {
            assert_eq!(two[i * 2..i * 2 + 2], six[i * 6..i * 6 + 2]);
            assert!(six[i * 6 + 2..i * 6 + 6].iter().all(|&x| x == 0));
            assert!((mono[i] as i32 * 2 - two[i * 2] as i32 - two[i * 2 + 1] as i32).abs() <= 3);
        }
        assert!(two.iter().any(|x| x.abs() > 300));
    }
}
