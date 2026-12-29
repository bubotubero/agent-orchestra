//! Cross-platform real-time speaker output via `cpal` (WASAPI / CoreAudio / ALSA).
//!
//! Enabled only with `--features native-audio`. Owns `DspRenderer` exclusively on the
//! real-time audio callback thread and receives `RenderCommand`s and mix/soundpack
//! updates via non-blocking `try_lock()` queues so the audio callback never stalls.

use crate::{DspRenderer, LayerMixerLevels, PreparedAction, prepare_command};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use orchestra_protocol::{RenderCommand, SoundpackManifest};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Default)]
struct AudioControlBridge {
    actions: VecDeque<PreparedAction>,
    pending_levels: Option<LayerMixerLevels>,
    pending_soundpack: Option<SoundpackManifest>,
}

/// Thread-safe handle to the live OS audio output stream.
pub struct NativeAudioOutput {
    bridge: Arc<Mutex<AudioControlBridge>>,
    soundpack: Mutex<SoundpackManifest>,
    active_voices: Arc<AtomicUsize>,
    shutdown: Arc<AtomicBool>,
    owner_thread: Option<JoinHandle<()>>,
    pub info: AudioDeviceInfo,
}

impl NativeAudioOutput {
    /// Opens the OS default output device at its native sample rate and starts playback.
    pub fn try_start(
        soundpack: SoundpackManifest,
        initial_levels: LayerMixerLevels,
    ) -> Result<Self, String> {
        let bridge = Arc::new(Mutex::new(AudioControlBridge::default()));
        let active_voices = Arc::new(AtomicUsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::sync_channel::<Result<AudioDeviceInfo, String>>(1);

        let bridge_thread = Arc::clone(&bridge);
        let voices_thread = Arc::clone(&active_voices);
        let shutdown_thread = Arc::clone(&shutdown);
        let pack_for_thread = soundpack.clone();

        // Own `cpal::Stream` on a dedicated thread so `NativeAudioOutput` is `Send` on all OSes.
        let owner_thread = thread::spawn(move || {
            let host = cpal::default_host();
            let Some(device) = host.default_output_device() else {
                let _ = tx.send(Err("no default audio output device found".to_string()));
                return;
            };
            let device_name = device
                .name()
                .unwrap_or_else(|_| "default output".to_string());
            let supported = match device.default_output_config() {
                Ok(cfg) => cfg,
                Err(e) => {
                    let _ = tx.send(Err(format!("failed to query default output config: {e}")));
                    return;
                }
            };

            let sample_format = supported.sample_format();
            let channels = supported.channels();
            let sample_rate = supported.sample_rate().0;
            let stream_config: StreamConfig = supported.into();

            let mut dsp = DspRenderer::new(pack_for_thread, sample_rate);
            dsp.levels = initial_levels;

            let stream_result = match sample_format {
                SampleFormat::F32 => build_typed_stream::<f32>(
                    &device,
                    &stream_config,
                    channels as usize,
                    dsp,
                    bridge_thread,
                    voices_thread,
                ),
                SampleFormat::I16 => build_typed_stream::<i16>(
                    &device,
                    &stream_config,
                    channels as usize,
                    dsp,
                    bridge_thread,
                    voices_thread,
                ),
                SampleFormat::U16 => build_typed_stream::<u16>(
                    &device,
                    &stream_config,
                    channels as usize,
                    dsp,
                    bridge_thread,
                    voices_thread,
                ),
                other => Err(format!("unsupported sample format: {other:?}")),
            };

            let stream = match stream_result {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };

            if let Err(e) = stream.play() {
                let _ = tx.send(Err(format!("failed to start audio stream: {e}")));
                return;
            }

            let _ = tx.send(Ok(AudioDeviceInfo {
                device_name,
                sample_rate,
                channels,
            }));

            while !shutdown_thread.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(50));
            }
            drop(stream);
        });

        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(info)) => Ok(Self {
                bridge,
                soundpack: Mutex::new(soundpack),
                active_voices,
                shutdown,
                owner_thread: Some(owner_thread),
                info,
            }),
            Ok(Err(e)) => {
                shutdown.store(true, Ordering::Relaxed);
                let _ = owner_thread.join();
                Err(e)
            }
            Err(_) => {
                shutdown.store(true, Ordering::Relaxed);
                Err("timed out initializing native audio device".to_string())
            }
        }
    }

    /// Synthesizes voice buffers on the caller thread (20 ms daemon tick) and enqueues
    /// lightweight `PreparedAction`s so the real-time OS audio callback never stalls.
    pub fn push_commands(&self, cmds: Vec<RenderCommand>) {
        if cmds.is_empty() {
            return;
        }
        let pack = match self.soundpack.lock() {
            Ok(g) => g.clone(),
            Err(_) => return,
        };
        let sr = self.info.sample_rate as f32;
        let prepared: Vec<PreparedAction> = cmds
            .into_iter()
            .map(|c| prepare_command(&pack, sr, c))
            .collect();
        if let Ok(mut guard) = self.bridge.lock() {
            guard.actions.extend(prepared);
        }
    }

    pub fn set_levels(&self, levels: LayerMixerLevels) {
        if let Ok(mut guard) = self.bridge.lock() {
            guard.pending_levels = Some(levels);
        }
    }

    pub fn set_soundpack(&self, pack: SoundpackManifest) {
        if let Ok(mut guard) = self.soundpack.lock() {
            *guard = pack.clone();
        }
        if let Ok(mut guard) = self.bridge.lock() {
            guard.pending_soundpack = Some(pack);
        }
    }

    pub fn total_voice_count(&self) -> usize {
        self.active_voices.load(Ordering::Relaxed)
    }
}

impl Drop for NativeAudioOutput {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.owner_thread.take() {
            let _ = handle.join();
        }
    }
}

fn build_typed_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    mut dsp: DspRenderer,
    bridge: Arc<Mutex<AudioControlBridge>>,
    active_voices: Arc<AtomicUsize>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let ch = channels.max(1);
    let mut stereo_scratch = vec![0.0f32; 2048];

    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                // Non-blocking drain of pre-synthesized actions (< 5 µs, zero voice synthesis!)
                if let Ok(mut guard) = bridge.try_lock() {
                    if let Some(levels) = guard.pending_levels.take() {
                        dsp.levels = levels;
                    }
                    if let Some(pack) = guard.pending_soundpack.take() {
                        dsp.set_soundpack(pack);
                    }
                    while let Some(action) = guard.actions.pop_front() {
                        dsp.apply_prepared(action);
                    }
                }

                let frames = data.len() / ch;
                let needed = frames * 2;
                if stereo_scratch.len() < needed {
                    stereo_scratch.resize(needed, 0.0);
                }
                let slice = &mut stereo_scratch[..needed];
                dsp.render_interleaved(slice);
                active_voices.store(dsp.total_voice_count(), Ordering::Relaxed);

                for f in 0..frames {
                    let l = slice[f * 2];
                    let r = slice[f * 2 + 1];
                    let base = f * ch;
                    if ch == 1 {
                        data[base] = T::from_sample((l + r) * 0.5);
                    } else {
                        data[base] = T::from_sample(l);
                        data[base + 1] = T::from_sample(r);
                        for extra in 2..ch {
                            data[base + extra] = T::from_sample(0.0f32);
                        }
                    }
                }
            },
            |err| {
                eprintln!("orchestra-daemon audio stream error: {err}");
            },
            None,
        )
        .map_err(|e| format!("failed to build output stream: {e}"))
}
