// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Covers: blinds, curtains, garage doors.

use ha_client::{EntityState, Fields};
use serde_json::Value;
use ucr_integration::entity::{
    CommandError, CommandHandler, Cover, CoverCommand, CoverDeviceClass, CoverFeature, CoverState,
    CoverUpdate, Entity, EntityHandle,
};

use super::{Commands, LeftOut, name, supported_features};

// https://developers.home-assistant.io/docs/core/entity/cover#supported-features
const FEATURES: [(u64, CoverFeature); 4] = [
    (1, CoverFeature::Open),
    (2, CoverFeature::Close),
    (8, CoverFeature::Stop),
    (4, CoverFeature::Position),
];

pub(super) fn convert(entity: &EntityState) -> Result<Entity<Cover>, LeftOut> {
    let supported = supported_features(&entity.attributes);
    let features = FEATURES.into_iter().filter(|(bit, _)| supported & bit != 0);
    let cover = Cover::entity(&entity.entity_id, name(entity))
        .with_features(features.map(|(_, feature)| feature))
        .with_attributes(attributes(entity)?);
    let class = entity
        .attributes
        .get("device_class")
        .and_then(Value::as_str);
    let class = match class {
        Some("blind") => CoverDeviceClass::Blind,
        Some("curtain") => CoverDeviceClass::Curtain,
        Some("door") => CoverDeviceClass::Door,
        Some("garage") => CoverDeviceClass::Garage,
        Some("gate") => CoverDeviceClass::Gate,
        Some("shade") => CoverDeviceClass::Shade,
        Some("window") => CoverDeviceClass::Window,
        _ => return Ok(cover),
    };
    Ok(cover.with_device_class(class))
}

/// What Home Assistant does not give is left out: the cover keeps what it had.
fn attributes(entity: &EntityState) -> Result<CoverUpdate, LeftOut> {
    let mut update = CoverUpdate::new().state(match entity.state.as_str() {
        "open" => CoverState::Open,
        "opening" => CoverState::Opening,
        "closed" => CoverState::Closed,
        "closing" => CoverState::Closing,
        "unavailable" => CoverState::Unavailable,
        "unknown" => CoverState::Unknown,
        other => return Err(LeftOut(format!("unknown state: {other}"))),
    });
    if let Some(position) = percent(&entity.attributes, "current_position") {
        update = update.position(position);
    }
    if let Some(position) = percent(&entity.attributes, "current_tilt_position") {
        update = update.tilt_position(position);
    }
    Ok(update)
}

fn percent(attributes: &Fields, key: &str) -> Option<u8> {
    let value = attributes.get(key)?.as_u64()?;
    u8::try_from(value).ok().filter(|percent| *percent <= 100)
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Cover> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Cover>,
        command: CoverCommand,
    ) -> Result<(), CommandError> {
        let (service, data) = match command {
            CoverCommand::Open => ("open_cover", None),
            CoverCommand::Close => ("close_cover", None),
            CoverCommand::Stop => ("stop_cover", None),
            CoverCommand::Position(position) => {
                let data = Fields::from_iter([("position".into(), position.into())]);
                ("set_cover_position", Some(data))
            }
            other => return Err(CommandError::NotImplemented(other.name().into())),
        };
        self.0.call(entity.id(), service, data).await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    fn definition(attributes: Value) -> Value {
        let cover = convert(&state("cover.a", "open", attributes));
        cover.expect("a cover").definition()
    }

    #[test]
    fn the_features_follow_the_supported_features() {
        for (supported, expected) in [
            (json!(11), json!(["open", "close", "stop"])),
            (json!(255), json!(["open", "close", "stop", "position"])),
            (json!(240), json!([])),
            (json!("11"), json!([])),
            (Value::Null, json!([])),
        ] {
            let cover = definition(json!({"supported_features": supported}));
            assert_eq!(cover["features"], expected, "{supported}");
            assert_eq!(cover.get("options"), None);
        }
    }

    #[test]
    fn seven_device_classes_are_kept() {
        let class =
            |class: &str| definition(json!({"device_class": class}))["device_class"].clone();
        for known in [
            "blind", "curtain", "door", "garage", "gate", "shade", "window",
        ] {
            assert_eq!(class(known), known);
        }
        for other in ["awning", "damper", "shutter", ""] {
            assert_eq!(class(other), Value::Null);
        }
    }

    #[test]
    fn the_state_and_the_positions_are_reported() {
        let read = |value: &str, given: Value| attributes(&state("cover.a", value, given));
        for (value, expected) in [
            ("open", CoverState::Open),
            ("opening", CoverState::Opening),
            ("closed", CoverState::Closed),
            ("closing", CoverState::Closing),
            ("unavailable", CoverState::Unavailable),
            ("unknown", CoverState::Unknown),
        ] {
            assert_eq!(read(value, json!({})), Ok(expected.into()));
        }
        assert!(read("on", json!({})).is_err());
        let open = CoverUpdate::from(CoverState::Open);
        let given = json!({"current_position": 80, "current_tilt_position": 60});
        let expected = open.clone().position(80).tilt_position(60);
        assert_eq!(read("open", given), Ok(expected));
        for other in [json!(150), json!(-1), json!(5.5), Value::Null] {
            let given = json!({"current_position": other, "current_tilt_position": other});
            assert_eq!(read("open", given), Ok(open.clone()));
        }
    }
}
