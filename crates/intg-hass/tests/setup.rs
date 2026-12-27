// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The setup, with a simulated Remote that answers its pages.

mod common;

use std::net::Ipv4Addr;
use std::time::Duration;

use common::{
    Driver, INFO, SWITCH, TOKEN, available_ids, command, count, event, handled,
    hold_missing_component, refused, states, subscribe, switch_on,
};
use fake_ha::{Activity, FakeHa};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use ucr_integration_testing::{SetupPage, SetupResult, TestRemote};

const PAGE: &str = "Home Assistant settings";
const EXPERT_PAGE: &str = "Expert configuration";

fn normal() -> Value {
    json!({"expert": "false"})
}

fn expert() -> Value {
    json!({"expert": "true"})
}

fn message(page: &SetupPage) -> &str {
    page.error_message().expect("a reason")
}

/// The value of a field, whatever its type.
fn value(page: &SetupPage, id: &str) -> Value {
    let field = page.field(id).unwrap_or_else(|| panic!("no field {id}"));
    let field = field["field"].as_object().expect("an object");
    field.values().next().expect("a type")["value"].clone()
}

fn label<'a>(page: &'a SetupPage, id: &str) -> &'a str {
    let field = page.field(id).unwrap_or_else(|| panic!("no field {id}"));
    field["label"]["en"].as_str().expect("a label")
}

/// A driver that needs a setup.
async fn new_driver(ha: &FakeHa) -> Driver {
    Driver::with(ha, "", |_| {}).await
}

/// Waits for a connection, whose login has no answer yet.
async fn opened(ha: &FakeHa) {
    ha.expect("a connection", |entry| entry.activity == Activity::Opened)
        .await;
}

/// The driver gets its crypto provider from the program.
fn install_crypto_provider() {
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    // Another test can have done it.
    let _ = provider.install_default();
}

/// Runs a setup without the expert page to its end.
async fn set_up(remote: &mut TestRemote, answer: Value) {
    let mut setup = remote.start_setup(false, normal()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    setup.answer(answer).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);
}

/// Answers the first page with this address, for which the check has to fail. Returns the page that
/// is shown then.
async fn failed_check(driver: &Driver, url: &str) -> SetupPage {
    // Longer than the check can take here.
    let remote = TestRemote::builder(driver.address).timeout(Duration::from_secs(10));
    let mut remote = remote.connect().await.expect("connected");
    let mut setup = remote.start_setup(true, normal()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    let answer = json!({"url": url, "token": "entered-token"});
    setup.answer(answer).await.expect("accepted");
    let page = setup.expect_page(PAGE).await.expect("the page again");
    assert_eq!(value(&page, "save_anyway"), json!(false));
    assert_eq!(driver.tokens.stored(), None, "nothing is stored");
    assert!(!page.raw().to_string().contains("entered-token"));
    page
}

#[tokio::test]
async fn a_first_setup_makes_the_driver_usable() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    let driver = new_driver(&ha).await;
    let mut remote = driver.remote().await;
    let answer = remote.request("get_available_entities", None).await;
    assert_eq!(answer.expect("an answer")["code"], 503);

    let mut setup = remote.start_setup(false, normal()).await.expect("a setup");
    let page = setup.expect_page(PAGE).await.expect("the page");
    assert_eq!(page.field_ids(), ["info", "url", "token"]);
    assert_eq!(value(&page, "url"), ha.url());
    assert_eq!(value(&page, "token"), Value::Null);
    let first = "Long lived access token - not yet configured!";
    assert_eq!(label(&page, "token"), first);

    let answer = json!({"url": ha.url(), "token": " \n"});
    setup.answer(answer).await.expect("accepted");
    let page = setup.expect_page(PAGE).await.expect("the page again");
    assert_eq!(message(&page), "Enter an access token.");
    assert_eq!(page.field_ids(), ["info", "url", "token"]);

    let answer = json!({"url": ha.url(), "token": format!("{TOKEN}\n")});
    setup.answer(answer).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);

    let stored = driver.tokens.stored().expect("stored");
    assert_eq!(stored["url"], ha.url());
    assert_eq!(stored["token"], TOKEN);
    assert_eq!(stored["connection_timeout"], 6);
    // The connection can be used at the end of the setup.
    assert!(driver.home_assistant.client().is_some());
    assert!(
        available_ids(&mut remote)
            .await
            .contains(&SWITCH.to_owned())
    );
}

#[tokio::test]
async fn the_check_is_no_connection_of_the_remote_for_the_component() {
    const CONFIGURE: &str = "unfoldedcircle/event/configure/subscribe";
    let ha = FakeHa::builder().component().start().await;
    let driver = new_driver(&ha).await;
    let mut remote = driver.remote().await;
    set_up(&mut remote, json!({"url": ha.url(), "token": TOKEN})).await;
    assert_eq!(count(&ha, &Activity::Authenticated), 2);
    ha.expect_message(CONFIGURE).await;
    assert_eq!(ha.messages(CONFIGURE).len(), 1);
}

#[tokio::test]
async fn a_wrong_token_is_reported_and_the_connection_in_use_stays() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    available_ids(&mut remote).await;

    let mut setup = remote.start_setup(true, normal()).await.expect("a setup");
    let page = setup.expect_page(PAGE).await.expect("the page");
    let keep = "Long lived access token (empty: old token)";
    assert_eq!(label(&page, "token"), keep);
    let answer = json!({"url": ha.url(), "token": "wrong-token"});
    setup.answer(answer).await.expect("accepted");
    let page = setup.expect_page(PAGE).await.expect("the page again");
    let rejected = "Home Assistant does not accept the access token.";
    assert_eq!(message(&page), rejected);
    assert_eq!(value(&page, "url"), ha.url());
    assert!(!page.raw().to_string().contains("wrong-token"));
    assert_eq!(value(&page, "save_anyway"), json!(false));
    setup.abort().await.expect("sent");

    assert_eq!(driver.tokens.stored(), None);
    let answer = remote.request("entity_command", switch_on()).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
    // The one in use and the check.
    assert_eq!(count(&ha, &Activity::Opened), 2);
}

#[tokio::test]
async fn a_server_that_is_not_there_is_reported_with_its_address() {
    let ha = FakeHa::start().await;
    let driver = new_driver(&ha).await;
    let page = failed_check(&driver, "me:pass@127.0.0.1:1/api/websocket?a=b").await;
    let expected = "ws://127.0.0.1:1/api/websocket cannot be reached. ";
    assert!(message(&page).starts_with(expected), "{}", message(&page));
}

#[tokio::test]
async fn a_server_that_is_not_home_assistant_is_reported() {
    let web = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await;
    let web = web.expect("a port");
    let address = web.local_addr().expect("an address");
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = web.accept().await {
            let _ = stream.read(&mut [0; 4096]).await;
            let answer = b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n";
            let _ = stream.write_all(answer).await;
        }
    });
    let ha = FakeHa::start().await;
    let driver = new_driver(&ha).await;
    let page = failed_check(&driver, &address.to_string()).await;
    let expected = format!("ws://{address}/ answers, but not as the WebSocket API");
    assert!(message(&page).starts_with(&expected), "{}", message(&page));
}

#[tokio::test]
async fn a_server_that_does_not_answer_is_reported() {
    let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await;
    let silent = silent.expect("a port");
    let address = silent.local_addr().expect("an address");
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, "", |connection| {
        connection.connection_timeout = 3;
        connection.request_timeout = 3;
    })
    .await;
    let page = failed_check(&driver, &address.to_string()).await;
    let expected = format!("No answer from ws://{address}/. ");
    assert!(message(&page).starts_with(&expected), "{}", message(&page));
}

#[tokio::test]
async fn a_certificate_that_is_not_trusted_can_be_accepted_on_the_expert_page() {
    install_crypto_provider();
    let ha = FakeHa::builder().tls().start().await;
    let driver = new_driver(&ha).await;
    let mut remote = driver.remote().await;
    let mut setup = remote.start_setup(false, expert()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    let answer = json!({"url": ha.url(), "token": TOKEN});
    setup.answer(answer).await.expect("accepted");
    let page = setup.expect_page(EXPERT_PAGE).await;
    let page = page.expect("the expert page");
    assert_eq!(value(&page, "disable_cert_validation"), json!(false));
    setup.answer(json!({})).await.expect("accepted");
    let page = setup.expect_page(PAGE).await.expect("the page again");
    assert!(message(&page).starts_with("No secure connection to wss://"));

    // The token entered before is kept.
    setup.answer(json!({"token": ""})).await.expect("accepted");
    setup.expect_page(EXPERT_PAGE).await.expect("the page");
    let accept = json!({"disable_cert_validation": "true"});
    setup.answer(accept).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);
    let stored = driver.tokens.stored().expect("stored");
    assert_eq!(stored["disable_cert_validation"], true);
}

#[tokio::test]
async fn the_expert_page_has_the_settings_with_their_ranges() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, TOKEN, |c| c.request_timeout = 10).await;
    let mut remote = driver.remote().await;
    let mut setup = remote.start_setup(true, expert()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    setup.answer(json!({})).await.expect("accepted");
    let page = setup.expect_page(EXPERT_PAGE).await.expect("the page");
    let number = |id: &str| {
        let field = page.field(id).expect("a field");
        let number = &field["field"]["number"];
        let part = |name: &str| number[name].as_f64().expect("a number");
        (part("value"), part("min"), part("max"))
    };
    let numbers = [
        ("connection_timeout", (6.0, 3.0, 30.0)),
        ("request_timeout", (10.0, 3.0, 30.0)),
        ("max_frame_size_kb", (5120.0, 1024.0, 16384.0)),
        ("reconnect.duration_ms", (100.0, 100.0, 600_000.0)),
        // 200 is in effect, which cannot be entered.
        ("reconnect.duration_max_ms", (1000.0, 1000.0, 600_000.0)),
        ("reconnect.backoff_factor", (1.5, 1.0, 10.0)),
        ("heartbeat_interval", (20.0, 0.0, 60.0)),
        ("heartbeat_timeout", (40.0, 6.0, 300.0)),
    ];
    for (id, expected) in numbers {
        assert_eq!(number(id), expected, "{id}");
    }
    let switches = ["ping_frames", "disable_cert_validation"];
    let ids = numbers.iter().map(|(id, _)| *id).chain(switches);
    assert_eq!(page.field_ids(), ids.collect::<Vec<_>>());
    let factor = page.field("reconnect.backoff_factor").expect("a field");
    assert_eq!(factor["field"]["number"]["decimals"], 1);

    // The value of the user is shown again.
    let long = json!({"request_timeout": "60", "ping_frames": "true"});
    setup.answer(long).await.expect("accepted");
    let page = setup
        .expect_page(EXPERT_PAGE)
        .await
        .expect("the page again");
    let expected = "Request timeout in seconds: Enter a number from 3 to 30.";
    assert_eq!(message(&page), expected);
    assert_eq!(value(&page, "request_timeout"), json!(60));
    assert_eq!(value(&page, "ping_frames"), json!(true));
}

#[tokio::test]
async fn expert_settings_are_kept_when_they_are_saved_without_a_connection() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    ha.refuse_connections(true);
    let mut remote = driver.remote().await;
    let mut setup = remote.start_setup(true, expert()).await.expect("a setup");
    let page = setup.expect_page(PAGE).await.expect("the page");
    assert!(page.field("save_anyway").is_none());
    // It is not taken from a page that does not have it.
    let answer = json!({"save_anyway": "true"});
    setup.answer(answer).await.expect("accepted");
    setup.expect_page(EXPERT_PAGE).await.expect("the page");
    let answer = json!({"request_timeout": "10", "heartbeat_interval": "0", "reconnect.duration_max_ms": "1000"});
    setup.answer(answer).await.expect("accepted");
    setup.expect_page(PAGE).await.expect("the page again");

    // An address that cannot be used is an error all the same.
    let answer = json!({"url": "ftp://x", "save_anyway": "true"});
    setup.answer(answer).await.expect("accepted");
    let page = setup.expect_page(PAGE).await.expect("the page again");
    assert!(message(&page).starts_with("The address has to start with"));
    assert_eq!(value(&page, "url"), "ftp://x");
    assert_eq!(value(&page, "save_anyway"), json!(true));

    let answer = json!({"url": ha.url(), "save_anyway": "true"});
    setup.answer(answer).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);
    let stored = driver.tokens.stored().expect("stored");
    assert_eq!(stored["request_timeout"], 10);
    assert_eq!(stored["heartbeat"]["interval_sec"], 0);
    assert_eq!(stored["token"], TOKEN);
    assert!(driver.home_assistant.client().is_none());

    ha.refuse_connections(false);
    driver.usable().await;
}

#[tokio::test]
async fn a_setup_with_another_server_moves_the_connection() {
    let first = FakeHa::start().await;
    let second = FakeHa::start().await;
    second.set_state(SWITCH, "off", json!({}));
    let driver = Driver::start(&first).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    set_up(&mut remote, json!({"url": second.url(), "token": ""})).await;
    first.expect_end().await;
    assert!(driver.home_assistant.client().is_some());
    assert_eq!(count(&first, &Activity::Opened), 1);
    // The check and the connection.
    assert_eq!(count(&second, &Activity::Authenticated), 2);
    available_ids(&mut remote).await;
    let answer = remote.request("entity_command", switch_on()).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
    second.expect_message("call_service").await;
    assert!(first.messages("call_service").is_empty());
}

#[tokio::test]
async fn a_request_for_the_entities_right_after_the_first_setup_has_all_of_them() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    let driver = new_driver(&ha).await;
    let mut remote = driver.remote().await;
    // The driver knows nothing of the entities when the setup is completed.
    hold_missing_component(&ha);
    let answer = json!({"url": ha.url(), "token": TOKEN});
    set_up(&mut remote, answer).await;
    let request = remote.send_request("get_available_entities", None).await;
    let request = request.expect("sent");
    handled(&mut remote).await;
    assert!(ha.messages("get_states").is_empty());
    ha.release(INFO);
    let answer = remote.expect_response(request).await.expect("an answer");
    assert_eq!(answer["code"], 200, "{answer}");
    let entities = &answer["msg_data"]["available_entities"];
    assert_eq!(entities[0]["entity_id"], SWITCH, "{answer}");
}

#[tokio::test]
async fn a_setup_with_another_server_leaves_no_entity_of_the_one_before() {
    let (first, second) = (FakeHa::start().await, FakeHa::start().await);
    for id in [SWITCH, "switch.first", "switch.unused"] {
        first.set_state(id, "off", json!({}));
    }
    second.set_state(SWITCH, "on", json!({}));
    second.set_state("switch.second", "off", json!({}));
    let driver = Driver::start(&first).await;
    let mut remote = driver.remote().await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH, "switch.first"]).await;
    assert_eq!(states(&mut remote).await.len(), 2);

    set_up(&mut remote, json!({"url": second.url(), "token": ""})).await;
    let expected = [(SWITCH.to_owned(), "ON".to_owned())];
    assert_eq!(states(&mut remote).await, expected);
    let offered = available_ids(&mut remote).await;
    assert_eq!(offered, [SWITCH, "switch.second"]);
}

const LIGHT: &str = "light.desk";
const NUMBER: &str = "input_number.volume";

/// A Remote that uses a light and a number. Their commands need what Home Assistant gave of them: the
/// range of the colour temperature, and the value with its step.
async fn light_and_number(ha: &FakeHa) -> (Driver, TestRemote) {
    let range = json!({"min_color_temp_kelvin": 2200, "max_color_temp_kelvin": 4000});
    ha.set_state(LIGHT, "on", range);
    ha.set_state(NUMBER, "50", json!({"min": 0, "max": 100, "step": 5}));
    let driver = Driver::start(ha).await;
    let mut remote = driver.remote().await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[LIGHT, NUMBER]).await;
    assert_eq!(states(&mut remote).await.len(), 2);
    (driver, remote)
}

/// The next connections get neither the states nor the display list.
fn read_nothing_from_now_on(ha: &FakeHa) {
    ha.hold("subscribe_entities");
    ha.hold("config/entity_registry/list_for_display");
}

/// The coldest white of the light and a step of the number, on a connection that has read nothing
/// of them so far.
async fn commands_use_what_was_known_before(ha: &FakeHa, remote: &mut TestRemote) {
    let coldest = json!({"entity_type": "light", "entity_id": LIGHT, "cmd_id": "on", "params": {"color_temperature": 0}});
    let answer = remote.request("entity_command", Some(coldest)).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
    let call = ha.expect_message("call_service").await;
    assert_eq!(call["service_data"]["color_temp_kelvin"], 4000);
    // Without its value there is nothing to step from.
    let step = command("number", NUMBER, "increment");
    let answer = remote.request("entity_command", step).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
    assert_eq!(ha.messages("get_states").len(), 1);
}

#[tokio::test]
async fn a_repeated_setup_keeps_what_the_commands_need() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = light_and_number(&ha).await;
    read_nothing_from_now_on(&ha);
    // The same Home Assistant again.
    set_up(&mut remote, json!({"url": ha.url(), "token": ""})).await;
    commands_use_what_was_known_before(&ha, &mut remote).await;
}

#[tokio::test]
async fn a_standby_keeps_what_the_commands_need() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = light_and_number(&ha).await;
    read_nothing_from_now_on(&ha);
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    event(&mut remote, "exit_standby").await;
    commands_use_what_was_known_before(&ha, &mut remote).await;
}

#[tokio::test]
async fn a_setup_helps_after_a_rejected_token() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, "old-token", |_| {}).await;
    let mut remote = driver.remote().await;
    ha.expect("a rejected token", |e| e.activity == Activity::Rejected)
        .await;
    set_up(&mut remote, json!({"url": ha.url(), "token": TOKEN})).await;
    assert!(driver.home_assistant.client().is_some());
}

#[tokio::test]
async fn settings_that_cannot_be_stored_change_nothing() {
    let ha = FakeHa::start().await;
    let other = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    driver.tokens.block_the_file();
    let mut setup = remote.start_setup(true, normal()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    let answer = json!({"url": other.url(), "token": ""});
    setup.answer(answer).await.expect("accepted");
    let page = setup.expect_page(PAGE).await.expect("the page again");
    assert_eq!(message(&page), "The settings could not be stored.");
    assert_eq!(value(&page, "url"), other.url());
    setup.abort().await.expect("sent");
    assert_eq!(driver.home_assistant.settings().url.to_string(), ha.url());
    assert_eq!(count(&ha, &Activity::Opened), 1);
    assert!(driver.home_assistant.client().is_some());
}

#[tokio::test]
async fn connection_data_of_the_remote_leaves_nothing_to_fill_in() {
    let ha = FakeHa::start().await;
    let driver = new_driver(&ha).await;
    let mut remote = driver.remote().await;
    driver.tokens.provide(TOKEN);
    driver.tokens.provide_address("ws://127.0.0.1:1/");
    let mut setup = remote.start_setup(false, normal()).await.expect("a setup");
    let page = setup.expect_page(PAGE).await.expect("the page");
    assert_eq!(page.field_ids(), ["info", "url"]);
    let url = &page.field("url").expect("a field")["field"]["label"]["value"]["en"];
    assert_eq!(url, "ws://127.0.0.1:1/");
    // The files are read again for each check.
    setup.answer(json!({})).await.expect("accepted");
    let page = setup.expect_page(PAGE).await.expect("the page again");
    assert_eq!(page.field_ids(), ["info", "url", "save_anyway"]);
    driver.tokens.provide_address(&ha.url());
    setup.answer(json!({})).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);
    // They are not settings of the driver.
    let stored = driver.tokens.stored().expect("stored");
    assert_eq!(stored["token"], "");
}

#[tokio::test]
async fn an_abort_ends_the_check_and_stores_nothing() {
    let ha = FakeHa::start().await;
    ha.hold("auth");
    let driver = new_driver(&ha).await;
    let mut remote = driver.remote().await;
    let mut setup = remote.start_setup(false, normal()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    let answer = json!({"url": ha.url(), "token": TOKEN});
    setup.answer(answer).await.expect("accepted");
    opened(&ha).await;
    setup.abort().await.expect("sent");
    ha.expect_end().await;
    ha.release("auth");
    assert_eq!(driver.tokens.stored(), None);
    // Another setup can be started.
    set_up(&mut remote, json!({"url": ha.url(), "token": TOKEN})).await;
}

#[tokio::test]
async fn new_reconnect_delays_are_used_without_a_restart() {
    let ha = FakeHa::start().await;
    // Nobody would wait for the second attempt.
    let driver = Driver::with(&ha, TOKEN, |connection| {
        connection.reconnect.duration_ms = 600_000;
        connection.reconnect.duration_max_ms = 600_000;
    })
    .await;
    ha.refuse_connections(true);
    let mut remote = driver.remote().await;
    refused(&ha).await;
    let mut setup = remote.start_setup(true, expert()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    setup.answer(json!({})).await.expect("accepted");
    setup.expect_page(EXPERT_PAGE).await.expect("the page");
    let delays = json!({"reconnect.duration_ms": "100", "reconnect.duration_max_ms": "1000"});
    setup.answer(delays).await.expect("accepted");
    setup.expect_page(PAGE).await.expect("the page again");
    let answer = json!({"save_anyway": "true"});
    setup.answer(answer).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);
    ha.skip_record();
    refused(&ha).await;
    refused(&ha).await;
    ha.refuse_connections(false);
    driver.usable().await;
}

/// The released driver stores any two delays.
#[tokio::test]
async fn stored_delays_that_do_not_fit_do_not_prevent_a_setup() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, TOKEN, |connection| {
        connection.reconnect.duration_ms = 60_000;
        connection.reconnect.duration_max_ms = 30_000;
    })
    .await;
    let mut remote = driver.remote().await;
    set_up(&mut remote, json!({"url": ha.url(), "token": ""})).await;
    let stored = driver.tokens.stored().expect("stored");
    assert_eq!(stored["reconnect"]["duration_ms"], 60_000);
    assert_eq!(stored["reconnect"]["duration_max_ms"], 30_000);

    // On the page that has them they are an error, and can be corrected.
    let mut setup = remote.start_setup(true, expert()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    setup.answer(json!({})).await.expect("accepted");
    setup.expect_page(EXPERT_PAGE).await.expect("the page");
    let same = json!({"reconnect.duration_ms": "60000", "reconnect.duration_max_ms": "30000"});
    setup.answer(same).await.expect("accepted");
    let page = setup
        .expect_page(EXPERT_PAGE)
        .await
        .expect("the page again");
    assert!(message(&page).contains("reconnect delay"));
    let answer = json!({"reconnect.duration_ms": "1000"});
    setup.answer(answer).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);
}

#[tokio::test]
async fn an_empty_field_after_a_rejected_token_is_the_token_of_before() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    let mut setup = remote.start_setup(true, normal()).await.expect("a setup");
    setup.expect_page(PAGE).await.expect("the page");
    let wrong = json!({"token": "wrong-token"});
    setup.answer(wrong).await.expect("accepted");
    setup.expect_page(PAGE).await.expect("the page again");
    let answer = json!({"token": "", "save_anyway": "true"});
    setup.answer(answer).await.expect("accepted");
    let result = setup.expect_result().await;
    assert_eq!(result.expect("the end"), SetupResult::Completed);
    let stored = driver.tokens.stored().expect("stored");
    assert_eq!(stored["token"], TOKEN);
    driver.usable().await;
}
