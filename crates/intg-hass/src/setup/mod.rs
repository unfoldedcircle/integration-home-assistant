// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The setup: the address of Home Assistant, the access token, and the expert settings.
//!
//! The entered settings are checked with a login before they are stored. After a failed check the user
//! can correct them, or save them without a connection: Home Assistant can be off.

mod check;
mod pages;
mod texts;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tracing::{error, info};
use ucr_integration::Text;
use ucr_integration::i18n::{Args, CatalogError};
use ucr_integration::setup::{Form, InputValues, SetupContext, SetupError, SetupFlow};

use crate::home_assistant::HomeAssistant;
use check::{Failure, check};
use pages::{Draft, saves_anyway, shown};
use texts::Texts;

/// How long a setup may take, unless `UC_SETUP_TIMEOUT` says something else.
pub(crate) const TIME_LIMIT: Duration = Duration::from_secs(300);

/// How long a setup waits at its end for a connection with the new settings. They are known to work.
const CONNECTION_LIMIT: Duration = Duration::from_secs(10);

/// The setup of the driver. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Setup {
    texts: Texts,
    /// Set before the driver takes the first message of a Remote.
    home_assistant: Arc<OnceLock<HomeAssistant>>,
}

impl Setup {
    /// # Errors
    ///
    /// [`CatalogError`] if the texts are not valid
    pub(crate) fn new() -> Result<Self, CatalogError> {
        Ok(Self {
            texts: Texts::new()?,
            home_assistant: Arc::default(),
        })
    }

    /// What the setup changes.
    pub(crate) fn set(&self, home_assistant: HomeAssistant) {
        let _ = self.home_assistant.set(home_assistant);
    }

    fn problem(&self, failure: Failure, address: &str) -> Text {
        let args = Args::new().with("address", address);
        self.texts.with(failure.key(), &args)
    }
}

impl SetupFlow for Setup {
    async fn run(&self, mut ctx: SetupContext) -> Result<(), SetupError> {
        let Some(home_assistant) = self.home_assistant.get() else {
            error!("a setup before the driver has started");
            return Err(SetupError::other(self.texts.get("error.not_stored")));
        };
        let checked = self.ask(&mut ctx, home_assistant).await?;
        info!(checked, "the settings of the setup are stored");
        if checked {
            let usable = home_assistant.usable();
            tokio::select! {
                () = ctx.aborted() => {}
                _ = tokio::time::timeout(CONNECTION_LIMIT, usable) => {}
            }
        }
        Ok(())
    }

    fn intro_fields(&self) -> Vec<String> {
        vec!["expert".to_owned()]
    }
}

impl Setup {
    /// Asks until the settings are stored. Returns whether they are known to work.
    async fn ask(
        &self,
        ctx: &mut SetupContext,
        home_assistant: &HomeAssistant,
    ) -> Result<bool, SetupError> {
        let texts = &self.texts;
        let store = home_assistant.store();
        let expert = ctx.values().checked("expert");
        let before = home_assistant.settings();
        let mut draft = Draft::new(before.clone());
        let mut problem = None;
        // Whether the check has failed, so that the user can do without it.
        let mut failed = false;
        loop {
            let access = store.access(&draft.settings);
            let page = draft.address_page(texts, &access, store.is_provided(), failed);
            let input = show(ctx, page, problem.take()).await?;
            if let Err(wrong) = draft.take(&input, &access, texts) {
                problem = Some(wrong);
                continue;
            }
            let access = store.access(&draft.settings);
            if !access.is_complete() {
                problem = Some(texts.get("error.token_missing"));
                continue;
            }
            let check_it = !(failed && saves_anyway(&input));
            if check_it {
                let mut wrong = None;
                if expert {
                    loop {
                        let input = show(ctx, draft.expert_page(texts), wrong.take()).await?;
                        match draft.take(&input, &access, texts) {
                            Ok(()) => break,
                            Err(problem) => wrong = Some(problem),
                        }
                    }
                }
                let checked = tokio::select! {
                    () = ctx.aborted() => return Err(SetupError::aborted()),
                    checked = check(home_assistant.login(&draft.settings)) => checked,
                };
                if let Err(failure) = checked {
                    let address = shown(&store.access(&draft.settings).url);
                    problem = Some(self.problem(failure, &address));
                    failed = true;
                    if failure == Failure::Rejected {
                        draft.restore_token(&before.token);
                    }
                    continue;
                }
            }
            if ctx.is_aborted() {
                return Err(SetupError::aborted());
            }
            match home_assistant.change(draft.settings.clone()).await {
                Ok(()) => return Ok(check_it),
                Err(error) => {
                    error!(%error, "the settings of the setup cannot be stored");
                    problem = Some(texts.get("error.not_stored"));
                }
            }
        }
    }
}

/// Shows a page, with what was wrong before.
async fn show(
    ctx: &mut SetupContext,
    page: Form,
    problem: Option<Text>,
) -> Result<InputValues, SetupError> {
    match problem {
        Some(problem) => ctx.ask_again(page, problem).await,
        None => ctx.ask(page).await,
    }
}
