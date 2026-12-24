# Proposal

## Why

The voice assistant is the last thing the driver on the SDK does not have. A user who speaks commands to Home Assistant Assist cannot switch to it. This change (M9 of the
[migration plan](../../../docs/sdk-migration/PLAN.md)) adds it, with the dispositions D-VA-3, D-VA-6, D-VA-8, D-VA-12 to D-VA-14 and D-VA-16.

## What Changes

- **The entity `assist`** with a profile for each Assist pipeline, as today. Its name comes from the catalogs, in the 15 languages of the setup (D-VA-3).
- **A voice command is a voice session of the SDK**: one at a time, reported to the Remote that started it (D-VA-12, D-VA-16).
- **`voice_start` is answered at once.** A run that Home Assistant refuses is reported as an error event (D-VA-6).
- **A session always ends with one event**, `finished` or `error`, also when the connection to Home Assistant is lost (D-VA-13).
- **A Remote that is gone ends the run** while Home Assistant still listens (D-VA-14).
- **A voice command right after the wake-up waits for the connection**, as every other command does.
- **Audio in another format than announced** ends the session with `INVALID_AUDIO` instead of closing the connection of the Remote (D-VA-8).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `voice-assist`: the points above.

## Impact

**Integration API.** The identifier `assist`, the profiles, the features and the audio format stay. The error answers to `voice_start` become events.

**Home Assistant WebSocket API.** The same two requests. New is `unsubscribe_events` for a run that is given up.

**Stored data and upgrades.** Nothing changes. A voice assistant a user has configured on a Remote works as before.

**Dependencies.** None new. The SDK has all that is needed.
