//! Фоновая музыка: главное меню и игровой экран.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rodio::{Decoder, OutputStream, Sink, Source};
use tracing::warn;

/// Менеджер фоновой музыки.
pub struct MusicManager {
    #[allow(dead_code)]
    stream: OutputStream,
    sink: Arc<Mutex<Sink>>,
    current_track: Option<String>,
    menu_track: PathBuf,
    game_track: PathBuf,
}

impl MusicManager {
    /// Создаёт новый менеджер музыки.
    pub fn new(music_dir: impl Into<PathBuf>) -> anyhow::Result<Self> {
        let music_dir = music_dir.into();
        let menu_track = music_dir.join("phoenix-ascension_94954.mp3");
        let game_track = music_dir.join("echoes-of-ancient-realms_94978.mp3");

        let (stream, stream_handle) = OutputStream::try_default()?;
        let sink = Sink::try_new(&stream_handle)?;
        sink.set_volume(0.3); // Громкость 30%

        Ok(Self {
            stream,
            sink: Arc::new(Mutex::new(sink)),
            current_track: None,
            menu_track,
            game_track,
        })
    }

    /// Играет музыку главного меню (зацикленно).
    pub fn play_menu_music(&mut self) {
        let menu_track = self.menu_track.clone();
        self.play_track(&menu_track, "menu");
    }

    /// Играет музыку игрового экрана (зацикленно).
    pub fn play_game_music(&mut self) {
        let game_track = self.game_track.clone();
        self.play_track(&game_track, "game");
    }

    /// Останавливает музыку.
    pub fn stop(&mut self) {
        if let Ok(sink) = self.sink.lock() {
            sink.stop();
        }
        self.current_track = None;
    }

    /// Устанавливает громкость (0.0..1.0).
    pub fn set_volume(&self, volume: f32) {
        if let Ok(sink) = self.sink.lock() {
            sink.set_volume(volume.clamp(0.0, 1.0));
        }
    }

    fn play_track(&mut self, path: &PathBuf, track_name: &str) {
        // Если уже играет этот трек — ничего не делаем
        if self.current_track.as_deref() == Some(track_name) {
            return;
        }

        // Останавливаем текущий
        if let Ok(sink) = self.sink.lock() {
            sink.stop();
        }
        self.current_track = None;

        // Загружаем файл
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e) => {
                warn!("Не удалось открыть музыку {:?}: {}", path, e);
                return;
            }
        };

        let source = match Decoder::new(file) {
            Ok(d) => d,
            Err(e) => {
                warn!("Не удалось декодировать музыку {:?}: {}", path, e);
                return;
            }
        };

        if let Ok(sink) = self.sink.lock() {
            sink.append(source.repeat_infinite());
            self.current_track = Some(track_name.to_string());
        }
    }
}