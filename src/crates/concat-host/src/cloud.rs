// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 AWE

//! AWE's cloud, studio.awe.vn: what a sign-in there buys with credit.
//!
//! The same account and wallet AWE Creative Studio uses. Signed in (see
//! [`crate::account`]), AWE Cut can read in ElevenLabs's voices - which
//! speak Vietnamese, as nothing on this machine does - and caption with
//! ElevenLabs's Scribe, each paid in credit from the wallet. Everything
//! that runs on this machine works the same signed in or not.
//!
//! The cloud's rules, which this follows:
//!
//! - **No provider's key is ever here.** The cloud holds ElevenLabs's key
//!   and passes each call on; AWE Cut sends only its sign-in.
//! - **The cloud prices.** [`PriceList`] is for showing an estimate; what
//!   a call costs is what the cloud says it cost (`X-Awe-Price-Vnd`).
//! - **Every call that costs carries an `Idempotency-Key`** ([`key`]): the
//!   same call sent twice - an answer lost on the way back, and the call
//!   sent again - is charged once. The cloud keeps no copy of what it was
//!   paid for, so it answers the second with 409 and no audio
//!   ([`CloudError::AlreadyDone`]); the key is the read's own, and a new
//!   read is a new key.
//! - **Too little credit is 402** ([`CloudError::NoCredit`]). The cloud
//!   has no page to top up on: as Creative Studio does, AWE Cut lists the
//!   cloud's packages ([`Cloud::packages`]), makes an order for the one
//!   chosen ([`Cloud::order`]) and opens its payment page, PayOS's.
//!
//! AWE Cut sends no `X-Awe-App`: that header is Creative Studio's
//! version, and the cloud would hold AWE Cut's own number against
//! Creative Studio's oldest allowed one. A 426 is still read
//! ([`CloudError::TooOld`]), should the cloud ever send one.
//!
//! Calls block: run them on a thread of their own, as the account's are.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine as _;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::AppDirs;
use crate::account::{Hub, Store, agent};
use crate::net::{Failure, Trust};

/// The model the voices read with: the one the cloud's price list opens,
/// and one that reads Vietnamese.
pub const SPEECH_MODEL: &str = "eleven_v3";

/// The model Scribe hears with.
pub const SCRIBE_MODEL: &str = "scribe_v1";

/// The rate the voices' sound comes back at: 16-bit PCM at 24 kHz, which
/// every ElevenLabs plan sends and which needs no decoder here.
pub const SPEECH_RATE: u32 = 24_000;
const SPEECH_FORMAT: &str = "pcm_24000";

/// The most characters the cloud reads in one call, when its price list
/// does not say.
pub const SPEECH_PIECE: usize = 5_000;

const CONNECT: Duration = Duration::from_secs(15);
/// A question answered at once: the wallet, the voices, the prices.
const QUICK: Duration = Duration::from_secs(30);
/// A read or a hearing, which the provider may take minutes over.
const LONG: Duration = Duration::from_secs(300);

/// The most of an answer read: five thousand characters read aloud come
/// back as about twenty megabytes of base64.
const MOST: u64 = 96 * 1024 * 1024;

/// Whether someone is signed in, as the window last heard: what the voice
/// and caption lists offer the cloud's models by. A read still asks the
/// system's store for the sign-in itself.
static SIGNED_IN: AtomicBool = AtomicBool::new(false);

/// The cloud's voices, as last asked; see [`remember_voices`].
static VOICES: Mutex<Vec<Voice>> = Mutex::new(Vec::new());

/// The price list, as last asked.
static PRICES: Mutex<Option<PriceList>> = Mutex::new(None);

/// The last call the person has to act on: signed out, out of credit, or
/// an app too old. See [`take_refusal`].
static REFUSAL: Mutex<Option<CloudError>> = Mutex::new(None);

/// Says whether someone is signed in: the account does, as it learns.
pub fn set_signed_in(signed_in: bool) {
    SIGNED_IN.store(signed_in, Ordering::Relaxed);
    if !signed_in && let Ok(mut voices) = VOICES.lock() {
        voices.clear();
    }
}

/// Whether someone is signed in, as last said.
pub fn signed_in() -> bool {
    SIGNED_IN.load(Ordering::Relaxed)
}

/// Keeps the cloud's voices for the voice list, which is read where
/// nothing may wait on the network.
pub fn remember_voices(voices: Vec<Voice>) {
    if let Ok(mut held) = VOICES.lock() {
        *held = voices;
    }
}

/// The cloud's voices, as last asked; none signed out.
pub fn voices() -> Vec<Voice> {
    if !signed_in() {
        return Vec::new();
    }
    VOICES.lock().map(|held| held.clone()).unwrap_or_default()
}

/// Keeps the price list for the estimates.
pub fn remember_prices(prices: PriceList) {
    if let Ok(mut held) = PRICES.lock() {
        *held = Some(prices);
    }
}

/// The price list, as last asked.
pub fn prices() -> Option<PriceList> {
    PRICES.lock().ok().and_then(|held| held.clone())
}

/// The last refusal the person has to act on, taken: a read or a hearing
/// that failed for one ends as a sentence, and this is how the window
/// learns which, to say it in the person's language and open the page that
/// mends it.
pub fn take_refusal() -> Option<CloudError> {
    REFUSAL.lock().ok().and_then(|mut held| held.take())
}

fn note(error: &CloudError) {
    if matches!(
        error,
        CloudError::SignedOut | CloudError::NoCredit { .. } | CloudError::TooOld { .. }
    ) && let Ok(mut held) = REFUSAL.lock()
    {
        *held = Some(error.clone());
    }
}

/// Why a call to the cloud did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudError {
    /// Nobody is signed in, or the sign-in has ended (401).
    SignedOut,
    /// The wallet holds too little (402): what the call needed and what
    /// there was, in đồng, where the cloud said.
    NoCredit {
        /// What the call needed.
        need_vnd: Option<i64>,
        /// What the wallet could spend.
        available_vnd: Option<i64>,
    },
    /// The cloud no longer serves this version (426), and where a newer
    /// one is.
    TooOld {
        /// The page a newer version is downloaded from.
        download: Option<String>,
    },
    /// This very call was done and paid for already, and its answer is
    /// not kept (409).
    AlreadyDone,
    /// Any other no: the status, the cloud's code for it, and its words,
    /// which are Vietnamese.
    Refused {
        /// The HTTP status.
        status: u16,
        /// The cloud's code for it, `VOICE_NOT_ALLOWED` and the like.
        code: String,
        /// What it said, for a person.
        message: String,
    },
    /// No answer came; why, for the log.
    Unreached(String),
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CloudError::SignedOut => out.write_str("not signed in to AWE's cloud"),
            CloudError::NoCredit {
                need_vnd,
                available_vnd,
            } => write!(
                out,
                "not enough credit (needs {} đ, has {} đ)",
                need_vnd.map_or("?".to_owned(), |vnd| vnd.to_string()),
                available_vnd.map_or("?".to_owned(), |vnd| vnd.to_string())
            ),
            CloudError::TooOld { .. } => out.write_str("AWE's cloud asks for a newer AWE Cut"),
            CloudError::AlreadyDone => out.write_str(
                "AWE's cloud did this already and was paid, but its answer was lost on the way",
            ),
            CloudError::Refused {
                status,
                code,
                message,
            } => write!(out, "AWE's cloud said no ({status} {code}): {message}"),
            CloudError::Unreached(why) => write!(out, "AWE's cloud did not answer: {why}"),
        }
    }
}

/// The wallet, in đồng; a credit is 1,000 đ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Wallet {
    /// All that is in it.
    pub balance_vnd: i64,
    /// What calls under way are holding.
    pub held_vnd: i64,
    /// What can be spent: the balance less what is held.
    pub available_vnd: i64,
}

impl Wallet {
    /// What can be spent, in credits.
    pub fn credits(&self) -> f64 {
        self.available_vnd as f64 / 1_000.0
    }
}

/// One of the cloud's voices: ElevenLabs's own, or one from its library
/// whose reader agreed to it. The cloud lists no other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    /// ElevenLabs's id for it, what a read is sent under.
    pub id: String,
    /// Its name, as ElevenLabs gives it.
    pub name: String,
    /// What ElevenLabs says of it - accent, gender, age, what it suits -
    /// in English, as it says it.
    pub about: Vec<String>,
    /// The voice the cloud reads in when none is chosen.
    pub default: bool,
}

/// A way to top the wallet up, as the cloud sells it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Package {
    /// What an order is made for.
    pub id: String,
    /// What it costs, in đồng.
    pub amount_vnd: i64,
    /// What it puts in the wallet, bonus included, in đồng.
    pub credit_vnd: i64,
    /// The cloud's own words for it: "100.000đ → 100 credit".
    pub label: String,
}

/// One line of the price list.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Price {
    /// `per_1k_chars`, `per_minute`, ...
    pub unit: String,
    /// đồng per unit.
    pub price_vnd: f64,
    /// What a call may ask for: `maxChars`, `maxSeconds`.
    #[serde(default)]
    pub limits: serde_json::Value,
}

/// What the cloud charges, by `<provider>:<model>`: for an estimate only.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PriceList {
    /// Which list, as the cloud numbers them.
    pub version: u32,
    /// Its lines.
    pub items: HashMap<String, Price>,
}

impl PriceList {
    fn item(&self, model: &str) -> Option<&Price> {
        self.items.get(&format!("elevenlabs:{model}"))
    }

    /// About what reading `chars` characters costs, in đồng.
    pub fn speech(&self, chars: usize) -> Option<i64> {
        let item = self.item(SPEECH_MODEL)?;
        (item.unit == "per_1k_chars").then(|| tens(chars as f64 * item.price_vnd / 1_000.0))
    }

    /// About what hearing `seconds` of sound costs, in đồng.
    pub fn scribe(&self, seconds: f64) -> Option<i64> {
        let item = self.item(SCRIBE_MODEL)?;
        (item.unit == "per_minute").then(|| tens(seconds.max(0.0) * item.price_vnd / 60.0))
    }

    /// The most characters one read may carry.
    pub fn speech_piece(&self) -> usize {
        self.item(SPEECH_MODEL)
            .and_then(|item| item.limits["maxChars"].as_u64())
            .map_or(SPEECH_PIECE, |most| most as usize)
            .clamp(100, SPEECH_PIECE * 8)
    }
}

/// `vnd` rounded up to ten đồng, as the cloud rounds its prices.
fn tens(vnd: f64) -> i64 {
    if !vnd.is_finite() || vnd <= 0.0 {
        return 0;
    }
    ((vnd / 10.0).ceil() * 10.0) as i64
}

/// The price list, from the cloud at `base`: public, so an estimate shows
/// before anyone signs in.
pub fn price_list(base: &str) -> Result<PriceList, CloudError> {
    let cloud = Cloud {
        base: base.trim_end_matches('/').to_owned(),
        token: String::new(),
    };
    let (body, _) = cloud.call("/v1/price-list", None, None, QUICK)?;
    serde_json::from_slice(&body).map_err(|error| {
        CloudError::Unreached(format!("the price list could not be read: {error}"))
    })
}

/// A sound read aloud.
#[derive(Clone, Debug)]
pub struct Spoken {
    /// Mono, at [`SPEECH_RATE`].
    pub samples: Vec<f32>,
    /// What the cloud charged, in đồng, where it said.
    pub price_vnd: Option<i64>,
}

/// One word Scribe heard, in seconds from the start of what it was sent.
#[derive(Clone, Debug, PartialEq)]
pub struct HeardWord {
    /// The word, with the punctuation after it.
    pub text: String,
    /// Where it starts.
    pub start: f64,
    /// Where it ends.
    pub end: f64,
    /// How sure it was, `0..=1`.
    pub confidence: f32,
}

/// The cloud, signed in.
#[derive(Clone)]
pub struct Cloud {
    base: String,
    token: String,
}

impl std::fmt::Debug for Cloud {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Cloud")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl Cloud {
    /// The cloud, with the sign-in this machine keeps, for a read or a
    /// hearing: signed out is noted for the window to say.
    pub fn signed_in(dirs: &AppDirs) -> Result<Cloud, CloudError> {
        Cloud::kept(dirs).ok_or_else(|| {
            let error = CloudError::SignedOut;
            note(&error);
            error
        })
    }

    /// The cloud, with the sign-in this machine keeps, if one is; for the
    /// account's own questions, whose answers are no read's.
    pub fn kept(dirs: &AppDirs) -> Option<Cloud> {
        let hub = Hub::new();
        let token = Store::system(dirs).load()?;
        hub.available().then(|| Cloud::at(hub.base(), &token))
    }

    /// The cloud at `base`, signed in with `token`.
    pub fn at(base: &str, token: &str) -> Cloud {
        Cloud {
            base: base.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
        }
    }

    /// Where the cloud is.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The wallet.
    pub fn wallet(&self) -> Result<Wallet, CloudError> {
        let (body, _) = self.call("/v1/wallet", None, None, QUICK)?;
        serde_json::from_slice(&body).map_err(|error| {
            CloudError::Unreached(format!("the wallet could not be read: {error}"))
        })
    }

    /// The voices a read may be sent under.
    pub fn voices(&self) -> Result<Vec<Voice>, CloudError> {
        #[derive(Deserialize)]
        struct Listed {
            voices: Vec<Raw>,
            #[serde(default)]
            awe_default_voice_id: Option<String>,
        }
        #[derive(Deserialize)]
        struct Raw {
            voice_id: String,
            #[serde(default)]
            name: String,
            #[serde(default)]
            labels: serde_json::Map<String, serde_json::Value>,
        }
        let (body, _) = self.call("/v1/elevenlabs/v1/voices", None, None, QUICK)?;
        let listed: Listed = serde_json::from_slice(&body).map_err(|error| {
            CloudError::Unreached(format!("the voices could not be read: {error}"))
        })?;
        let default = listed.awe_default_voice_id;
        Ok(listed
            .voices
            .into_iter()
            .filter(|voice| !voice.voice_id.is_empty())
            .map(|voice| {
                // What a listener wants to know first, in that order.
                let about = ["gender", "accent", "age", "use_case", "descriptive"]
                    .iter()
                    .filter_map(|key| voice.labels.get(*key)?.as_str())
                    .map(|label| label.replace('_', " "))
                    .filter(|label| !label.trim().is_empty())
                    .collect();
                Voice {
                    default: default.as_deref() == Some(voice.voice_id.as_str()),
                    name: if voice.name.trim().is_empty() {
                        voice.voice_id.clone()
                    } else {
                        voice.name.trim().to_owned()
                    },
                    id: voice.voice_id,
                    about,
                }
            })
            .collect())
    }

    /// The packages the wallet can be topped up with.
    pub fn packages(&self) -> Result<Vec<Package>, CloudError> {
        #[derive(Deserialize)]
        struct Listed {
            packages: Vec<Package>,
        }
        let (body, _) = self.call("/v1/topup/packages", None, None, QUICK)?;
        serde_json::from_slice::<Listed>(&body)
            .map(|listed| listed.packages)
            .map_err(|error| {
                CloudError::Unreached(format!("the packages could not be read: {error}"))
            })
    }

    /// Orders `package`, under `key`, and returns the page it is paid on.
    /// Nothing is charged here: the person pays on that page, or does not.
    pub fn order(&self, package: &str, key: &str) -> Result<String, CloudError> {
        #[derive(Deserialize)]
        struct Ordered {
            #[serde(default)]
            checkout_url: Option<String>,
        }
        let body = serde_json::json!({ "package_id": package }).to_string();
        let (answer, _) = self.call(
            "/v1/topup/orders",
            Some(("application/json", body.as_bytes())),
            Some(key),
            QUICK,
        )?;
        let ordered: Ordered = serde_json::from_slice(&answer).map_err(|error| {
            CloudError::Unreached(format!("the order could not be read: {error}"))
        })?;
        ordered
            .checkout_url
            .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
            .ok_or_else(|| CloudError::Refused {
                status: 409,
                code: "ORDER_IN_PROGRESS".to_owned(),
                message: "Đơn nạp đang được tạo, thử lại sau giây lát".to_owned(),
            })
    }

    /// Reads `text` aloud in `voice`, charged under `key`. Sent once more
    /// with the same key when no answer comes, which the cloud charges once.
    pub fn speak(&self, voice: &str, text: &str, key: &str) -> Result<Spoken, CloudError> {
        if voice.is_empty()
            || !voice
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(CloudError::Refused {
                status: 400,
                code: "VOICE_ID_INVALID".to_owned(),
                message: format!("{voice:?} is not a voice"),
            });
        }
        let body = speech_body(text).to_string();
        let path = format!(
            "/v1/elevenlabs/v1/text-to-speech/{voice}/with-timestamps?output_format={SPEECH_FORMAT}"
        );
        let (answer, price_vnd) = self.paid(&path, ("application/json", body.as_bytes()), key)?;
        #[derive(Deserialize)]
        struct Said {
            audio_base64: String,
        }
        let said: Said = serde_json::from_slice(&answer).map_err(|error| {
            CloudError::Unreached(format!("the voice's answer could not be read: {error}"))
        })?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(said.audio_base64.trim())
            .map_err(|error| {
                CloudError::Unreached(format!("the voice's sound could not be read: {error}"))
            })?;
        let samples = bytes
            .chunks_exact(2)
            .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_768.0)
            .collect();
        Ok(Spoken { samples, price_vnd })
    }

    /// Hears the words in `wav`, a WAV file's bytes, in `language` (a code
    /// such as `vi`; `None` for Scribe to hear), charged under `key`.
    pub fn scribe(
        &self,
        wav: &[u8],
        language: Option<&str>,
        key: &str,
    ) -> Result<(Vec<HeardWord>, Option<i64>), CloudError> {
        let mut fields = vec![
            ("model_id", SCRIBE_MODEL),
            ("timestamps_granularity", "word"),
            ("tag_audio_events", "false"),
            ("diarize", "false"),
        ];
        if let Some(code) = language.filter(|code| !code.is_empty() && *code != "auto") {
            fields.push(("language_code", code));
        }
        let boundary = format!("----awecut{}", nonce());
        let form = multipart(&boundary, &fields, wav);
        let kind = format!("multipart/form-data; boundary={boundary}");
        let (answer, price_vnd) =
            self.paid("/v1/elevenlabs/v1/speech-to-text", (&kind, &form), key)?;
        #[derive(Deserialize)]
        struct Heard {
            #[serde(default)]
            words: Vec<Raw>,
        }
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            text: String,
            #[serde(default)]
            start: f64,
            #[serde(default)]
            end: f64,
            #[serde(default, rename = "type")]
            kind: Option<String>,
            #[serde(default)]
            logprob: Option<f64>,
        }
        let heard: Heard = serde_json::from_slice(&answer).map_err(|error| {
            CloudError::Unreached(format!("Scribe's answer could not be read: {error}"))
        })?;
        let words = heard
            .words
            .into_iter()
            // Spaces and "(laughter)" come back as entries of their own.
            .filter(|word| word.kind.as_deref().unwrap_or("word") == "word")
            .filter(|word| !word.text.trim().is_empty())
            .map(|word| HeardWord {
                text: word.text.trim().to_owned(),
                start: word.start.max(0.0),
                end: word.end.max(word.start.max(0.0)),
                confidence: word
                    .logprob
                    .map_or(1.0, |logprob| logprob.exp().clamp(0.0, 1.0) as f32),
            })
            .collect();
        Ok((words, price_vnd))
    }

    /// A call that costs: sent once more under the same key if no answer
    /// came, and its refusals kept for the window to act on.
    fn paid(
        &self,
        path: &str,
        body: (&str, &[u8]),
        key: &str,
    ) -> Result<(Vec<u8>, Option<i64>), CloudError> {
        let mut tries = 0;
        loop {
            tries += 1;
            match self.call(path, Some(body), Some(key), LONG) {
                Err(CloudError::Unreached(why)) if tries < 2 => {
                    log::info!("cloud: no answer, sending the same call again: {why}");
                }
                Err(error) => {
                    note(&error);
                    return Err(error);
                }
                Ok(answer) => return Ok(answer),
            }
        }
    }

    /// One call: a GET with no body, a POST with one. The answer's body,
    /// and the price the cloud says it charged.
    fn call(
        &self,
        path: &str,
        body: Option<(&str, &[u8])>,
        key: Option<&str>,
        read: Duration,
    ) -> Result<(Vec<u8>, Option<i64>), CloudError> {
        let url = format!("{}{path}", self.base);
        let agent = agent();
        let bearer = (!self.token.is_empty()).then(|| format!("Bearer {}", self.token));
        let prepare = |request: ureq::Request| {
            let mut request = request
                .set("User-Agent", &agent)
                .set("Accept", "application/json");
            if let Some(bearer) = &bearer {
                request = request.set("Authorization", bearer);
            }
            if let Some(key) = key {
                request = request.set("Idempotency-Key", key);
            }
            request
        };
        let sent = match body {
            Some((kind, bytes)) => {
                crate::net::post_bytes(&url, CONNECT, read, Trust::System, &prepare, kind, bytes)
            }
            None => crate::net::get(&url, CONNECT, read, Trust::System, &prepare),
        };
        let response = sent.map_err(refusal)?;
        let price = response
            .header("X-Awe-Price-Vnd")
            .and_then(|price| price.trim().parse::<i64>().ok());
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(MOST)
            .read_to_end(&mut bytes)
            .map_err(|error| CloudError::Unreached(format!("the answer was cut off: {error}")))?;
        Ok((bytes, price))
    }
}

/// What a failed call means.
fn refusal(failure: Box<Failure>) -> CloudError {
    let Failure { error, cause, .. } = *failure;
    let (status, response) = match error {
        ureq::Error::Status(status, response) => (status, response),
        other => return CloudError::Unreached(format!("{}: {other}", cause.describe())),
    };
    let body = response.into_string().unwrap_or_default();
    // `{ error: { code, message, ...details } }`, the cloud's shape for
    // every no. Anything else is something in front of it talking.
    let value: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let said = &value["error"];
    let code = said["code"].as_str().unwrap_or_default().to_owned();
    let message = said["message"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| body.chars().take(200).collect());
    match status {
        401 => CloudError::SignedOut,
        402 => CloudError::NoCredit {
            need_vnd: said["need_vnd"].as_i64(),
            available_vnd: said["available_vnd"].as_i64(),
        },
        426 => CloudError::TooOld {
            download: said["download_url"].as_str().map(str::to_owned),
        },
        409 if code == "ALREADY_DONE" => CloudError::AlreadyDone,
        _ => CloudError::Refused {
            status,
            code,
            message,
        },
    }
}

/// What a read sends, besides the voice: the text, the model, and the
/// steadiest delivery v3 has - as AWE Creative Studio sends it, so the two
/// read a script alike.
pub fn speech_body(text: &str) -> serde_json::Value {
    serde_json::json!({
        "text": text,
        "model_id": SPEECH_MODEL,
        "voice_settings": { "stability": 1.0 },
    })
}

/// A key for a call that costs: what it asks for, hashed - `kind`, then
/// each of `parts` - and `nonce`, the read's own, so the same read sent
/// again is charged once and a read asked for again is a new one.
pub fn key(kind: &str, parts: &[&str], nonce: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(kind.as_bytes());
    for part in parts {
        hash.update([0]);
        hash.update(part.as_bytes());
    }
    let digest = hash.finalize();
    let hex: String = digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("awecut-{kind}-{hex}-{nonce}")
}

/// Sixteen hex digits that differ from read to read.
pub fn nonce() -> String {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let mut hash = Sha256::new();
    hash.update(now.to_le_bytes());
    hash.update(std::process::id().to_le_bytes());
    hash.update(COUNT.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    hash.finalize()[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A multipart form of `fields` and the WAV `file`.
fn multipart(boundary: &str, fields: &[(&str, &str)], file: &[u8]) -> Vec<u8> {
    let mut form = Vec::with_capacity(file.len() + 1024);
    for (name, value) in fields {
        form.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    form.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    form.extend_from_slice(file);
    form.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    form
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::Arc;

    /// One request the stand-in cloud was sent.
    #[derive(Clone, Debug, Default)]
    struct Asked {
        line: String,
        headers: HashMap<String, String>,
        body: Vec<u8>,
    }

    /// A stand-in cloud, as the account's tests have a stand-in Hub:
    /// answers each request with the next of `answers` - a status, extra
    /// header lines and a body - and keeps what it was sent.
    fn cloud(answers: Vec<(u16, String, String)>) -> (Cloud, Arc<Mutex<Vec<Asked>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let base = format!("http://{}", listener.local_addr().expect("an address"));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        std::thread::spawn(move || {
            for (status, headers, body) in answers {
                let Ok((stream, _)) = listener.accept() else {
                    return;
                };
                let mut reader = BufReader::new(stream);
                let mut request = Asked::default();
                let _ = reader.read_line(&mut request.line);
                request.line = request.line.trim().to_owned();
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':') {
                        request
                            .headers
                            .insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
                    }
                }
                let length = request
                    .headers
                    .get("content-length")
                    .and_then(|length| length.parse().ok())
                    .unwrap_or(0);
                request.body = vec![0; length];
                let _ = reader.read_exact(&mut request.body);
                seen.lock().expect("the list").push(request);
                let mut stream = reader.into_inner();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (Cloud::at(&base, "tok"), asked)
    }

    fn answer(status: u16, headers: &str, body: &str) -> (u16, String, String) {
        (status, headers.to_owned(), body.to_owned())
    }

    #[test]
    fn the_wallet_and_the_voices_are_asked_for_with_the_sign_in() {
        let (cloud, asked) = cloud(vec![
            answer(
                200,
                "",
                r#"{"balance_vnd":125000,"held_vnd":5000,"available_vnd":120000}"#,
            ),
            answer(
                200,
                "",
                r#"{"voices":[{"voice_id":"abc_1","name":"Rachel","category":"premade","preview_url":null,"labels":{"gender":"female","accent":"american","use_case":"narration"}},{"voice_id":"xyz","name":" ","category":"professional","labels":{}}],"awe_default_voice_id":"xyz"}"#,
            ),
        ]);
        let wallet = cloud.wallet().expect("the wallet");
        assert_eq!(wallet.available_vnd, 120_000);
        assert!((wallet.credits() - 120.0).abs() < 1e-9);
        let voices = cloud.voices().expect("the voices");
        assert_eq!(voices.len(), 2);
        assert_eq!(voices[0].name, "Rachel");
        assert_eq!(voices[0].about, ["female", "american", "narration"]);
        assert!(!voices[0].default);
        assert_eq!(voices[1].name, "xyz");
        assert!(voices[1].default);
        let asked = asked.lock().expect("the list");
        assert_eq!(asked[0].line, "GET /v1/wallet HTTP/1.1");
        assert_eq!(asked[1].line, "GET /v1/elevenlabs/v1/voices HTTP/1.1");
        for request in asked.iter() {
            assert_eq!(request.headers["authorization"], "Bearer tok");
            assert!(request.headers["user-agent"].starts_with("AWE-Cut/"));
            assert!(!request.headers.contains_key("x-awe-app"));
        }
    }

    #[test]
    fn a_read_is_sent_with_its_key_and_comes_back_as_samples_and_a_price() {
        // Two samples: half scale up, half scale down.
        let pcm: Vec<u8> = [16_384i16, -16_384]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let audio = base64::engine::general_purpose::STANDARD.encode(pcm);
        let (cloud, asked) = cloud(vec![answer(
            200,
            "X-Awe-Price-Vnd: 90\r\n",
            &format!(r#"{{"audio_base64":"{audio}","alignment":null}}"#),
        )]);
        let key = key("tts", &["v", "Xin chào"], "n1");
        let spoken = cloud.speak("abc_1", "Xin chào", &key).expect("a read");
        assert_eq!(spoken.samples, [0.5, -0.5]);
        assert_eq!(spoken.price_vnd, Some(90));
        let asked = asked.lock().expect("the list");
        assert_eq!(
            asked[0].line,
            "POST /v1/elevenlabs/v1/text-to-speech/abc_1/with-timestamps?output_format=pcm_24000 HTTP/1.1"
        );
        assert_eq!(asked[0].headers["idempotency-key"], key);
        assert_eq!(asked[0].headers["content-type"], "application/json");
        let sent: serde_json::Value = serde_json::from_slice(&asked[0].body).expect("json");
        assert_eq!(sent["text"], "Xin chào");
        assert_eq!(sent["model_id"], SPEECH_MODEL);
        assert_eq!(sent["voice_settings"]["stability"], 1.0);
    }

    #[test]
    fn a_voice_that_is_not_an_id_is_never_sent() {
        let nobody = Cloud::at("http://127.0.0.1:9", "tok");
        for voice in ["", "../wallet", "a b", "x?y"] {
            assert!(matches!(
                nobody.speak(voice, "hi", "awecut-tts-0000"),
                Err(CloudError::Refused { status: 400, .. })
            ));
        }
    }

    #[test]
    fn scribe_is_sent_the_sound_as_a_form_and_its_words_come_back_timed() {
        let (cloud, asked) = cloud(vec![answer(
            200,
            "X-Awe-Price-Vnd: 270\r\n",
            r#"{"language_code":"vie","text":"Xin chào","words":[{"text":"Xin","start":0.1,"end":0.4,"type":"word","logprob":0.0},{"text":" ","start":0.4,"end":0.5,"type":"spacing"},{"text":"chào.","start":0.5,"end":0.9,"type":"word"},{"text":"(cười)","start":1.0,"end":1.2,"type":"audio_event"}],"audio_duration_secs":1.2}"#,
        )]);
        let wav = b"RIFF....WAVEfmt fake".to_vec();
        let (words, price) = cloud
            .scribe(&wav, Some("vi"), "awecut-stt-key-1")
            .expect("words");
        assert_eq!(price, Some(270));
        assert_eq!(
            words
                .iter()
                .map(|word| word.text.as_str())
                .collect::<Vec<_>>(),
            ["Xin", "chào."]
        );
        assert_eq!(words[0].start, 0.1);
        assert_eq!(words[1].end, 0.9);
        assert_eq!(words[0].confidence, 1.0);
        let asked = asked.lock().expect("the list");
        assert_eq!(
            asked[0].line,
            "POST /v1/elevenlabs/v1/speech-to-text HTTP/1.1"
        );
        assert_eq!(asked[0].headers["idempotency-key"], "awecut-stt-key-1");
        let kind = &asked[0].headers["content-type"];
        let boundary = kind
            .strip_prefix("multipart/form-data; boundary=")
            .expect("a form");
        let form = String::from_utf8_lossy(&asked[0].body);
        assert!(form.starts_with(&format!("--{boundary}\r\n")));
        assert!(form.contains("name=\"model_id\"\r\n\r\nscribe_v1\r\n"));
        assert!(form.contains("name=\"language_code\"\r\n\r\nvi\r\n"));
        assert!(form.contains(
            "filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\nRIFF....WAVEfmt fake\r\n"
        ));
        assert!(form.ends_with(&format!("--{boundary}--\r\n")));
    }

    /// Each no the person has to act on is read as what it means, kept for
    /// the window, and taken once.
    #[test]
    fn each_no_is_read_as_what_it_means() {
        let (cloud, _) = cloud(vec![
            answer(
                402,
                "",
                r#"{"error":{"code":"INSUFFICIENT_FUNDS","message":"Không đủ credit","need_vnd":8720,"available_vnd":1000}}"#,
            ),
            answer(
                401,
                "",
                r#"{"error":{"code":"UNAUTHORIZED","message":"Phiên hết hạn"}}"#,
            ),
            answer(
                426,
                "",
                r#"{"error":{"code":"APP_TOO_OLD","message":"Cũ","download_url":"https://studio.awe.vn/tai/"}}"#,
            ),
            answer(
                409,
                "",
                r#"{"error":{"code":"ALREADY_DONE","message":"Đã xong","price_vnd":90}}"#,
            ),
            answer(
                403,
                "",
                r#"{"error":{"code":"VOICE_NOT_ALLOWED","message":"Giọng này không có"}}"#,
            ),
            answer(502, "", "<html>Bad Gateway</html>"),
        ]);
        let _ = take_refusal();
        let said = |result: Result<Spoken, CloudError>| result.expect_err("a no");
        assert_eq!(
            said(cloud.speak("v", "a", "awecut-tts-1")),
            CloudError::NoCredit {
                need_vnd: Some(8720),
                available_vnd: Some(1000)
            }
        );
        assert!(matches!(take_refusal(), Some(CloudError::NoCredit { .. })));
        assert_eq!(take_refusal(), None);
        assert_eq!(
            said(cloud.speak("v", "a", "awecut-tts-2")),
            CloudError::SignedOut
        );
        assert_eq!(
            said(cloud.speak("v", "a", "awecut-tts-3")),
            CloudError::TooOld {
                download: Some("https://studio.awe.vn/tai/".to_owned())
            }
        );
        assert_eq!(
            said(cloud.speak("v", "a", "awecut-tts-4")),
            CloudError::AlreadyDone
        );
        assert!(matches!(
            said(cloud.speak("v", "a", "awecut-tts-5")),
            CloudError::Refused { status: 403, ref code, ref message } if code == "VOICE_NOT_ALLOWED" && message == "Giọng này không có"
        ));
        assert!(matches!(
            said(cloud.speak("v", "a", "awecut-tts-6")),
            CloudError::Refused { status: 502, .. }
        ));
    }

    /// A paid call that gets no answer is sent once more under the same
    /// key, which the cloud charges once.
    #[test]
    fn a_read_with_no_answer_is_sent_again_under_its_own_key() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let base = format!("http://{}", listener.local_addr().expect("an address"));
        let keys = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&keys);
        std::thread::spawn(move || {
            for attempt in 0..2 {
                let Ok((stream, _)) = listener.accept() else {
                    return;
                };
                let mut reader = BufReader::new(stream);
                let mut length = 0usize;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
                        break;
                    }
                    let lower = header.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap_or(0);
                    }
                    if let Some(value) = lower.strip_prefix("idempotency-key:") {
                        seen.lock().expect("keys").push(value.trim().to_owned());
                    }
                }
                let mut body = vec![0; length];
                let _ = reader.read_exact(&mut body);
                if attempt == 0 {
                    // The first is dropped without a word.
                    continue;
                }
                let mut stream = reader.into_inner();
                let audio = r#"{"audio_base64":"AAA="}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{audio}",
                    audio.len()
                );
            }
        });
        let cloud = Cloud::at(&base, "tok");
        let spoken = cloud
            .speak("v", "a", "awecut-tts-same")
            .expect("the second answer");
        assert_eq!(spoken.samples, [0.0]);
        assert_eq!(
            *keys.lock().expect("keys"),
            ["awecut-tts-same", "awecut-tts-same"]
        );
    }

    #[test]
    fn the_price_list_is_public_and_estimates_round_up_to_ten_dong() {
        let (cloud, asked) = cloud(vec![answer(
            200,
            "",
            r#"{"version":3,"items":{"elevenlabs:eleven_v3":{"unit":"per_1k_chars","price_vnd":8720,"limits":{"maxChars":5000}},"elevenlabs:scribe_v1":{"unit":"per_minute","price_vnd":270,"limits":{"maxSeconds":1800}},"fal:x":{"unit":"per_second","price_vnd":1590}}}"#,
        )]);
        let prices = price_list(cloud.base()).expect("prices");
        assert_eq!(prices.version, 3);
        // 120 characters at 8,720 đ a thousand: 1,046.4 đ, so 1,050 đ.
        assert_eq!(prices.speech(120), Some(1_050));
        assert_eq!(prices.speech(0), Some(0));
        // Ninety seconds at 270 đ a minute: 405 đ, so 410 đ.
        assert_eq!(prices.scribe(90.0), Some(410));
        assert_eq!(prices.speech_piece(), 5_000);
        let asked = asked.lock().expect("the list");
        assert_eq!(asked[0].line, "GET /v1/price-list HTTP/1.1");
        assert!(!asked[0].headers.contains_key("authorization"));
        let empty = PriceList {
            version: 1,
            items: HashMap::new(),
        };
        assert_eq!(empty.speech(10), None);
        assert_eq!(empty.speech_piece(), SPEECH_PIECE);
    }

    #[test]
    fn a_key_is_the_same_for_the_same_read_and_new_for_a_new_one() {
        let one = key("tts", &["voice", "Xin chào"], "aaaa");
        assert_eq!(one, key("tts", &["voice", "Xin chào"], "aaaa"));
        assert_ne!(one, key("tts", &["voice", "Xin chào!"], "aaaa"));
        assert_ne!(one, key("tts", &["voic", "eXin chào"], "aaaa"));
        assert_ne!(one, key("tts", &["voice", "Xin chào"], "bbbb"));
        assert!(one.starts_with("awecut-tts-"));
        assert!((8..=200).contains(&one.len()));
        assert!(one.bytes().all(|byte| (0x21..=0x7e).contains(&byte)));
        assert_ne!(nonce(), nonce());
        assert_eq!(nonce().len(), 16);
    }

    /// The wallet is topped up as Creative Studio tops it up: a package
    /// ordered under a key, and its payment page opened.
    #[test]
    fn a_package_is_ordered_under_a_key_for_its_payment_page() {
        let (cloud, asked) = cloud(vec![
            answer(
                200,
                "",
                r#"{"packages":[{"id":"goi-100k","amount_vnd":100000,"credit_vnd":100000,"bonus_vnd":0,"label":"100.000đ → 100 credit"},{"id":"goi-300k","amount_vnd":300000,"credit_vnd":315000,"bonus_vnd":15000,"label":"300.000đ → 315 credit"}]}"#,
            ),
            answer(
                200,
                "",
                r#"{"order_code":10000123,"package_id":"goi-300k","amount_vnd":300000,"credit_vnd":315000,"bonus_vnd":15000,"status":"pending","qr_code":"x","checkout_url":"https://pay.payos.vn/web/abc","expires_at":"2026-12-22T10:00:00Z","paid_at":null,"created_at":"2026-12-22T09:45:00Z"}"#,
            ),
            answer(
                503,
                "",
                r#"{"error":{"code":"TOPUP_DISABLED","message":"Chưa mở nạp tiền"}}"#,
            ),
        ]);
        let packages = cloud.packages().expect("the packages");
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[1].id, "goi-300k");
        assert_eq!(packages[1].credit_vnd, 315_000);
        assert_eq!(packages[1].label, "300.000đ → 315 credit");
        let page = cloud
            .order("goi-300k", "awecut-topup-key-1")
            .expect("an order");
        assert_eq!(page, "https://pay.payos.vn/web/abc");
        assert!(matches!(
            cloud.order("goi-300k", "awecut-topup-key-2"),
            Err(CloudError::Refused { status: 503, ref message, .. }) if message == "Chưa mở nạp tiền"
        ));
        let asked = asked.lock().expect("the list");
        assert_eq!(asked[0].line, "GET /v1/topup/packages HTTP/1.1");
        assert_eq!(asked[1].line, "POST /v1/topup/orders HTTP/1.1");
        assert_eq!(asked[1].headers["idempotency-key"], "awecut-topup-key-1");
        assert_eq!(asked[1].headers["authorization"], "Bearer tok");
        let sent: serde_json::Value = serde_json::from_slice(&asked[1].body).expect("json");
        assert_eq!(sent["package_id"], "goi-300k");
    }

    #[test]
    fn signed_out_the_cloud_offers_no_voices() {
        remember_voices(vec![Voice {
            id: "a".to_owned(),
            name: "A".to_owned(),
            about: Vec::new(),
            default: true,
        }]);
        set_signed_in(false);
        assert!(voices().is_empty());
    }
}
