//! The last track played in YouTube Music, stored locally.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct LastMusicTrack {
    video_id: String,
    pub title: String,
    pub artist: String,
}

impl LastMusicTrack {
    fn from_playing(track: &web::Track) -> Option<Self> {
        if !track.playing || !core::is_video_id(&track.video_id) || track.title.trim().is_empty() {
            return None;
        }
        Some(Self {
            video_id: track.video_id.clone(),
            title: track.title.trim().chars().take(200).collect(),
            artist: track.artist.trim().chars().take(120).collect(),
        })
    }

    fn url(&self) -> String {
        format!("https://music.youtube.com/watch?v={}", self.video_id)
    }
}

impl AppDelegate {
    pub(crate) fn last_music_track(&self) -> &RefCell<Option<LastMusicTrack>> {
        self.ivars().media.last_music_track.get_or_init(|| {
            let saved = settings::load_json::<LastMusicTrack>("LastMusicTrack")
                .ok()
                .flatten()
                .filter(|track| {
                    core::is_video_id(&track.video_id) && !track.title.trim().is_empty()
                });
            RefCell::new(saved)
        })
    }

    pub(crate) fn remember_music_track(&self, track: &web::Track) {
        let Some(candidate) = LastMusicTrack::from_playing(track) else {
            return;
        };
        let mut last = self.last_music_track().borrow_mut();
        if last.as_ref() == Some(&candidate) {
            return;
        }
        settings::save_json("LastMusicTrack", &candidate);
        *last = Some(candidate);
    }

    pub(crate) fn continue_listening(&self) {
        let last = self.last_music_track().borrow();
        let Some(track) = last.as_ref() else {
            return;
        };
        let already_loaded = {
            let current = self.ivars().media.track.borrow();
            !current.title.is_empty() && current.video_id == track.video_id
        };
        let url = track.url();
        let pending_id = track.video_id.clone();
        drop(last);
        if already_loaded {
            self.show_music_from_menu_bar();
            return;
        }
        *self.ivars().media.pending_music_play.borrow_mut() = Some(pending_id);
        let app = NSApplication::sharedApplication(self.mtm());
        app.unhide(None);
        self.open_link(&url);
        app.activate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_only_playing_tracks_with_a_valid_video_id() {
        let mut track = web::Track {
            title: " Song ".into(),
            artist: " Artist ".into(),
            video_id: "abcDe1234-_".into(),
            ..web::Track::default()
        };
        assert!(LastMusicTrack::from_playing(&track).is_none());
        track.playing = true;
        let saved = LastMusicTrack::from_playing(&track).unwrap();
        assert_eq!(saved.title, "Song");
        assert_eq!(saved.artist, "Artist");
        assert_eq!(saved.url(), "https://music.youtube.com/watch?v=abcDe1234-_");
        for id in ["", "abc", "abcDe1234&="] {
            track.video_id = id.into();
            assert!(LastMusicTrack::from_playing(&track).is_none());
        }
    }
}
