# Differences to test

Where the driver on the SDK behaves differently from the released one, and nobody has confirmed it yet. Each row says how to see the difference on purpose. Test with the released driver first where
that is possible, then with a pre-release `v0.30.0-*`.

What was agreed already is not repeated here: it is in the [changelog](../../CHANGELOG.md) under "Unreleased", and in section 5.1 of the [migration plan](PLAN.md). The checks of the functions themselves
are the open tasks of each change in [openspec/changes](../../openspec/changes), and for archived changes the list of [device checks](DEVICE-CHECKS.md).

**Setup of the tests**: a Remote with the driver, a Home Assistant server that can be restarted, and the log of the driver with `RUST_LOG=info`. The helpers of Home Assistant (*Settings > Devices & services > Helpers*)
are enough for most entities. *Component* is the integration [Unfolded Circle for Home Assistant](https://github.com/JackJPowell/hass-unfoldedcircle).

**Result**: `ok` (the difference stays), `change` (as the released driver), or a note, with the date and the versions.

## Visible in normal use

| ID | Released driver | Driver on the SDK | How to test | Result |
|---|---|---|---|---|
| EC-1 | While Home Assistant restarts, an entity keeps its last state until it is back | It is shown as unavailable until Home Assistant has it again | Show a page with several entities, restart Home Assistant and wait. How long is each unavailable, and do all come back by themselves? With and without the component | ok, 2026-12-27, without the component: the difference stays. See 4.3 in the [device checks](DEVICE-CHECKS.md#entity-catalog) |
| EC-2 | The Remote learns that a button is unavailable when it asks for the states again | It is told at once | Show a page with a button of a device that can be switched off, and switch the device off and on | |
| EC-3 | With the component, on a Remote that uses no entity of Home Assistant yet: after choosing entities in Home Assistant, the next list of available entities has only those, and no voice assistant | It has all entities of Home Assistant, once | See [below](#ec-3-entities-chosen-in-home-assistant) | |
| EB-2 | A thermostat keeps its features until the Remote reads the available entities again | Features and the temperature range follow the thermostat at once, for example the current temperature goes while it is unavailable | Show a thermostat, make it unavailable and available again, and change its mode. Also a thermostat in an activity | |
| EB-3 | A mode with a temperature: Home Assistant refuses the call, the mode does not change | The mode is set, then the temperature | Send the command `hvac_mode` with the mode `HEAT` and a temperature to a thermostat that is off, for example with the Core-API | |
| EV-2 | A changed range of a number is used after the next reading of the available entities | It is used at once | Show an input number as a slider, and change its minimum and maximum in Home Assistant, also while a finger is on the slider | |
| CL-3 | After a lost connection the first attempt follows after 1 second, and the entities are unavailable at once | The first attempt follows at once. The entities stay as they are until it has failed, which can take 6 seconds with a host that does not answer | Interrupt the network of Home Assistant for 2 seconds, then for 30 seconds, then restart Home Assistant | |
| FE-1 | Without the component: after a wake-up the states of all entities of Home Assistant are read | Only those of the used entities, with `subscribe_entities` ([follow-used-entities](../../openspec/changes/follow-used-entities/proposal.md)) | A Home Assistant with more than 500 entities. Put the Remote into standby, change some used entities, and wake it. How long until the states are right? Is every used entity right, also one that was removed during the standby? The log with `UC_HASS_MSG_TRACING=all` and the log level `debug` has no `get_states` | |
| FE-2 | A new or removed entity that no Remote uses is seen when the list of available entities is read again | The same without the component. With that request the Remote is also told that it is new or gone | Without the component, while the Remote is awake: add a helper in Home Assistant and remove another one, both not used. Nothing happens on the Remote. Reload the available entities in the web configurator: is the new one there and the removed one gone? | |
| FE-3 | A display precision changed during a standby is used with the first states after it | Without the component the states can have the old precision for a moment, then the new one | Show a sensor with decimal places. Put the Remote into standby, change the display precision in Home Assistant, and wake the Remote. Is the old number of places seen, and how long? | |
| FE-4 | A command that wakes the Remote can fail, since the driver is not connected yet | It is sent once Home Assistant has accepted the token, before the states are there | Put the Remote into standby and wake it with the button of an entity, several times. Is each command carried out, and how long does it take? With and without the component | |
| FE-5 | A Home Assistant older than 2022.4 can be used without the component | The connection ends with an error in the log once a Remote uses an entity | External driver, a Home Assistant 2022.3 without the component (container image), and a Remote that uses an entity of it. What does the Remote show, and does the log name the version and 2022.4? | |

## New in the driver on the SDK

| ID | Released driver | Driver on the SDK | How to test | Result |
|---|---|---|---|---|
| SG | Players that can be grouped have no group features | They have `grouping`, those of Music Assistant also `group_volume`, `group_mute` and `transfer_playback` ([speaker-groups](../../openspec/changes/archive/2026-12-27-speaker-groups/proposal.md)) | The [device checks](DEVICE-CHECKS.md#speaker-groups) of the change. They need a Remote with a firmware that supports groups | |

## Only with two Remotes or a slow server

| ID | Released driver | Driver on the SDK | How to test | Result |
|---|---|---|---|---|
| EV-5 | Translated sensor values have the language of the Remote that answered last | The language of the Remote that is awake and connected last | An external driver with two Remotes in different languages, and a sensor with translated values such as the state of a vacuum cleaner. Wake one after the other | |
| EV-4 | Home Assistant has 5 seconds for the display precisions of the sensors, and 5 more for each request for texts | 3 seconds in all. Then the entities are offered without new precisions and texts | Only with a server that is slow at that moment, for example right after its start: do sensors have their decimal places? | |
| VA-6 | Home Assistant has 5 seconds for the Assist pipelines | 3 seconds, at the same time as EV-4. Then the voice assistant is offered with the pipelines read before, or not at all | As EV-4: is the voice assistant there right after Home Assistant has started? | |

## Not expected to be noticed

| ID | Released driver | Driver on the SDK | How to test | Result |
|---|---|---|---|---|
| EB-4 | A climate entity has the attribute `fan_mode` | It has not: the SDK does not know the attribute, which the Integration API marks as planned | Compare the screen of an air conditioner with fan modes. The Remote shows nothing of it today | |
| CL-6 | With stored settings a connection cannot be started with, the driver waits until a Remote asks to connect | It looks again after each delay, with an error in the log each time | External driver: set `max_frame_size_kb` to 0 in the stored file and start the driver. Then correct it in the setup | |
| EC-5 | An entity whose state cannot be converted keeps its last state | It is unavailable until the state can be converted | No such entity is known. The log would have "the entity cannot be converted" | |
| EV-6 | A unit of a sensor that is no text is passed on | The sensor has no unit | No such sensor is known | |

## Fixed, to be confirmed

| ID | What | How to test | Result |
|---|---|---|---|
| L1 | A voice command that wakes the Remote could fail when it was read together with the wake-up. Found by reading the code, never seen. Fixed in the SDK ([#248](https://github.com/unfoldedcircle/integration-rust-sdk/issues/248)) | Wake the Remote with the voice button and speak, several times, after a short and a long standby | |

## EC-3, entities chosen in Home Assistant

This concerns only users of the component. With it, a user can choose the entities for a Remote in Home Assistant instead of in the web configurator.

1. The user opens the options of the component in Home Assistant, selects entities and saves.
2. The component sends a list to the driver: the entities the Remote uses, those chosen earlier, and the new ones.
3. The Remote asks the driver for the available entities. The component does so itself, to add the new ones to the Remote.
4. This one request is answered with the list of step 2, without asking Home Assistant. The next request is answered from Home Assistant again.

The difference is in step 4, and only while the Remote uses no entity of Home Assistant yet. Then the component gives the driver all entities until some are chosen. Example with 500 entities, of which the user chooses 3:

| | Released driver | Driver on the SDK |
|---|---|---|
| Before | 500 entities | 500 entities |
| First list after saving | 3 entities | 500 entities, with the 3 chosen ones among them |
| Later, when the Remote uses the 3 | 3 entities, and the voice assistant | The same |

If the Remote uses entities already, the component gives the driver only the used and the chosen ones at any time, and both drivers have the same entities. Only the voice assistant is missing in the first list of the
released driver.

The driver on the SDK does not take entities back at this moment, because an entity in use that is missing in the list would become unavailable on the Remote. The component (2.3.6) sends the entities in use as well, so
this is only a precaution.

**How to test**: on a Remote without entities of Home Assistant, choose three in the options of the component. Once let the component add them to the Remote, and once not. Repeat it on a Remote that uses some already. Then open the entity list of the integration in the web configurator, and reload it.
Are the new entities there, are they added to the Remote, and do the entities in use stay available?
