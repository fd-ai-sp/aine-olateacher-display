use classroom_link::CloudDrive;
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tiny_http::{Header, Response, Server};

const PDF: &[u8] = b"%PDF-1.7\n%%EOF";

/// The wire fixture speaks the same public device-login and personal drive APIs as the teacher PC.
fn cloud() -> (CloudDrive, Arc<Mutex<Vec<String>>>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let root = format!("http://{}", server.server_addr());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&calls);
    thread::spawn(move || {
        let mut challenge = Value::Null;
        while let Ok(Some(mut req)) = server.recv_timeout(Duration::from_secs(5)) {
            let path = req.url().to_owned();
            let mut bytes = Vec::new();
            req.as_reader().read_to_end(&mut bytes).unwrap();
            let input: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            log.lock().unwrap().push(path.clone());
            let payload = match path.as_str() {
                "/api/coordination/v1/login/start" => {
                    challenge = input["codeChallenge"].clone();
                    json!({"device_code":"test-device-private","user_code":"public-code","expires_in":300,"interval":2})
                }
                "/api/coordination/v1/login/poll" => {
                    assert_eq!(input["deviceCode"], "test-device-private");
                    json!({"status":"approved"})
                }
                "/api/coordination/v1/login/exchange" => {
                    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
                    use sha2::{Digest, Sha256};
                    let proof = input["codeVerifier"].as_str().unwrap();
                    assert_eq!(
                        URL_SAFE_NO_PAD.encode(Sha256::digest(proof.as_bytes())),
                        challenge
                    );
                    json!({"access_token":"test-access","expires_in":3600,"user_id":"1900000000000000001","tenant_id":"1900000000000000002","real_name":"陈老师","account":"chen"})
                }
                "/api/v1/cloud/resource/api/v1/uploads/files/202612/1900000000000000006.pdf" => {
                    assert!(req.headers().iter().any(|h| h.field.equiv("Authorization")
                        && h.value.as_str() == "Bearer test-access"));
                    req.respond(Response::from_data(PDF)).unwrap();
                    continue;
                }
                path if path.starts_with("/api/v1/cloud/resource/api/v1/cloud-drive/nodes") => {
                    assert!(req.headers().iter().any(|h| h.field.equiv("Authorization")
                        && h.value.as_str() == "Bearer test-access"));
                    let mut node = json!({"id":"1900000000000000003","tenantId":"1900000000000000002","ownerId":"1900000000000000001","name":"随堂题.pdf","nodeType":"file","mimeType":"application/pdf","fileSize":12});
                    if path.ends_with("?parentId=111") {
                        node["ownerId"] = json!("1900000000000000004");
                    }
                    if path.ends_with("?parentId=222") {
                        node["tenantId"] = json!("1900000000000000005");
                    }
                    if path.ends_with("/1900000000000000006") {
                        node["id"] = json!("1900000000000000006");
                        node["fileSize"] = json!(PDF.len());
                        node["fileUrl"] =
                            json!("/api/resource/uploads/files/202612/1900000000000000006.pdf");
                        json!({"code":200,"data":node})
                    } else if path.ends_with("/1900000000000000003") {
                        node["fileUrl"] = json!("https://unrelated.example/private.pdf");
                        json!({"code":200,"data":node})
                    } else {
                        json!({"code":200,"data":[node]})
                    }
                }
                _ if path.ends_with("/logout") => json!({"success":true}),
                _ => {
                    req.respond(Response::empty(404)).unwrap();
                    continue;
                }
            };
            req.respond(
                Response::from_string(payload.to_string())
                    .with_header(Header::from_bytes("Content-Type", "application/json").unwrap()),
            )
            .unwrap();
        }
    });
    (CloudDrive::new(&root).unwrap(), calls)
}

#[test]
fn scanning_binds_only_this_classroom_and_logout_closes_the_drive() {
    let (board, calls) = cloud();
    assert!(board.call("cloudList", &json!({})).is_err());
    let first = board
        .call("cloudStart", &json!({"requestId":"first"}))
        .unwrap();
    assert!(
        first["url"]
            .as_str()
            .unwrap()
            .ends_with("/oauth/authorize?loginCode=public-code")
    );
    assert!(!first.to_string().contains("test-device-private"));
    let second = board
        .call("cloudStart", &json!({"requestId":"second"}))
        .unwrap();
    assert!(
        board
            .call("cloudPoll", &json!({"requestId":"first"}))
            .is_err()
    );
    let status = board
        .call("cloudPoll", &json!({"requestId":"second"}))
        .unwrap();
    assert_eq!(status["account"]["name"], "陈老师");
    assert!(!status.to_string().contains("test-access"));
    let list = board.call("cloudList", &json!({})).unwrap();
    assert_eq!(list[0]["id"], "1900000000000000003");
    board.call("cloudLogout", &json!({})).unwrap();
    assert!(board.call("cloudStatus", &json!({})).unwrap().is_null());
    assert!(board.call("cloudList", &json!({})).is_err());
    assert_eq!(
        calls
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.contains("cloud-drive"))
            .count(),
        1
    );
    assert_eq!(second["requestId"], "second");
}

/// Closing the panel can race with a successful exchange whose reply has not reached the UI yet.
#[test]
fn dismissal_only_releases_the_matching_login_and_stale_logout_cannot_replace_a_teacher() {
    let (board, _) = cloud();
    let args = json!({"requestId":"new"});
    board.call("cloudStart", &args).unwrap();
    let result = board.call("cloudPoll", &args).unwrap();
    board
        .call("cloudCancel", &json!({"requestId":"old"}))
        .unwrap();
    assert_eq!(
        board.call("cloudStatus", &Value::Null).unwrap(),
        result["account"]
    );
    board.call("cloudCancel", &args).unwrap();
    assert!(board.call("cloudStatus", &Value::Null).unwrap().is_null());
    board
        .call("cloudStart", &json!({"requestId":"next"}))
        .unwrap();
    let next = board
        .call("cloudPoll", &json!({"requestId":"next"}))
        .unwrap();
    board
        .call(
            "cloudLogout",
            &json!({"binding": result["account"]["binding"]}),
        )
        .unwrap();
    assert_eq!(
        board.call("cloudStatus", &Value::Null).unwrap(),
        next["account"]
    );
}

#[test]
fn personal_files_require_the_bound_owner_and_tenant_and_a_resource_download_url() {
    let (board, calls) = cloud();
    let args = json!({"requestId":"one"});
    board.call("cloudStart", &args).unwrap();
    let account = board.call("cloudPoll", &args).unwrap();
    let binding = account["account"]["binding"].as_str().unwrap();
    for folder in ["111", "222"] {
        let error = board
            .call("cloudList", &json!({"binding":binding,"parentId":folder}))
            .unwrap_err();
        assert!(error.to_string().contains("不属于当前老师"));
    }
    assert!(
        board
            .read("1900000000000000003", binding)
            .err()
            .unwrap()
            .to_string()
            .contains("文件地址")
    );
    assert!(
        board
            .call("cloudList", &json!({"binding":"another-board"}))
            .is_err()
    );
    assert_eq!(
        calls
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.contains("cloud-drive"))
            .count(),
        3
    );
}

#[test]
fn an_existing_pc_pdf_downloads_with_its_original_bytes_only_while_signed_in() {
    let (board, _) = cloud();
    let login = json!({"requestId":"teacher"});
    board.call("cloudStart", &login).unwrap();
    let reply = board.call("cloudPoll", &login).unwrap();
    let binding = reply["account"]["binding"].as_str().unwrap();
    let file = board.read("1900000000000000006", binding).unwrap();
    assert_eq!(file.name, "随堂题.pdf");
    assert_eq!(file.mime, "application/pdf");
    assert_eq!(file.bytes, PDF);
    board
        .call("cloudLogout", &json!({"binding":binding}))
        .unwrap();
    assert!(board.read("1900000000000000006", binding).is_err());
}
