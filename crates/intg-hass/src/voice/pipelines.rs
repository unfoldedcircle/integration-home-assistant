// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The Assist pipelines of Home Assistant, as the profiles of one voice assistant.

use std::time::Duration;

use ha_client::{Fields, HaClient};
use serde_json::Value;
use tracing::warn;
use ucr_integration::Text;
use ucr_integration::entity::{Entity, VoiceAssistant, VoiceAssistantFeature, VoiceAssistantState};
use ucr_integration::voice::{AudioConfig, SampleFormat, VoiceProfile};

/// The identifier of the voice assistant.
pub(crate) const ASSISTANT: &str = "assist";

/// How long the request may take. A request of a Remote is answered after 5 seconds in any case, and
/// the states are read after this.
const LIMIT: Duration = Duration::from_secs(3);

/// The longest name of a profile in the Integration API.
const MAX_NAME: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Pipeline {
    id: String,
    name: String,
    language: String,
    speaks: bool,
}

/// The pipelines that understand speech.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Pipelines {
    all: Vec<Pipeline>,
    preferred: Option<String>,
}

impl Pipelines {
    /// Reads them from Home Assistant. `None` if that is not possible.
    pub(crate) async fn read(client: HaClient) -> Option<Self> {
        let list = client.request("assist_pipeline/pipeline/list", Fields::new(), LIMIT);
        match list.await {
            Ok(list) => Some(Self::parse(&list)),
            Err(error) => {
                warn!(%error, "cannot read the Assist pipelines of Home Assistant");
                None
            }
        }
    }

    fn parse(list: &Value) -> Self {
        let pipelines = list["pipelines"].as_array().into_iter().flatten();
        let read = |pipeline: &Value| {
            let text = |key: &str| pipeline[key].as_str().filter(|text| !text.is_empty());
            text("stt_engine")?;
            let id = text("id")?;
            Some(Pipeline {
                id: id.to_owned(),
                name: text("name").unwrap_or(id).chars().take(MAX_NAME).collect(),
                language: text("language").unwrap_or_default().to_owned(),
                speaks: !pipeline["tts_engine"].is_null(),
            })
        };
        let all: Vec<Pipeline> = pipelines.filter_map(read).collect();
        let preferred = list["preferred_pipeline"].as_str();
        let preferred = preferred.filter(|id| all.iter().any(|pipeline| pipeline.id == *id));
        Self {
            preferred: preferred.map(str::to_owned),
            all,
        }
    }

    /// The voice assistant with a profile for each pipeline. `None` without a pipeline.
    pub(crate) fn entity(&self, name: &Text) -> Option<Entity<VoiceAssistant>> {
        if self.all.is_empty() {
            return None;
        }
        let preferred = self.preferred.as_ref();
        let preferred = preferred.and_then(|id| self.all.iter().find(|p| p.id == *id));
        let profiles = self.all.iter().map(|pipeline| {
            VoiceProfile::new(&pipeline.id, &pipeline.name)
                .language(&pipeline.language)
                .features(features(pipeline.speaks))
        });
        let entity = VoiceAssistant::entity(ASSISTANT, name.clone())
            .with_icon("uc:microphone")
            .with_features(features(preferred.is_some_and(|pipeline| pipeline.speaks)))
            .with_audio(AudioConfig::new(1, 16000, SampleFormat::I16))
            .with_profiles(profiles)
            .with_attributes(VoiceAssistantState::On);
        Some(match preferred {
            Some(pipeline) => entity.with_preferred_profile(&pipeline.id),
            None => entity,
        })
    }
}

fn features(speaks: bool) -> Vec<VoiceAssistantFeature> {
    let mut features = vec![
        VoiceAssistantFeature::Transcription,
        VoiceAssistantFeature::ResponseText,
    ];
    if speaks {
        features.push(VoiceAssistantFeature::ResponseSpeech);
    }
    features
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn pipeline(id: &str, name: &str, stt: Option<&str>, tts: Option<&str>) -> Value {
        json!({"id": id, "name": name, "language": "en", "stt_engine": stt, "tts_engine": tts})
    }

    #[test]
    fn only_pipelines_that_understand_speech_are_used() {
        let list = json!({
            "pipelines": [
                pipeline("a", "Text", None, Some("tts")),
                pipeline("b", "Empty", Some(""), None),
                pipeline("c", "Speech", Some("stt"), None),
            ],
            "preferred_pipeline": "a",
        });
        let read = Pipelines::parse(&list);
        let ids: Vec<_> = read.all.iter().map(|pipeline| &pipeline.id).collect();
        assert_eq!(ids, ["c"]);
        assert_eq!(read.preferred, None);
        assert!(read.entity(&"Assist".into()).is_some());

        let none = json!({"pipelines": [], "preferred_pipeline": null});
        for list in [none, json!(null)] {
            assert!(Pipelines::parse(&list).entity(&"Assist".into()).is_none());
        }
    }

    #[test]
    fn a_name_the_sdk_would_refuse_is_replaced() {
        let long = "ä".repeat(60);
        let list = json!({"pipelines": [
            pipeline("a", &long, Some("stt"), None),
            pipeline("b", "", Some("stt"), None),
        ]});
        let read = Pipelines::parse(&list);
        assert_eq!(read.all[0].name, "ä".repeat(50));
        assert_eq!(read.all[1].name, "b");
    }
}
