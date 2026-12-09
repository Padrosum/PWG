//! Pbattle sesi: kodda bestelenmiş arka plan müziği ve çalıcısı.
//!
//! Beste ve sentez (`compose`) saf Rust'tır ve ses aygıtı gerektirmez. Çalma
//! `playback` özelliğiyle rodio üzerinden yapılır; aygıt açılamazsa oyun
//! sessiz devam eder.

pub mod compose;

pub use compose::{SAMPLE_RATE, loop_secs, render};

#[cfg(feature = "playback")]
mod player {
    use std::num::NonZero;
    use std::sync::mpsc::{Receiver, TryRecvError, channel};
    use std::time::Duration;

    use rodio::buffer::SamplesBuffer;
    use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};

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
    }
}

#[cfg(feature = "playback")]
pub use player::{DEFAULT_VOLUME, Music};
