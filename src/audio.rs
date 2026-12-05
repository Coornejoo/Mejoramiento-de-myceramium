use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use bevy::prelude::*;

use crate::seasons::{Season, SeasonState};

const SAMPLE_RATE: u32 = 24_000;
const CHUNK_FRAMES: usize = 600; // 25 ms por bloque

#[derive(Debug, Clone, Copy)]
pub enum SfxKind {
    BuildHypha,
    EvolveOrgan,
    Prune,
    SeasonChange,
    Milestone,
    #[allow(dead_code)]
    PestAlert,
}

enum AudioMsg {
    Sfx(SfxKind),
    AmbientState {
        flow: f32,
        season: Season,
        paused: bool,
    },
    SetVolume(f32),
    SetMuted(bool),
    Shutdown,
}

#[derive(Resource)]
pub struct AudioEngine {
    tx: SyncSender<AudioMsg>,
    pub muted: bool,
    pub volume: f32,
    pub backend_name: &'static str,
    worker: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::sync_channel::<AudioMsg>(64);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<&'static str>(1);

        let worker = thread::spawn(move || {
            let mut sink = AudioSink::spawn();
            let _ = ready_tx.send(sink.backend_name());

            let mut synth = PentatonicSynth::new();
            let mut buf = vec![0i16; CHUNK_FRAMES * 2];

            loop {
                while let Ok(msg) = rx.try_recv() {
                    match msg {
                        AudioMsg::Sfx(kind) => synth.trigger_sfx(kind),
                        AudioMsg::AmbientState {
                            flow,
                            season,
                            paused,
                        } => synth.set_ambient(flow, season, paused),
                        AudioMsg::SetVolume(v) => synth.volume = v.clamp(0.0, 1.0),
                        AudioMsg::SetMuted(m) => synth.muted = m,
                        AudioMsg::Shutdown => {
                            sink.shutdown();
                            return;
                        }
                    }
                }

                if sink.has_process() {
                    synth.render_chunk(&mut buf);
                    if !sink.write_pcm(&buf) {
                        // Pipe cerrado: degradar a modo silencioso sin errores ni panic
                        sink.shutdown();
                    }
                }
                thread::sleep(Duration::from_millis(22));
            }
        });

        let backend_name = ready_rx.recv_timeout(Duration::from_millis(300)).unwrap_or("silencio");

        Self {
            tx,
            muted: false,
            volume: 0.45,
            backend_name,
            worker: Some(worker),
        }
    }

    pub fn play_sfx(&self, kind: SfxKind) {
        if self.muted {
            return;
        }
        match self.tx.try_send(AudioMsg::Sfx(kind)) {
            Ok(()) | Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
        }
    }

    pub fn update_ambient(&self, flow: f32, season: Season, paused: bool) {
        let _ = self.tx.try_send(AudioMsg::AmbientState {
            flow,
            season,
            paused,
        });
    }

    pub fn sync_settings(&self) {
        let _ = self.tx.try_send(AudioMsg::SetMuted(self.muted));
        let _ = self.tx.try_send(AudioMsg::SetVolume(self.volume));
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.tx.try_send(AudioMsg::Shutdown);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

struct AudioSink {
    child: Option<Child>,
    backend: &'static str,
}

impl AudioSink {
    fn spawn() -> Self {
        // Intentar PipeWire primero, luego ALSA aplay; si fallan, modo silencioso sin panic.
        if let Ok(child) = Command::new("pw-cat")
            .args([
                "-p",
                "--raw",
                "--rate",
                "24000",
                "--channels",
                "2",
                "--format",
                "s16",
                "--latency",
                "60ms",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            return Self {
                child: Some(child),
                backend: "PipeWire",
            };
        }

        if let Ok(child) = Command::new("aplay")
            .args(["-q", "-t", "raw", "-f", "S16_LE", "-r", "24000", "-c", "2", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            return Self {
                child: Some(child),
                backend: "ALSA",
            };
        }

        Self {
            child: None,
            backend: "Silencio",
        }
    }

    fn backend_name(&self) -> &'static str {
        self.backend
    }

    fn has_process(&self) -> bool {
        self.child.is_some()
    }

    fn write_pcm(&mut self, samples: &[i16]) -> bool {
        let Some(child) = self.child.as_mut() else {
            return false;
        };
        let Some(stdin) = child.stdin.as_mut() else {
            return false;
        };
        let bytes: &[u8] = unsafe {
            std::slice::from_raw_parts(samples.as_ptr() as *const u8, samples.len() * 2)
        };
        stdin.write_all(bytes).is_ok()
    }

    fn shutdown(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

struct Voice {
    phase: f32,
    freq: f32,
    freq_end: f32,
    amp: f32,
    decay: f32,
    pan: f32,
    warmth: f32,
}

struct PentatonicSynth {
    voices: Vec<Voice>,
    muted: bool,
    volume: f32,
    flow: f32,
    season: Season,
    paused: bool,
    ambient_cooldown: f32,
    rng_state: u32,
    drone_phase: f32,
}

impl PentatonicSynth {
    fn new() -> Self {
        Self {
            voices: Vec::with_capacity(16),
            muted: false,
            volume: 0.45,
            flow: 1.0,
            season: Season::Spring,
            paused: false,
            ambient_cooldown: 0.6,
            rng_state: 0x1357_9BDF,
            drone_phase: 0.0,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 17;
        self.rng_state ^= self.rng_state << 5;
        self.rng_state as f32 / u32::MAX as f32
    }

    fn set_ambient(&mut self, flow: f32, season: Season, paused: bool) {
        self.flow = flow;
        self.season = season;
        self.paused = paused;
    }

    fn trigger_sfx(&mut self, kind: SfxKind) {
        if self.voices.len() >= 14 {
            self.voices.remove(0);
        }
        match kind {
            SfxKind::BuildHypha => {
                self.voices.push(Voice {
                    phase: 0.0,
                    freq: 330.0,
                    freq_end: 440.0,
                    amp: 0.24,
                    decay: 7.5,
                    pan: 0.0,
                    warmth: 0.25,
                });
            }
            SfxKind::EvolveOrgan => {
                self.voices.push(Voice {
                    phase: 0.0,
                    freq: 293.66,
                    freq_end: 440.0,
                    amp: 0.26,
                    decay: 4.5,
                    pan: -0.2,
                    warmth: 0.35,
                });
                self.voices.push(Voice {
                    phase: 0.0,
                    freq: 587.33,
                    freq_end: 587.33,
                    amp: 0.16,
                    decay: 3.8,
                    pan: 0.2,
                    warmth: 0.2,
                });
            }
            SfxKind::Prune => {
                self.voices.push(Voice {
                    phase: 0.0,
                    freq: 392.0,
                    freq_end: 196.0,
                    amp: 0.22,
                    decay: 10.0,
                    pan: 0.0,
                    warmth: 0.15,
                });
            }
            SfxKind::SeasonChange => {
                for (i, f) in [293.66_f32, 349.23, 440.0].into_iter().enumerate() {
                    self.voices.push(Voice {
                        phase: 0.0,
                        freq: f,
                        freq_end: f,
                        amp: 0.14,
                        decay: 1.8,
                        pan: (i as f32 - 1.0) * 0.35,
                        warmth: 0.25,
                    });
                }
            }
            SfxKind::Milestone => {
                for (i, f) in [392.0_f32, 523.25, 659.25].into_iter().enumerate() {
                    self.voices.push(Voice {
                        phase: 0.0,
                        freq: f,
                        freq_end: f * 1.005,
                        amp: 0.18,
                        decay: 2.2,
                        pan: (i as f32 - 1.0) * 0.4,
                        warmth: 0.3,
                    });
                }
            }
            SfxKind::PestAlert => {
                self.voices.push(Voice {
                    phase: 0.0,
                    freq: 220.0,
                    freq_end: 174.61,
                    amp: 0.22,
                    decay: 5.5,
                    pan: 0.0,
                    warmth: 0.45,
                });
            }
        }
    }

    fn render_chunk(&mut self, out: &mut [i16]) {
        if self.muted || self.volume <= 0.005 {
            out.fill(0);
            return;
        }

        let dt = 1.0 / SAMPLE_RATE as f32;
        let chunk_secs = CHUNK_FRAMES as f32 * dt;

        // Nota pentatonica ambiental reactiva al caudal
        if !self.paused {
            self.ambient_cooldown -= chunk_secs;
            if self.ambient_cooldown <= 0.0 {
                // Escala Re menor pentatonica: D, F, G, A, C, D5, F5
                const SCALE: [f32; 7] = [293.66, 349.23, 392.0, 440.0, 523.25, 587.33, 698.46];
                let idx = (self.next_rand() * SCALE.len() as f32) as usize % SCALE.len();
                let pitch_shift = match self.season {
                    Season::Spring => 1.0,
                    Season::Summer => 1.06,
                    Season::Autumn => 0.94,
                    Season::Winter => 0.84,
                };
                let f = SCALE[idx] * pitch_shift;
                let pan = self.next_rand() * 1.2 - 0.6;
                let activity = (self.flow / 20.0).clamp(0.15, 1.0);
                if self.voices.len() < 12 {
                    self.voices.push(Voice {
                        phase: 0.0,
                        freq: f,
                        freq_end: f,
                        amp: 0.055 + 0.055 * activity,
                        decay: 1.45,
                        pan,
                        warmth: 0.22 * activity,
                    });
                }
                let base_wait = 1.65 - 1.05 * activity;
                self.ambient_cooldown = (base_wait + self.next_rand() * 0.7).max(0.45);
            }
        }

        let drone_freq = match self.season {
            Season::Winter => 65.41,
            _ => 73.42, // D2 suave
        };
        let drone_amp = if self.paused { 0.012 } else { 0.028 };

        for frame in 0..CHUNK_FRAMES {
            self.drone_phase =
                (self.drone_phase + drone_freq * dt) % 1.0;
            let drone = (self.drone_phase * std::f32::consts::TAU).sin() * drone_amp;

            let mut left = drone;
            let mut right = drone;

            for v in &mut self.voices {
                v.phase = (v.phase + v.freq * dt) % 1.0;
                let t_sin = (v.phase * std::f32::consts::TAU).sin();
                let harm = (v.phase * std::f32::consts::TAU * 2.0).sin() * v.warmth;
                let sample = (t_sin + harm) * v.amp;
                let lg = (1.0 - v.pan).clamp(0.2, 1.0);
                let rg = (1.0 + v.pan).clamp(0.2, 1.0);
                left += sample * lg;
                right += sample * rg;

                v.amp *= (-v.decay * dt).exp();
                v.freq += (v.freq_end - v.freq) * (4.0 * dt);
            }

            self.voices.retain(|v| v.amp > 0.002);

            let l = (left * self.volume).tanh();
            let r = (right * self.volume).tanh();
            out[frame * 2] = (l * i16::MAX as f32) as i16;
            out[frame * 2 + 1] = (r * i16::MAX as f32) as i16;
        }
    }
}

pub fn audio_control_system(
    keys: Res<ButtonInput<KeyCode>>,
    network: Res<crate::network::MycelialNetwork>,
    season: Res<SeasonState>,
    interaction: Res<crate::input::InteractionState>,
    mut audio: ResMut<AudioEngine>,
    mut toast: ResMut<crate::balance::BalanceToast>,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        audio.muted = !audio.muted;
        audio.sync_settings();
        toast.push(
            if audio.muted {
                "Audio silenciado [M]".to_string()
            } else {
                format!("Audio activo ({}) [M]", audio.backend_name)
            },
            false,
        );
    }

    let flow: f32 = network
        .edges
        .iter()
        .filter(|e| !e.hibernated)
        .map(|e| e.flow.abs())
        .sum();
    audio.update_ambient(flow, season.current, interaction.paused);
}
