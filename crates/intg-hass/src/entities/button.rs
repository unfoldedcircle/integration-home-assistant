// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Buttons, input buttons, scenes and scripts.

use ha_client::EntityState;
use ucr_integration::entity::{
    Button, ButtonCommand, ButtonState, CommandError, CommandHandler, Entity, EntityHandle,
};

use super::{Commands, name, split};

pub(super) fn convert(entity: &EntityState) -> Entity<Button> {
    // Any other state is the time it was pressed last, or whether a script runs.
    let state = match entity.state.as_str() {
        "unavailable" => ButtonState::Unavailable,
        _ => ButtonState::Available,
    };
    Button::entity(&entity.entity_id, name(entity)).with_attributes(state)
}

/// The service that runs it. That of a script has the name of the script.
fn service(entity_id: &str) -> &str {
    match split(entity_id) {
        ("script", name) => name,
        ("scene", _) => "turn_on",
        _ => "press",
    }
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Button> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Button>,
        command: ButtonCommand,
    ) -> Result<(), CommandError> {
        match command {
            ButtonCommand::Push => self.0.call(entity.id(), service(entity.id()), None).await,
            other => Err(CommandError::NotImplemented(other.name().into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    #[test]
    fn a_button_has_the_feature_press_and_nothing_else() {
        let entity = state("scene.a", "unknown", json!({"device_class": "restart"}));
        let expected = json!({
            "entity_id": "scene.a", "entity_type": "button", "name": {"en": "scene.a"}, "features": ["press"],
        });
        assert_eq!(convert(&entity).definition(), expected);
    }

    #[test]
    fn a_script_is_run_by_the_service_of_its_name() {
        assert_eq!(service("script.turn_on_lights"), "turn_on_lights");
        assert_eq!(service("scene.movie_night"), "turn_on");
        assert_eq!(service("button.doorbell_chime"), "press");
        assert_eq!(service("input_button.reset"), "press");
    }
}
