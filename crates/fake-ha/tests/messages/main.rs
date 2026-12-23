// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Every message of the simulation, seen by a plain WebSocket client. The tests compare whole
//! messages, not only what the driver reads.

mod client;
mod component;
mod entities;
mod faults;
mod media;
mod server;
mod voice;
