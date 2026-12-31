//! Present NSH's update offer in the main window. Keep the original prompt
//! for its preferences and the verified download URL, scoped to this engine.
use nsh_core::{
    prelude::*,
    runtime::{UpdatePrompt, set_update_presenter},
};

pub(super) fn setup() {
    set_update_presenter(|prompt| {
        global::<Option<UpdatePrompt>>().set(Some(prompt.clone()));
        true
    });
}

/// The information NSH asks the user to review.
#[derive(JsObject)]
pub struct UpdateOffer {
    /// Available version.
    pub version: String,
    /// Release notes in the requested language.
    pub notes: Option<String>,
    /// Whether this installation can be replaced in place.
    pub can_install: bool,
    /// Current NSH automatic installation preference.
    pub automatic: bool,
}

/// Actions on the prompt selected by NSH's promptForUpdate.
#[module]
pub struct UpdatePromptUi;

#[module]
impl UpdatePromptUi {
    /// Only present when NSH requested a decision, including on a quiet check.
    pub fn pending(_cx: &mut ModuleCx) -> Option<UpdateOffer> {
        global::<Option<UpdatePrompt>>().with_untracked(|prompt| {
            prompt.as_ref().map(|p| UpdateOffer {
                version: p.version.clone(),
                notes: p.notes.clone(),
                can_install: p.can_install,
                automatic: p.automatic,
            })
        })
    }

    /// Save the preference used by future quiet checks.
    pub fn set_automatic(enabled: bool, _cx: &mut ModuleCx) {
        if let Some(prompt) = global::<Option<UpdatePrompt>>().get_untracked() {
            prompt.set_automatic(enabled);
        }
    }

    /// Open the download page for installations that cannot update in place.
    pub async fn open_page() -> bool {
        match global::<Option<UpdatePrompt>>().get_untracked() {
            Some(prompt) => prompt.open_url().await,
            None => false,
        }
    }

    /// Release the offer, optionally skipping the exact version shown.
    pub fn dismiss(skip: bool, _cx: &mut ModuleCx) {
        global::<Option<UpdatePrompt>>().update(|current| {
            if let Some(prompt) = current.take()
                && skip
            {
                prompt.skip();
            }
        });
    }
}
