// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 AWE

//! AWE Cut: music let down under the voices.
//!
//! Where somebody speaks on the timeline is known from what the voice
//! detector heard in each clip's file (`Sound::speech`). Under each of
//! those stretches the music clip's volume is keyed down, a little before
//! the first word and back up a little after the last, and kept down over
//! a pause too short to come up for. The keys are ordinary volume keys, in
//! one step to undo, so they can be moved by hand after.

use concat_doc::TICKS_PER_SECOND;
use concat_doc::Tick;
use concat_doc::commands::{Command, KeyProperty, plays};
use concat_doc::model::{Ease, Item, ItemId, MediaId, Model, SequenceId};

use crate::sound::Sound;
use crate::transcript::clips;

/// A stretch of the timeline.
type Span = (Tick, Tick);

/// How the music is let down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ducking {
    /// How far under its own level, in decibels; below zero.
    pub under: f64,
    /// Seconds it takes to go down, ending as the voice starts.
    pub fall: f64,
    /// Seconds it takes to come back, starting as the voice ends.
    pub rise: f64,
    /// A pause between voices shorter than this, in seconds, keeps it
    /// down.
    pub bridge: f64,
}

impl Default for Ducking {
    fn default() -> Ducking {
        Ducking {
            under: -12.0,
            fall: 0.25,
            rise: 0.6,
            bridge: 1.2,
        }
    }
}

/// Which sound of which file: a file and its audio stream.
pub type Source = (MediaId, Option<u32>);

/// Where a voice is heard on `sequence`, in order and apart: the speech of
/// every clip that plays sound but `music` and the clips of its file, the
/// muted and the silent left out. `sound` is what is known of a file's
/// sound; a file it knows nothing of is taken for silent.
pub fn voices<'a>(
    model: &Model,
    sequence: SequenceId,
    music: ItemId,
    sound: impl Fn(Source) -> Option<&'a Sound>,
) -> Vec<Span> {
    let music_file = model
        .items
        .get(music)
        .and_then(|item| crate::edits::cut_of(item))
        .map(|cut| cut.media);
    let mut found = Vec::new();
    for (id, source) in clips(model, sequence) {
        if id == music || Some(source.0) == music_file {
            continue;
        }
        let Some(item) = model.items.get(id) else {
            continue;
        };
        let silent =
            item.sound.muted || (!item.sound.volume.is_keyed() && item.sound.volume.value <= 0.0);
        if silent {
            continue;
        }
        let Some(heard) = sound(source) else { continue };
        for (from, to) in &heard.speech {
            let (Some(from), Some(to)) = (
                Tick::from_display_seconds(*from),
                Tick::from_display_seconds(*to),
            ) else {
                continue;
            };
            if let Some(span) = plays(item, from, to) {
                found.push(span);
            }
        }
    }
    joined(found, 0)
}

/// The volume keys that let `music` down under `voices`: where on its
/// content time and the gain there. Empty when no voice falls on it.
pub fn keys(music: &Item, voices: &[Span], ducking: &Ducking) -> Vec<(Tick, f64)> {
    let Some(end) = music.end() else {
        return Vec::new();
    };
    let ticks = |seconds: f64| (seconds.max(0.0) * TICKS_PER_SECOND as f64).round() as i64;
    let (fall, rise) = (ticks(ducking.fall), ticks(ducking.rise));
    // A pause the music could not come up and go down again in is bridged
    // too, so no two ramps meet.
    let bridge = ticks(ducking.bridge).max(fall + rise);
    let spans: Vec<Span> = voices
        .iter()
        .map(|(from, to)| ((*from).max(music.start), (*to).min(end)))
        .filter(|(from, to)| from < to)
        .collect();
    let spans = joined(spans, bridge);
    let level = music.sound.volume.value.max(0.0);
    let low = level * 10f64.powf(ducking.under.min(0.0) / 20.0);

    let (start, end) = (music.start.get(), end.get());
    let mut timed: Vec<(i64, f64)> = Vec::new();
    for (from, to) in spans {
        let (from, to) = (from.get(), to.get());
        if from - fall > start {
            timed.push((from - fall, level));
            timed.push((from, low));
        } else {
            timed.push((start, low));
        }
        if to + rise < end {
            timed.push((to, low));
            timed.push((to + rise, level));
        } else {
            timed.push((end, low));
        }
    }
    timed.dedup_by_key(|(at, _)| *at);
    let offset = music.offset.get();
    timed
        .into_iter()
        .map(|(at, gain)| (Tick::new(offset + at - start), gain))
        .collect()
}

/// The edit: `music`'s volume keys taken off and `keys` put on, as one
/// step. `None` when there are no keys to put.
pub fn command(music: ItemId, keys: &[(Tick, f64)]) -> Option<Command> {
    if keys.is_empty() {
        return None;
    }
    let mut commands = vec![Command::ClearClipKeys {
        item: music,
        property: KeyProperty::Volume,
    }];
    commands.extend(keys.iter().map(|(at, value)| Command::SetClipKey {
        item: music,
        property: KeyProperty::Volume,
        at: *at,
        value: *value,
        ease: Ease::LINEAR,
    }));
    Some(Command::Batch { commands })
}

/// Stretches in order, those closer than `gap` ticks made one.
fn joined(mut spans: Vec<Span>, gap: i64) -> Vec<Span> {
    spans.retain(|(from, to)| from < to);
    spans.sort();
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    for (from, to) in spans {
        match out.last_mut() {
            Some(last) if from.get() - last.1.get() < gap.max(1) => last.1 = last.1.max(to),
            _ => out.push((from, to)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_doc::model::{Content, LaneId, MediaCut};
    use concat_doc::{RawId, TickLen, TypedId};

    fn id<I: TypedId>(n: u64) -> I {
        I::from_raw(RawId::from_bits(n).unwrap())
    }

    fn at(seconds: f64) -> Tick {
        Tick::from_display_seconds(seconds).unwrap()
    }

    fn song(start: f64, len: f64, offset: f64, volume: f64) -> Item {
        let mut item = Item::new(
            id::<LaneId>(1),
            at(start),
            TickLen::new(at(len).get()).unwrap(),
            Content::Media(MediaCut::whole(id::<MediaId>(1))),
        );
        item.offset = at(offset);
        item.sound.volume.value = volume;
        item
    }

    fn seconds(keys: &[(Tick, f64)]) -> Vec<(f64, f64)> {
        keys.iter()
            .map(|(at, gain)| {
                (
                    (at.display_seconds() * 100.0).round() / 100.0,
                    (gain * 1000.0).round() / 1000.0,
                )
            })
            .collect()
    }

    #[test]
    fn the_music_goes_down_before_a_voice_and_comes_back_after() {
        let music = song(0.0, 20.0, 0.0, 1.0);
        let keys = keys(&music, &[(at(5.0), at(8.0))], &Ducking::default());
        assert_eq!(
            seconds(&keys),
            [(4.75, 1.0), (5.0, 0.251), (8.0, 0.251), (8.6, 1.0)]
        );
    }

    #[test]
    fn a_short_pause_keeps_it_down_and_a_long_one_does_not() {
        let music = song(0.0, 30.0, 0.0, 0.5);
        let voices = [(at(2.0), at(4.0)), (at(4.8), at(6.0)), (at(12.0), at(13.0))];
        let keys = keys(&music, &voices, &Ducking::default());
        assert_eq!(
            seconds(&keys),
            [
                (1.75, 0.5),
                (2.0, 0.126),
                (6.0, 0.126),
                (6.6, 0.5),
                (11.75, 0.5),
                (12.0, 0.126),
                (13.0, 0.126),
                (13.6, 0.5),
            ]
        );
    }

    #[test]
    fn keys_are_on_the_music_s_own_time_and_inside_it() {
        // The song starts at 10 s on the timeline, 3 s into itself.
        let music = song(10.0, 10.0, 3.0, 1.0);
        // A voice from before the song starts to after it ends.
        let keys = keys(&music, &[(at(8.0), at(25.0))], &Ducking::default());
        assert_eq!(seconds(&keys), [(3.0, 0.251), (13.0, 0.251)]);
        // A voice off the song altogether.
        assert!(super::keys(&music, &[(at(30.0), at(31.0))], &Ducking::default()).is_empty());
    }

    #[test]
    fn the_edit_takes_the_old_keys_off_first() {
        let id = id::<ItemId>(7);
        assert_eq!(command(id, &[]), None);
        let Some(Command::Batch { commands }) = command(id, &[(at(1.0), 0.5)]) else {
            panic!("a batch");
        };
        assert!(matches!(commands[0], Command::ClearClipKeys { .. }));
        assert!(matches!(
            commands[1],
            Command::SetClipKey { value, .. } if value == 0.5
        ));
    }

    /// A talk and a song on one timeline, both from the start: the talk's
    /// speech is where the voices are, the song's own is not.
    #[test]
    fn the_voices_are_the_other_clips_speech_on_the_timeline() {
        use concat_doc::commands::made;
        use concat_doc::model::{Media, MediaKind, Size};
        use concat_doc::{Document, TICKS_PER_SECOND};

        fn run<I: TypedId>(doc: &mut Document<Model>, command: Command) -> I {
            let (after, applied) = made(doc, &command).unwrap();
            *doc = after;
            applied.created.unwrap().typed().unwrap()
        }
        fn file(doc: &mut Document<Model>, name: &str, kind: MediaKind) -> MediaId {
            run(
                doc,
                Command::AddMedia {
                    media: Media {
                        path: name.into(),
                        name: name.into(),
                        kind,
                        length: TickLen::new(20 * TICKS_PER_SECOND),
                        size: Size::new(1920, 1080),
                        has_sound: true,
                        ..Media::default()
                    },
                },
            )
        }
        fn heard(speech: Vec<(f64, f64)>) -> Sound {
            Sound {
                seconds: 20.0,
                levels: Vec::new(),
                speech,
            }
        }

        let mut doc = Document::new();
        let sequence: SequenceId = run(&mut doc, Command::AddTimeline);
        let talk = file(&mut doc, "talk.mp4", MediaKind::Video);
        let music = file(&mut doc, "song.mp3", MediaKind::Audio);
        let _: ItemId = run(
            &mut doc,
            Command::AddClipAtFirstFree {
                media: talk,
                start: Tick::ZERO,
            },
        );
        let song: ItemId = run(
            &mut doc,
            Command::AddClipAtFirstFree {
                media: music,
                start: Tick::ZERO,
            },
        );
        let (said, sung) = (
            heard(vec![(2.0, 4.0), (6.0, 7.0)]),
            heard(vec![(0.0, 20.0)]),
        );
        let voices = voices(doc.tables(), sequence, song, |source| {
            if source.0 == talk {
                Some(&said)
            } else if source.0 == music {
                Some(&sung)
            } else {
                None
            }
        });
        let seconds: Vec<(f64, f64)> = voices
            .iter()
            .map(|(from, to)| (from.display_seconds(), to.display_seconds()))
            .collect();
        assert_eq!(seconds, [(2.0, 4.0), (6.0, 7.0)]);
    }
}

/// The voice detector on a real recording, through to the keys: what the
/// unit tests stand in for. Ignored: it wants the app's folders (for the
/// voice detector's model) and a file named in AWE_DUCK_VOICE.
///
///   AWE_DUCK_VOICE=talk.wav cargo test -p concat-footage -- --ignored real_voice
#[cfg(test)]
mod real_voice {
    use super::*;
    use concat_doc::model::{Content, LaneId, MediaCut};
    use concat_doc::{RawId, TickLen, TypedId};

    #[test]
    #[ignore = "needs AWE_DUCK_VOICE"]
    fn keys_from_a_real_voice() {
        let Ok(path) = std::env::var("AWE_DUCK_VOICE") else {
            return;
        };
        let dirs = concat_host::AppDirs::locate().expect("the app's folders");
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let sound = Sound::of(
            &dirs,
            std::path::Path::new(&path),
            None,
            &cancel,
            &mut |_| {},
        )
        .expect("the file heard");
        eprintln!("speech: {:?}", sound.speech);
        // The voice two seconds into the timeline, the song from zero.
        let shift = |s: f64| Tick::from_display_seconds(s + 2.0).unwrap();
        let voices: Vec<Span> = sound
            .speech
            .iter()
            .map(|(a, b)| (shift(*a), shift(*b)))
            .collect();
        let id = |n| RawId::from_bits(n).unwrap();
        let song = Item::new(
            LaneId::from_raw(id(1)),
            Tick::ZERO,
            TickLen::new(25 * TICKS_PER_SECOND).unwrap(),
            Content::Media(MediaCut::whole(MediaId::from_raw(id(2)))),
        );
        for (at, gain) in keys(&song, &voices, &Ducking::default()) {
            eprintln!("{:6.2} s  {:.3}", at.display_seconds(), gain);
        }
    }
}
