//! Pbattle sesi: kodda bestelenmiş arka plan müziği, ses efektleri ve çalıcısı.
//!
//! Beste ve sentez (`compose`) saf Rust'tır ve ses aygıtı gerektirmez. Çalma
//! `playback` özelliğiyle rodio üzerinden yapılır; aygıt açılamazsa oyun
//! sessiz devam eder.

pub mod compose;
pub mod sfx;

pub use compose::{SAMPLE_RATE, loop_secs, render};
pub use sfx::Cue;

#[cfg(feature = "playback")]
mod player {
    use std::num::NonZero;
    use std::sync::mpsc::{Receiver, TryRecvError, channel};
    use std::time::Duration;

    use rodio::buffer::SamplesBuffer;
    use rodio::mixer::Mixer;
    use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};

    use crate::sfx::Cue;

    /// Varsayılan efekt ses düzeyi (0-1).
    pub const DEFAULT_SFX_VOLUME: f32 = 0.6;

    /// Varsayılan müzik ses düzeyi (0-1).
    pub const DEFAULT_VOLUME: f32 = 0.35;

    /// Arka plan müziği. Sentez ayrı iş parçacığında yapılır; `poll` hazır
    /// olunca çalmaya başlatır. Ses aygıtı ana iş parçacığında tutulur.
    pub struct Music {
        _sink: MixerDeviceSink,
        player: Player,
        pending: Option<Receiver<Vec<f32>>>,
        enabled: bool,
    }

    impl Music {
        /// Ses aygıtını açar ve sentezi başlatır. Aygıt yoksa `None`.
        pub fn start(enabled: bool) -> Option<Self> {
            let mut sink = match DeviceSinkBuilder::open_default_sink() {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("ses aygıtı açılamadı, müzik kapalı: {e}");
                    return None;
                }
            };
            sink.log_on_drop(false);
            let player = Player::connect_new(sink.mixer());
            player.set_volume(DEFAULT_VOLUME);
            if !enabled {
                player.pause();
            }
            let (tx, rx) = channel();
            std::thread::Builder::new()
                .name("pbattle-muzik".into())
                .spawn(move || {
                    let _ = tx.send(crate::render());
                })
                .ok()?;
            Some(Self {
                _sink: sink,
                player,
                pending: Some(rx),
                enabled,
            })
        }

        /// Her karede çağrılır; sentez bittiyse döngüyü kuyruğa koyar.
        pub fn poll(&mut self) {
            let Some(rx) = &self.pending else { return };
            match rx.try_recv() {
                Ok(samples) => {
                    let buf = SamplesBuffer::new(
                        NonZero::new(2).unwrap(),
                        NonZero::new(crate::SAMPLE_RATE).unwrap(),
                        samples,
                    );
                    self.player
                        .append(buf.repeat_infinite().fade_in(Duration::from_secs(3)));
                    self.pending = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.pending = None,
            }
        }

        pub fn enabled(&self) -> bool {
            self.enabled
        }

        pub fn set_enabled(&mut self, on: bool) {
            self.enabled = on;
            if on {
                self.player.play();
            } else {
                self.player.pause();
            }
        }

        /// Ses düzeyi, 0-1.
        pub fn set_volume(&mut self, v: f32) {
            self.player.set_volume(v.clamp(0.0, 1.0));
        }

        pub fn toggle(&mut self) -> bool {
            self.set_enabled(!self.enabled);
            self.enabled
        }

        /// Aynı aygıta bağlı efekt çalıcısı.
        pub fn effects(&self) -> Sfx {
            Sfx::new(self._sink.mixer().clone())
        }
    }

    /// Ses efekti çalıcısı. Efektler ayrı iş parçacığında çizilir; hazır
    /// olmadan istenen efekt sessizce atlanır.
    pub struct Sfx {
        mixer: Mixer,
        pending: Option<Receiver<Vec<Vec<f32>>>>,
        bank: Vec<Vec<f32>>,
        last: Vec<Option<std::time::Instant>>,
        volume: f32,
        enabled: bool,
    }

    impl Sfx {
        fn new(mixer: Mixer) -> Self {
            let (tx, rx) = channel();
            let _ = std::thread::Builder::new()
                .name("pbattle-efekt".into())
                .spawn(move || {
                    let _ = tx.send(crate::sfx::render_all());
                });
            Self {
                mixer,
                pending: Some(rx),
                bank: Vec::new(),
                last: vec![None; Cue::ALL.len()],
                volume: DEFAULT_SFX_VOLUME,
                enabled: true,
            }
        }

        pub fn set_volume(&mut self, v: f32) {
            self.volume = v.clamp(0.0, 1.0);
        }

        pub fn set_enabled(&mut self, on: bool) {
            self.enabled = on;
        }

        /// Efekti çalar. `pan` -1 sol, +1 sağ; `gain` 0-1 uzaklık zayıflaması.
        pub fn play(&mut self, cue: Cue, pan: f32, gain: f32) {
            if let Some(rx) = &self.pending {
                match rx.try_recv() {
                    Ok(bank) => {
                        self.bank = bank;
                        self.pending = None;
                    }
                    Err(TryRecvError::Empty) => return,
                    Err(TryRecvError::Disconnected) => self.pending = None,
                }
            }
            let g = self.volume * gain.clamp(0.0, 1.0);
            if !self.enabled || g < 0.01 {
                return;
            }
            let i = cue.index();
            let Some(mono) = self.bank.get(i) else { return };
            let now = std::time::Instant::now();
            if let Some(t) = self.last[i]
                && now.duration_since(t).as_secs_f32() < cue.min_gap()
            {
                return;
            }
            self.last[i] = Some(now);
            let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            let (l, r) = (a.cos() * g, a.sin() * g);
            let mut stereo = Vec::with_capacity(mono.len() * 2);
            for &v in mono {
                stereo.push(v * l);
                stereo.push(v * r);
            }
            self.mixer.add(SamplesBuffer::new(
                NonZero::new(2).unwrap(),
                NonZero::new(crate::SAMPLE_RATE).unwrap(),
                stereo,
            ));
        }
    }
}

#[cfg(feature = "playback")]
pub use player::{DEFAULT_SFX_VOLUME, DEFAULT_VOLUME, Music, Sfx};
