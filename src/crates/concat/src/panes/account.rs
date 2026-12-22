// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! The account: who is signed in to the Hub, the sheet that signs someone
//! in, and the menu under the title strip's account button.
//!
//! Signing in is never asked for and never needed: nothing in the editor
//! waits on it. The host does the work (`concat_host::account`); this
//! shows it.
//!
//! The Hub is somebody else's computer, and the editor does not lean on
//! it. Every call to it runs on a thread of this module's own - not on the
//! engine's lanes, where a Hub that hangs would hold a place a waveform or
//! a download wants - and comes back as a message. A Hub that is down,
//! slow or talking nonsense leaves the button as it was and, at most, a
//! sentence in the sheet the person opened themselves.
//!
//! In AWE Cut the Hub is AWE's cloud, and a sign-in is also a wallet: the
//! cloud's voices and Scribe are paid from it in credit
//! (`concat_host::cloud`). Signed in, this asks the cloud for the voices,
//! the price list and the balance, offers them to the speech and captions
//! sheets, and shows the balance in the account's menu. The cloud has no
//! page to top up on: the menu lists its packages, and the one chosen is
//! ordered and its payment page opened, as Creative Studio does. A read
//! that runs out of credit says so, and where to top up
//! ([`cloud_trouble`]).

use concat_host::account::{self, Ending, Hub, Person, Progress, SignIn, Store};
use concat_host::cloud::{self, Cloud, CloudError, Package, PriceList, Voice, Wallet};

use crate::host::on_ui;
use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::studio::Studio;
use crate::ui::{AccountPhase, AccountSheetData, AvatarData};

#[derive(Debug)]
pub enum AccountMsg {
    /// The launch: ask the Hub who the kept sign-in is for.
    Recall,
    /// The Hub's answer to [`AccountMsg::Recall`].
    Recalled(Result<Option<Person>, String>),
    /// The account button, with nobody signed in.
    SignIn,
    /// The sheet's × or Cancel.
    Dismiss,
    /// The sheet's Open the browser.
    OpenBrowser,
    /// How a sign-in is going, and which one: see [`AccountPane::attempt`].
    Progress(u32, Progress),
    /// The menu's My Hub page.
    OpenProfile,
    /// The menu's Sign out.
    SignOut,
    /// Ask the cloud again for the balance: after a read it paid for, and
    /// as the account's menu opens, after a top-up paid in the browser.
    Refresh,
    /// What the cloud said of the wallet, its voices, its prices and its
    /// packages; each `None` where it did not answer, which leaves what was
    /// known.
    Learned {
        wallet: Option<Wallet>,
        voices: Option<Vec<Voice>>,
        prices: Option<PriceList>,
        packages: Option<Vec<Package>>,
    },
    /// The menu's top-up with this package, by its id.
    Topup(String),
    /// The order for it: its payment page, or why not.
    Ordered(Result<String, CloudError>),
}

/// Who is signed in, and the sign-in under way if there is one.
#[derive(Default)]
pub struct AccountPane {
    open: bool,
    phase: Phase,
    code: String,
    /// The page the code is typed into, and the same with the code on it.
    page: String,
    link: String,
    message: String,
    person: Option<Person>,
    running: Option<SignIn>,
    /// Counts sign-ins begun. A sign-in closed here goes on for as long as
    /// its last question to the Hub takes, and what it says after that -
    /// its code, its end - is about a sheet that has moved on, perhaps to
    /// another sign-in: only the newest one's word is taken.
    attempt: u32,
    /// The wallet, as the cloud last said.
    wallet: Option<Wallet>,
    /// What it can be topped up with.
    packages: Vec<Package>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Asking,
    Waiting,
    Failed,
}

impl AccountPane {
    pub fn update(&mut self, msg: AccountMsg, studio: &mut Studio) {
        match msg {
            AccountMsg::Recall => {
                // The name kept from the last launch stands until the Hub
                // answers, so the button does not blink signed out first -
                // and with no network it is all there is to show.
                self.person = studio.prefs.hub_person();
                let store = Store::system(&studio.host.dirs);
                apart("recall", move || {
                    let result = account::signed_in(&Hub::new(), &store);
                    on_ui(move |studio, _, _| {
                        studio.handle(Msg::Account(AccountMsg::Recalled(result)));
                    });
                });
            }
            AccountMsg::Recalled(Ok(person)) => self.settle(person, studio),
            // No answer says nothing about the sign-in: it is kept, and
            // the name kept with it stays up.
            AccountMsg::Recalled(Err(why)) => {
                log::info!("account: the Hub was not asked who is signed in: {why}");
            }
            AccountMsg::SignIn => self.begin(studio),
            AccountMsg::Dismiss => {
                self.running = None;
                self.attempt = self.attempt.wrapping_add(1);
                self.open = false;
            }
            AccountMsg::OpenBrowser => {
                if !self.link.is_empty() {
                    open(&self.link, studio);
                }
            }
            // A sign-in that was closed and is only now hearing of it.
            AccountMsg::Progress(attempt, progress) if attempt != self.attempt => {
                // Approved in the instant it was closed here: nobody asked
                // for it any more, so it is handed back.
                if matches!(progress, Progress::SignedIn(_))
                    && self.running.is_none()
                    && self.person.is_none()
                {
                    let store = Store::system(&studio.host.dirs);
                    apart("sign-out", move || account::sign_out(&Hub::new(), &store));
                }
            }
            AccountMsg::Progress(_, Progress::Code(code)) => {
                self.phase = Phase::Waiting;
                self.code = code.code;
                self.page = code.page;
                self.link = code.link;
                open(&self.link, studio);
            }
            AccountMsg::Progress(_, Progress::SignedIn(person)) => {
                self.running = None;
                self.open = false;
                studio.notify(&tf("account.signedInAs", &[&person.name]), false);
                self.settle(Some(person), studio);
            }
            AccountMsg::Progress(_, Progress::Ended(ending)) => {
                self.running = None;
                self.phase = Phase::Failed;
                self.message = match ending {
                    // Closed here, which takes the sheet down and moves the
                    // count on: this one's end is not heard under its number.
                    Ending::Cancelled => return,
                    Ending::Denied => t("account.denied"),
                    Ending::Expired => t("account.expired"),
                    Ending::Suspended => t("account.suspended"),
                    // Why is in the log, where the host wrote it: an address
                    // and a socket's error are no use to the person reading
                    // the sheet.
                    Ending::Failed(_) => t("account.failed"),
                };
            }
            AccountMsg::OpenProfile => {
                if let Some(person) = &self.person {
                    open(&person.profile, studio);
                }
            }
            AccountMsg::SignOut => {
                self.settle(None, studio);
                studio.notify(&t("account.signedOut"), false);
                let store = Store::system(&studio.host.dirs);
                apart("sign-out", move || account::sign_out(&Hub::new(), &store));
            }
            AccountMsg::Refresh => {
                if self.person.is_some() {
                    learn(studio, false);
                }
            }
            // Signed out while the cloud was being asked: nothing it said
            // is this person's any more.
            AccountMsg::Learned { .. } if self.person.is_none() => {}
            AccountMsg::Learned {
                wallet,
                voices,
                prices,
                packages,
            } => {
                if let Some(prices) = prices {
                    cloud::remember_prices(prices);
                }
                if let Some(packages) = packages {
                    self.packages = packages;
                }
                if wallet.is_some() {
                    self.wallet = wallet;
                }
                if let Some(voices) = voices {
                    cloud::remember_voices(voices);
                    // The voice list is the settings' to build.
                    studio.handle(Msg::Settings(crate::panes::settings::SettingsMsg::Rescan));
                }
            }
            AccountMsg::Topup(package) => {
                let dirs = studio.host.dirs.clone();
                apart("top-up", move || {
                    let ordered = match Cloud::kept(&dirs) {
                        Some(cloud) => {
                            let key = cloud::key("topup", &[&package], &cloud::nonce());
                            cloud.order(&package, &key)
                        }
                        None => Err(CloudError::SignedOut),
                    };
                    on_ui(move |studio, _, _| {
                        studio.handle(Msg::Account(AccountMsg::Ordered(ordered)));
                    });
                });
            }
            AccountMsg::Ordered(Ok(page)) => {
                open(&page, studio);
                studio.notify(&t("cloud.payInBrowser"), false);
            }
            AccountMsg::Ordered(Err(why)) => {
                log::info!("cloud: no order: {why}");
                let said = match why {
                    CloudError::SignedOut => t("cloud.signIn"),
                    // The cloud's own words, which are Vietnamese.
                    CloudError::Refused { message, .. } if !message.is_empty() => message,
                    _ => t("cloud.noOrder"),
                };
                studio.notify(&said, true);
            }
        }
    }

    /// Puts the sheet up and starts a sign-in.
    fn begin(&mut self, studio: &mut Studio) {
        self.open = true;
        self.phase = Phase::Asking;
        self.code.clear();
        self.link.clear();
        self.message.clear();
        self.attempt = self.attempt.wrapping_add(1);
        let attempt = self.attempt;
        let store = Store::system(&studio.host.dirs);
        let started = account::sign_in(Hub::new(), store, move |progress| {
            on_ui(move |studio, _, _| {
                studio.handle(Msg::Account(AccountMsg::Progress(attempt, progress)));
            });
        });
        match started {
            Ok(running) => self.running = Some(running),
            Err(why) => {
                self.phase = Phase::Failed;
                log::warn!("account: the sign-in could not start: {why}");
                self.message = t("account.failed");
            }
        }
    }

    /// Who is signed in from here on, kept for the next launch's button;
    /// and the cloud's models offered, or taken away, to match.
    fn settle(&mut self, person: Option<Person>, studio: &mut Studio) {
        if studio.prefs.set_hub_person(person.as_ref()) {
            studio.prefs.save(&studio.host.dirs);
        }
        let was = self.person.is_some();
        self.person = person;
        cloud::set_signed_in(self.person.is_some());
        if self.person.is_some() {
            learn(studio, true);
        } else {
            self.wallet = None;
            self.packages.clear();
        }
        if was != self.person.is_some() {
            studio.handle(Msg::Settings(crate::panes::settings::SettingsMsg::Rescan));
        }
    }

    /// The wallet, as the cloud last said, while someone is signed in.
    pub fn wallet(&self) -> Option<Wallet> {
        self.wallet.filter(|_| self.person.is_some())
    }

    /// What the wallet can be topped up with, while someone is signed in.
    pub fn packages(&self) -> &[Package] {
        if self.person.is_some() {
            &self.packages
        } else {
            &[]
        }
    }

    /// The balance as the menu and the estimates say it: "120 credit".
    pub fn balance(&self) -> Option<String> {
        self.wallet()
            .map(|wallet| tf("cloud.balance", &[&credits(wallet.available_vnd)]))
    }

    /// Scribe's row in the captions sheet's model list: its name, what a
    /// minute of sound costs, and what there is to spend.
    pub fn scribe_row(&self, name: &str) -> String {
        let price = cloud::prices()
            .and_then(|prices| prices.scribe(60.0))
            .map(|vnd| tf("cloud.perMinute", &[&dong(vnd)]));
        std::iter::once(name.to_owned())
            .chain(price)
            .chain(self.balance())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    pub fn signed_in(&self) -> bool {
        self.person.is_some()
    }

    /// The signed-in person's name and their name on the Hub, for the menu.
    pub fn names(&self) -> Option<(&str, &str)> {
        self.person
            .as_ref()
            .map(|person| (person.name.as_str(), person.username.as_str()))
    }

    /// The account button's face.
    pub fn avatar(&self) -> AvatarData {
        let name = self.person.as_ref().map_or("", |person| {
            if person.name.trim().is_empty() {
                person.username.as_str()
            } else {
                person.name.as_str()
            }
        });
        AvatarData {
            letter: crate::panes::speech::avatar_letter(name).into(),
            hue: crate::panes::speech::avatar_hue(name),
            ..Default::default()
        }
    }

    pub fn data(&self) -> AccountSheetData {
        AccountSheetData {
            open: self.open,
            phase: match self.phase {
                Phase::Asking => AccountPhase::Asking,
                Phase::Waiting => AccountPhase::Waiting,
                Phase::Failed => AccountPhase::Failed,
            },
            code: self.code.as_str().into(),
            page: shown(&self.page).into(),
            message: self.message.as_str().into(),
        }
    }
}

/// Asks the cloud, on a thread of its own, for the wallet and - with
/// `everything` - its voices, its prices and its packages.
fn learn(studio: &Studio, everything: bool) {
    let dirs = studio.host.dirs.clone();
    apart("cloud", move || {
        let kept = Cloud::kept(&dirs);
        let packages = kept.as_ref().filter(|_| everything).and_then(|cloud| {
            cloud
                .packages()
                .inspect_err(|why| log::info!("cloud: no packages: {why}"))
                .ok()
        });
        let (wallet, voices) = match &kept {
            Some(cloud) => (
                cloud
                    .wallet()
                    .inspect_err(|why| log::info!("cloud: no balance: {why}"))
                    .ok(),
                everything
                    .then(|| {
                        cloud
                            .voices()
                            .inspect_err(|why| log::info!("cloud: no voices: {why}"))
                            .ok()
                    })
                    .flatten(),
            ),
            None => {
                log::info!("cloud: not asked: no sign-in is kept");
                (None, None)
            }
        };
        let prices = everything
            .then(|| {
                cloud::price_list(Hub::new().base())
                    .inspect_err(|why| log::info!("cloud: no price list: {why}"))
                    .ok()
            })
            .flatten();
        on_ui(move |studio, _, _| {
            studio.handle(Msg::Account(AccountMsg::Learned {
                wallet,
                voices,
                prices,
                packages,
            }));
        });
    });
}

/// What the last read or hearing on the cloud ran into, said for the
/// person: out of credit, with where to top up (the account's menu, as the
/// cloud has no page for it); signed out; or an app too old, with its
/// download page opened. `None` when the cloud refused nothing the person
/// has to act on.
pub fn cloud_trouble(studio: &mut Studio) -> Option<String> {
    let trouble = cloud::take_refusal()?;
    log::info!("cloud: {trouble}");
    Some(match trouble {
        CloudError::NoCredit { need_vnd, .. } => match need_vnd {
            Some(need) => tf("cloud.noCreditNeeds", &[&dong(need)]),
            None => t("cloud.noCredit"),
        },
        CloudError::SignedOut => {
            // The Hub decides whether the sign-in has really ended.
            studio.handle(Msg::Account(AccountMsg::Recall));
            t("cloud.signIn")
        }
        CloudError::TooOld { download } => {
            if let Some(page) = download {
                open(&page, studio);
            }
            t("cloud.tooOld")
        }
        other => other.to_string(),
    })
}

/// `vnd` đồng as the interface's language writes money: "8.720 đ".
pub fn dong(vnd: i64) -> String {
    dong_in(vnd, vietnamese())
}

/// `vnd` đồng as credits, a credit being 1,000 đ: "120", "0,5".
pub fn credits(vnd: i64) -> String {
    credits_in(vnd, vietnamese())
}

/// [`dong`], written the Vietnamese way or the English.
fn dong_in(vnd: i64, vietnamese: bool) -> String {
    format!("{} đ", grouped(vnd.max(0) as u64, vietnamese))
}

/// [`credits`], written the Vietnamese way or the English; tenths of a
/// credit are shown, and less is left out.
fn credits_in(vnd: i64, vietnamese: bool) -> String {
    let tenths = vnd.max(0) / 100;
    let whole = grouped((tenths / 10) as u64, vietnamese);
    match tenths % 10 {
        0 => whole,
        tenth => format!("{whole}{}{tenth}", if vietnamese { ',' } else { '.' }),
    }
}

/// `n` with its thousands marked: dots in Vietnamese, commas otherwise.
fn grouped(n: u64, vietnamese: bool) -> String {
    let mark = if vietnamese { '.' } else { ',' };
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(mark);
        }
        out.push(digit);
    }
    out
}

fn vietnamese() -> bool {
    crate::i18n::current().starts_with("vi")
}

/// Runs `work` on a thread of its own, for a question to the Hub. A thread
/// that will not start costs the question and nothing else.
fn apart(what: &str, work: impl FnOnce() + Send + 'static) {
    let started = std::thread::Builder::new()
        .name(format!("concat account {what}"))
        .spawn(work);
    if let Err(why) = started {
        log::warn!("account: could not start a thread to {what}: {why}");
    }
}

/// Opens `url` in the browser; an opener that will not is said, since the
/// sheet is then waiting on a page nobody is looking at.
fn open(url: &str, studio: &mut Studio) {
    if let Err(why) = crate::platform::open_link(url) {
        log::warn!("account: the browser would not open: {why}");
        studio.warn(&t("account.noBrowser"));
    }
}

/// An address as a person reads it out: `concatapp.com/device`.
fn shown(url: &str) -> &str {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url)
        .trim_end_matches('/')
}

#[cfg(test)]
mod tests {
    use super::{credits_in, dong_in, shown};

    #[test]
    fn money_is_written_as_each_language_writes_it() {
        assert_eq!(dong_in(8_720, true), "8.720 đ");
        assert_eq!(dong_in(8_720, false), "8,720 đ");
        assert_eq!(dong_in(1_234_567, true), "1.234.567 đ");
        assert_eq!(dong_in(90, true), "90 đ");
        assert_eq!(dong_in(-5, true), "0 đ");
        assert_eq!(credits_in(120_000, true), "120");
        assert_eq!(credits_in(120_590, true), "120,5");
        assert_eq!(credits_in(1_500_000, false), "1,500");
        assert_eq!(credits_in(500, false), "0.5");
        assert_eq!(credits_in(99, false), "0");
    }

    #[test]
    fn an_address_is_shown_without_its_scheme() {
        assert_eq!(
            shown("https://concatapp.com/device"),
            "concatapp.com/device"
        );
        assert_eq!(
            shown("http://127.0.0.1:3000/device/"),
            "127.0.0.1:3000/device"
        );
        assert_eq!(shown(""), "");
    }
}
