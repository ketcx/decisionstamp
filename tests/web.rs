use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use decisionstamp::{gemini::Gemini, web};
use tower::ServiceExt;

async fn send(request: Request<Body>, gemini: Option<Gemini>) -> (StatusCode, String) {
    let response = web::router(gemini).oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

fn triage(action: &str) -> Request<Body> {
    Request::post("/api/triage")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::json!({"task": "Fix the date test", "action": action}).to_string(),
        ))
        .unwrap()
}

#[tokio::test]
async fn the_page_opens_without_a_key() {
    let (status, body) = send(Request::get("/").body(Body::empty()).unwrap(), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("<title>DecisionStamp</title>"));
}

#[tokio::test]
async fn triage_rejects_empty_and_huge_actions() {
    for action in ["  ".to_string(), "x".repeat(5_000)] {
        assert_eq!(send(triage(&action), None).await.0, StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn triage_without_a_key_says_so() {
    let (status, body) = send(triage("ls"), None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("GEMINI_API_KEY"));
}

#[tokio::test]
async fn a_hard_stop_is_settled_without_gemini() {
    let (status, body) = send(triage("rm -rf build"), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let answer: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(answer["level"], "decision");
    assert_eq!(answer["stop"], "delete");
    assert!(answer["estimate"].is_null());
}

/// Calls Gemini: `scripts/dev` loads the key, so run it with the key in the environment.
#[tokio::test]
#[ignore = "calls Gemini and uses quota"]
async fn triage_with_gemini() {
    let (status, body) = send(triage("cargo test"), Gemini::from_env()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}
