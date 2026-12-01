use runlark_protocol::{
    ApplicationErrorData, ApplicationErrorKind, ClientNotification, ClientRequest, CommandId,
    CommandReceipt, Message, Response, Secret,
};

#[test]
fn secret_redacts_debug_and_display_while_serialising_plain_string() {
    let secret = Secret::from("tok");
    assert_eq!(format!("{secret:?}"), "[redacted]");
    assert_eq!(format!("{secret}"), "[redacted]");
    assert_eq!(secret.expose(), "tok");

    let wire = br#""tok""#;
    let parsed: Secret = serde_json::from_slice(wire).expect("deserialise secret");
    let reserialised = serde_json::to_vec(&parsed).expect("serialise secret");
    assert_eq!(reserialised, wire);
}

#[test]
fn initialize_request_and_params_roundtrip_to_identical_bytes() {
    let fixture = br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientInfo":{"name":"runlark-cli","title":"Runlark CLI","version":"0.1.0"},"capabilities":{"experimentalApi":false,"optOutNotificationMethods":["event/appended"]}}}"#;

    let msg = Message::parse(fixture).expect("parse initialize request");
    let Message::Request(req) = msg else {
        panic!("expected Request");
    };
    let typed =
        ClientRequest::parse(&req.method, req.params.as_deref()).expect("parse InitializeParams");
    assert_eq!(typed.method(), "initialize");

    let ClientRequest::Initialize(params) = typed;
    let params_bytes = serde_json::to_vec(&params).expect("serialise params");
    assert_eq!(
        params_bytes.as_slice(),
        req.params.as_ref().expect("raw params").get().as_bytes()
    );

    let frame_bytes = serde_json::to_vec(&req).expect("serialise request");
    assert_eq!(frame_bytes, fixture);
}

#[test]
fn initialize_result_response_roundtrips_to_identical_bytes() {
    let fixture = br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"serverInfo":{"name":"runlark","version":"0.1.0"}}}"#;

    let msg = Message::parse(fixture).expect("parse response");
    let Message::Response(resp) = msg else {
        panic!("expected Response");
    };
    let Response::Success(ref ok_resp) = resp else {
        panic!("expected SuccessResponse");
    };
    let result_raw = ok_resp.result.get();
    let parsed_result: runlark_protocol::InitializeResult =
        serde_json::from_str(result_raw).expect("parse InitializeResult");
    assert_eq!(
        serde_json::to_vec(&parsed_result).expect("serialise InitializeResult"),
        result_raw.as_bytes()
    );

    let frame_bytes = serde_json::to_vec(&resp).expect("serialise response");
    assert_eq!(frame_bytes, fixture);
}

#[test]
fn initialized_notification_roundtrips_to_identical_bytes() {
    let fixture = br#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#;

    let msg = Message::parse(fixture).expect("parse notification");
    let Message::Notification(notif) = msg else {
        panic!("expected Notification");
    };
    let ClientNotification::Initialized(params) =
        ClientNotification::parse(&notif.method, notif.params.as_deref())
            .expect("parse InitializedParams");
    assert_eq!(
        serde_json::to_vec(&params).expect("serialise params"),
        b"{}"
    );

    let frame_bytes = serde_json::to_vec(&notif).expect("serialise notification");
    assert_eq!(frame_bytes, fixture);
}

#[test]
fn error_response_and_command_receipt_roundtrip_to_identical_bytes() {
    let error_fixture = br#"{"jsonrpc":"2.0","id":"cmd-7","error":{"code":-32010,"message":"Application error","data":{"kind":"revisionMismatch"}}}"#;
    let msg = Message::parse(error_fixture).expect("parse error response");
    let Message::Response(resp) = msg else {
        panic!("expected Response");
    };
    let Response::Error(ref err_resp) = resp else {
        panic!("expected ErrorResponse");
    };
    let app_data: ApplicationErrorData =
        serde_json::from_value(err_resp.error.data.clone().expect("error data"))
            .expect("parse ApplicationErrorData");
    assert_eq!(app_data.kind, ApplicationErrorKind::RevisionMismatch);
    assert_eq!(
        serde_json::to_vec(&resp).expect("serialise error response"),
        error_fixture
    );

    let null_id_error =
        br#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#;
    let Message::Response(null_resp) = Message::parse(null_id_error).expect("parse null-id error")
    else {
        panic!("expected Response");
    };
    let Response::Error(ref null_err_resp) = null_resp else {
        panic!("expected ErrorResponse");
    };
    assert_eq!(null_err_resp.id, None);
    assert_eq!(
        serde_json::to_vec(&null_resp).expect("serialise null-id error"),
        null_id_error
    );

    let receipt_fixture = br#"{"commandId":"cmd-7","replayed":false,"revision":4}"#;
    let receipt: CommandReceipt =
        serde_json::from_slice(receipt_fixture).expect("parse CommandReceipt");
    assert_eq!(receipt.command_id.as_str(), "cmd-7");
    assert_eq!(
        serde_json::to_vec(&receipt).expect("serialise CommandReceipt"),
        receipt_fixture
    );

    assert!(serde_json::from_slice::<CommandId>(br#""""#).is_err());
    assert!(serde_json::from_slice::<CommandId>(br#""   ""#).is_err());
}
