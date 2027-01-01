use decisionstamp::acp::Agent;
use std::path::Path;

async fn run(approve: bool) -> (String, String) {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_agent.py");
    let mut agent = Agent::start(&["python3", "-B", script], Path::new("."))
        .await
        .unwrap();
    let turn = agent
        .prompt("clean up", async |permission| {
            assert!(permission.action().contains("rm notes.txt"));
            Ok(approve)
        })
        .await
        .unwrap();
    agent.stop().await;
    turn
}

#[tokio::test]
async fn the_agent_gets_the_answer_of_the_person() {
    let end = "end_turn".to_string();
    assert_eq!(run(true).await, ("You chose once".into(), end.clone()));
    assert_eq!(run(false).await, ("You chose no".into(), end));
}

#[tokio::test]
async fn a_missing_agent_is_an_error() {
    let error = Agent::start(&["no-such-agent"], Path::new("."))
        .await
        .err()
        .unwrap();
    assert!(error.contains("no-such-agent"));
}
