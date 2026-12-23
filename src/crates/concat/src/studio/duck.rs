// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 AWE

//! AWE Cut: Audio › Lower under voices. The selected song's volume keyed
//! down wherever another clip of the sequence is heard speaking, in one
//! step to undo; see `concat_footage::duck`.
//!
//! What each file says is heard in the background, from the footage
//! store when it was heard before (the transcript hears the same), and
//! the keys are worked out against the edit as it is when that is done.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use concat_doc::model::ItemId;
use concat_footage::duck::{self, Ducking, Source};
use concat_footage::sound::Sound;
use concat_footage::transcript;

use super::*;

/// What the voices' files were heard to hold, by source.
pub(crate) struct Heard {
    /// The song.
    music: ItemId,
    sounds: HashMap<Source, Sound>,
}

impl Studio {
    /// Lower under voices, on the sole selected clip.
    pub(crate) fn duck_music(&mut self) {
        if self.duck_busy {
            return;
        }
        let Some(music) = self
            .sole_selection()
            .and_then(|id| doc_view::parse::<ItemId>(&id))
        else {
            return;
        };
        let doc = self.committed();
        let Some(sequence) = doc_view::showing(doc) else {
            return;
        };
        let mut files: Vec<(Source, String)> = transcript::clips(doc, sequence)
            .into_iter()
            .filter(|(id, _)| *id != music)
            .filter_map(|(_, source)| Some((source, doc.media.get(source.0)?.path.clone())))
            .filter(|(_, path)| !path.is_empty())
            .collect();
        files.sort();
        files.dedup();
        if files.is_empty() {
            self.notify(&crate::i18n::t("duck.noVoices"), false);
            return;
        }
        self.duck_busy = true;
        let dirs = self.host.dirs.clone();
        crate::host::spawn_long_in_project(
            move || {
                let cancel = AtomicBool::new(false);
                let mut sounds = HashMap::new();
                for (source, path) in files {
                    match Sound::of(&dirs, Path::new(&path), source.1, &cancel, &mut |_| {}) {
                        Ok(sound) => {
                            sounds.insert(source, sound);
                        }
                        Err(error) => {
                            log::warn!("duck: {path} was not heard: {error:?}");
                        }
                    }
                }
                Heard { music, sounds }
            },
            |studio, _, _, heard: Heard| studio.duck_landed(heard),
        );
    }

    /// The voices heard: the keys put on the song, as the edit is now.
    fn duck_landed(&mut self, heard: Heard) {
        self.duck_busy = false;
        let doc = self.committed();
        let (Some(sequence), Some(music)) = (doc_view::showing(doc), doc.items.get(heard.music))
        else {
            return;
        };
        let voices = duck::voices(doc, sequence, heard.music, |source| {
            heard.sounds.get(&source)
        });
        let keys = duck::keys(music, &voices, &Ducking::default());
        let Some(command) = duck::command(heard.music, &keys) else {
            self.notify(&crate::i18n::t("duck.noSpeech"), false);
            return;
        };
        self.flush_commit();
        self.apply(command);
        self.notify(&crate::i18n::t("duck.done"), false);
    }
}
