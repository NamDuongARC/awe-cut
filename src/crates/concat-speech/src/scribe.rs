// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 AWE

//! Captions heard by ElevenLabs's Scribe, on AWE's cloud, paid in credit.
//!
//! A captions model like the ones on this machine, offered while someone
//! is signed in to studio.awe.vn ([`concat_host::cloud`]): it hears
//! Vietnamese as well as the rest, and times every word. The clip's window
//! is read in at 16 kHz mono as for every recogniser, sent as WAV in
//! pieces the cloud takes in one call, each cut where the sound is
//! quietest near its end so no word is split, and each piece's words are
//! laid end to end and into captions as every recogniser's are.

use std::sync::atomic::{AtomicBool, Ordering};

use concat_core::Halt;
use concat_host::AppDirs;
use concat_host::cloud;

use crate::JobStage;
use crate::transcribe::{ModelStatus, Segment, TranscribeRequest};
use crate::words::{Layout, Word, captions};

/// Scribe, as a captions model id.
pub const ID: &str = "scribe-cloud";

/// What the recognisers hear at.
const RATE: usize = 16_000;

/// The most one call sends: eight minutes, about fifteen megabytes as
/// 16-bit WAV, under the twenty-five the cloud takes in one body.
const PIECE_SECONDS: usize = 8 * 60;

/// How far back from a piece's end its cut is looked for.
const CUT_SEARCH_SECONDS: usize = 20;

/// Scribe's row in the captions models, while someone is signed in.
pub fn status() -> Option<ModelStatus> {
    cloud::signed_in().then(|| ModelStatus {
        id: ID.to_owned(),
        label: "Scribe (AWE)".to_owned(),
        blurb: "ElevenLabs's Scribe on AWE's cloud: Vietnamese and 90-odd other languages, every word timed. Paid in credit.".to_owned(),
        english_only: false,
        size_bytes: 0,
        downloaded: true,
    })
}

/// Hears `request`'s window on the cloud; see the module.
pub(crate) fn transcribe(
    dirs: &AppDirs,
    request: &TranscribeRequest,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(JobStage),
) -> Result<Vec<Segment>, Halt> {
    if request.window.is_nan() || request.window <= 0.0 {
        return Err("nothing to transcribe: the clip covers no time".into());
    }
    let signed_in = cloud::Cloud::signed_in(dirs).map_err(|error| error.to_string())?;
    progress(JobStage::Reading);
    let samples = crate::transcribe::read_16k(
        &request.path,
        request.source_start,
        Some(request.window),
        request.audio_stream,
    )?;
    if samples.is_empty() {
        return Err("nothing to transcribe: the clip has no audio".into());
    }
    let language = request
        .language
        .as_deref()
        .filter(|code| !code.is_empty() && *code != "auto");
    let nonce = cloud::nonce();
    let cuts = cuts(&samples, PIECE_SECONDS * RATE, CUT_SEARCH_SECONDS * RATE);
    let mut words = Vec::new();
    let mut charged = 0;
    let mut from = 0;
    for (index, &to) in cuts.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Halt::Cancelled);
        }
        progress(JobStage::Working {
            done: from as f32 / samples.len() as f32,
            next: to as f32 / samples.len() as f32,
        });
        let key = cloud::key(
            "stt",
            &[
                cloud::SCRIBE_MODEL,
                &request.path,
                &format!("{:.3}", request.source_start),
                &format!("{:.3}", request.window),
                language.unwrap_or("auto"),
                &index.to_string(),
            ],
            &nonce,
        );
        let wav = crate::tts::wav_bytes(&samples[from..to], RATE as u32);
        let (heard, price) = signed_in
            .scribe(&wav, language, &key)
            .map_err(|error| error.to_string())?;
        charged += price.unwrap_or(0);
        let offset = from as f64 / RATE as f64;
        words.extend(heard.into_iter().map(|word| Word {
            start: word.start + offset,
            end: word.end + offset,
            text: word.text,
            confidence: word.confidence,
            keyword: false,
        }));
        from = to;
    }
    log::info!(
        "transcribe: Scribe heard {} word(s) in {} piece(s), for {charged} đ",
        words.len(),
        cuts.len()
    );
    Ok(captions(&words, Layout::default()))
}

/// Where `samples` is cut into pieces of at most `most`: each piece's end,
/// the last at the end of the sound. Each cut is at the quietest
/// twentieth of a second in the last `search` samples before the most a
/// piece may hold, where a pause between words is likeliest.
fn cuts(samples: &[f32], most: usize, search: usize) -> Vec<usize> {
    const FRAME: usize = RATE / 20;
    let mut out = Vec::new();
    let mut from = 0;
    while samples.len() - from > most {
        let limit = from + most;
        let earliest = limit.saturating_sub(search).max(from + FRAME);
        let mut best = (f32::INFINITY, limit);
        let mut at = earliest;
        while at + FRAME <= limit {
            let loudness: f32 = samples[at..at + FRAME]
                .iter()
                .map(|sample| sample * sample)
                .sum();
            if loudness < best.0 {
                best = (loudness, at + FRAME / 2);
            }
            at += FRAME;
        }
        out.push(best.1);
        from = best.1;
    }
    out.push(samples.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_sound_is_one_piece() {
        assert_eq!(cuts(&[0.1; 1000], 2000, 500), [1000]);
        assert_eq!(cuts(&[0.1; 2000], 2000, 500), [2000]);
    }

    #[test]
    fn a_long_sound_is_cut_in_the_quiet_before_each_limit() {
        let frame = RATE / 20;
        let most = frame * 40;
        let mut samples = vec![0.5f32; most * 2 + frame * 3];
        // A pause a little before the first limit.
        let pause = most - frame * 5;
        samples[pause..pause + frame].fill(0.0);
        let cuts = cuts(&samples, most, frame * 10);
        assert_eq!(cuts.len(), 3);
        assert_eq!(cuts[0], pause + frame / 2);
        assert!(cuts.windows(2).all(|pair| pair[1] - pair[0] <= most));
        assert_eq!(*cuts.last().expect("the end"), samples.len());
    }

    #[test]
    fn scribe_is_offered_only_signed_in() {
        cloud::set_signed_in(false);
        assert!(status().is_none());
    }
}
