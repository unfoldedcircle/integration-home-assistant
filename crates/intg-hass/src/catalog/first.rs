// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The first states of the subscription to the used entities, while they wait to be converted.

use ha_client::EntityState;

/// The states Home Assistant sent first for a subscription: those of the entities the Remotes use, or
/// of all.
///
/// On a first connection they wait for the display information. What Home Assistant reports
/// meanwhile is added to them, so that no state is given that is older than a change.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct First {
    pub(crate) states: Vec<EntityState>,
    /// The named entities Home Assistant does not have.
    pub(crate) missing: Vec<String>,
    /// These are all entities of Home Assistant.
    pub(crate) whole: bool,
}

impl First {
    /// An entity is new, or has changed since.
    pub(crate) fn changed(&mut self, entity: EntityState) {
        let id = &entity.entity_id;
        self.missing.retain(|missing| missing != id);
        match self.states.iter_mut().find(|state| state.entity_id == *id) {
            Some(state) => *state = entity,
            None => self.states.push(entity),
        }
    }

    /// An entity is gone since.
    pub(crate) fn removed(&mut self, entity_id: &str) {
        self.states.retain(|state| state.entity_id != entity_id);
        // Of all entities, one that is not among the states is gone anyway.
        if !self.whole && !self.missing.iter().any(|missing| missing == entity_id) {
            self.missing.push(entity_id.to_owned());
        }
    }

    /// The identifiers these are the states of: an entity with one of them that has no state here is
    /// not in Home Assistant.
    pub(crate) fn named(&self) -> impl Iterator<Item = &String> {
        let states = self.states.iter().map(|state| &state.entity_id);
        states.chain(&self.missing)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    fn first(whole: bool) -> First {
        First {
            states: vec![
                state("light.kitchen", "off", json!({"brightness": 10})),
                state("switch.desk_lamp", "off", json!({})),
            ],
            missing: vec!["light.hallway".to_owned()],
            whole,
        }
    }

    fn states(first: &First) -> Vec<(&str, &str)> {
        let states = first.states.iter();
        states
            .map(|state| (state.entity_id.as_str(), state.state.as_str()))
            .collect()
    }

    #[test]
    fn a_change_replaces_the_older_state() {
        let mut first = first(false);
        first.changed(state("light.kitchen", "on", json!({})));
        assert_eq!(
            states(&first),
            [("light.kitchen", "on"), ("switch.desk_lamp", "off")]
        );
        assert_eq!(
            first.states[0].attributes,
            json!({}).as_object().cloned().expect("an object")
        );
        assert_eq!(first.missing, ["light.hallway"]);
    }

    #[test]
    fn an_entity_that_is_added_is_not_missing_any_more() {
        let mut first = first(false);
        first.changed(state("light.hallway", "on", json!({})));
        assert_eq!(states(&first).last(), Some(&("light.hallway", "on")));
        assert_eq!(first.missing, [""; 0]);
        let named: Vec<_> = first.named().collect();
        assert_eq!(
            named,
            ["light.kitchen", "switch.desk_lamp", "light.hallway"]
        );
    }

    #[test]
    fn an_entity_that_is_removed_is_named_as_missing() {
        let mut first = first(false);
        first.removed("switch.desk_lamp");
        first.removed("switch.desk_lamp");
        assert_eq!(states(&first), [("light.kitchen", "off")]);
        assert_eq!(first.missing, ["light.hallway", "switch.desk_lamp"]);
        // It comes back.
        first.changed(state("switch.desk_lamp", "on", json!({})));
        assert_eq!(first.missing, ["light.hallway"]);
        assert_eq!(states(&first).last(), Some(&("switch.desk_lamp", "on")));
    }

    #[test]
    fn of_all_entities_one_that_is_removed_is_only_left_out() {
        let mut first = first(true);
        first.missing.clear();
        first.removed("switch.desk_lamp");
        assert_eq!(states(&first), [("light.kitchen", "off")]);
        assert_eq!(first.missing, [""; 0]);
    }
}
