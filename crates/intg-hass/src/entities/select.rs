// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Selects and input selects.

use ha_client::{EntityState, Fields};
use serde_json::Value;
use ucr_integration::entity::{
    CommandError, CommandHandler, Entity, EntityHandle, Select, SelectCommand, SelectState,
    SelectUpdate,
};

use super::{Commands, name};

pub(super) fn convert(entity: &EntityState) -> Entity<Select> {
    Select::entity(&entity.entity_id, name(entity))
        .with_icon("uc:list-dropdown")
        .with_attributes(attributes(entity))
}

/// What Home Assistant does not give is left out: the select keeps what it had.
fn attributes(entity: &EntityState) -> SelectUpdate {
    let options = entity.attributes.get("options").and_then(Value::as_array);
    let options = options.map(|options| options.iter().filter_map(Value::as_str));
    let current = entity.state.as_str();
    let update = SelectUpdate::new();
    let update = match current {
        "unavailable" => update.state(SelectState::Unavailable),
        "unknown" => update.state(SelectState::Unknown),
        _ => {
            let mut options = options.clone().into_iter().flatten();
            let known = options.any(|option| option == current);
            let state = if known {
                SelectState::On
            } else {
                SelectState::Unknown
            };
            update.state(state).current_option(current)
        }
    };
    match options {
        Some(options) => update.options(options),
        None => update,
    }
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Select> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Select>,
        command: SelectCommand,
    ) -> Result<(), CommandError> {
        let service = command.name();
        let data = match command {
            SelectCommand::Option(option) => Some(("option", option.into())),
            SelectCommand::First | SelectCommand::Last => None,
            SelectCommand::Next { cycle, .. } | SelectCommand::Previous { cycle, .. } => {
                Some(("cycle", cycle.into()))
            }
            _ => return Err(CommandError::NotImplemented(service.into())),
        };
        // The commands of a Remote have the names of the services.
        let data = data.map(|(key, value)| Fields::from_iter([(key.to_owned(), value)]));
        self.0.call(entity.id(), service, data).await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    #[test]
    fn a_select_has_an_icon_and_no_features() {
        let select = convert(&state("select.a", "A", json!({"options": ["A"]})));
        let expected = json!({
            "entity_id": "select.a", "entity_type": "select", "name": {"en": "select.a"},
            "icon": "uc:list-dropdown", "features": [],
        });
        assert_eq!(select.definition(), expected);
    }

    #[test]
    fn the_state_tells_whether_the_option_is_in_the_list() {
        let list = SelectUpdate::new().options(["A", "B ü"]);
        for (value, expected) in [
            (
                "B ü",
                list.clone().state(SelectState::On).current_option("B ü"),
            ),
            (
                "C",
                list.clone().state(SelectState::Unknown).current_option("C"),
            ),
            ("unavailable", list.clone().state(SelectState::Unavailable)),
            ("unknown", list.state(SelectState::Unknown)),
        ] {
            let read = attributes(&state("select.a", value, json!({"options": ["A", "B ü"]})));
            assert_eq!(read, expected, "{value}");
        }
        let without = attributes(&state("select.a", "A", json!({})));
        let expected = SelectUpdate::from(SelectState::Unknown).current_option("A");
        assert_eq!(without, expected);
    }
}
