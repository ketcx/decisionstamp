use decisionstamp::{acp::Agent, gemini::Gemini, triage, web};
use std::{io::Write, path::PathBuf};

const USAGE: &str = "Usage:
  decisionstamp                       open the app on http://localhost:4177
  decisionstamp agent <folder> <task> run an agent and decide in the terminal";

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => serve().await,
        ["agent", folder, task] => agent(folder.into(), task).await,
        _ => Err(USAGE.into()),
    }
}

async fn serve() -> Result<(), String> {
    // Loopback only: this server can start agents on this computer.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:4177")
        .await
        .map_err(|e| e.to_string())?;
    println!("DecisionStamp: http://localhost:4177");
    axum::serve(listener, web::router(Gemini::from_env()))
        .await
        .map_err(|e| e.to_string())
}

async fn agent(folder: PathBuf, task: &str) -> Result<(), String> {
    let folder = folder
        .canonicalize()
        .map_err(|e| format!("{}: {e}", folder.display()))?;
    let gemini = Gemini::from_env();
    let mut agent = Agent::start(&["agy", "acp"], &folder).await?;
    let mut message = task.to_string();
    loop {
        let mut reasons = Vec::new();
        let (said, stop) = agent
            .prompt(&message, async |permission| {
                let action = permission.action();
                let stop = triage::hard_stop(&permission.kind, &action);
                let estimate = match &gemini {
                    Some(g) if stop.is_none() => g
                        .estimate(task, &action)
                        .await
                        .inspect_err(|e| eprintln!("{e}"))
                        .ok(),
                    _ => None,
                };
                let level = triage::level(stop, estimate.as_ref());
                if stop == Some(triage::HardStop::Unclear) {
                    println!("\n[{level:?}] The agent did not give enough details.");
                    println!("{} {}", permission.title, permission.input);
                } else {
                    println!("\n[{level:?}] {action}");
                }
                if level < triage::Level::Review {
                    return Ok(true);
                }
                let answer = ask("Approve? Type y, or the reason to reject: ").await?;
                let approved = answer == "y";
                if !approved {
                    reasons.push(format!("- {}: {answer}", permission.title));
                }
                Ok(approved)
            })
            .await?;
        println!("\nAgent: {}\n({stop})", said.trim());
        if reasons.is_empty() {
            break;
        }
        // The protocol carries a yes or a no, not a reason. The reason goes in the next message.
        message = format!(
            "The person rejected these actions:\n{}\nFollow those reasons and propose another way to finish the task.",
            reasons.join("\n")
        );
    }
    agent.stop().await;
    Ok(())
}

/// An error means nobody can answer any more, so the run must end.
async fn ask(question: &'static str) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        print!("{question}");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(0) => {
                Err("The input closed, so the action was rejected and the agent stopped.".into())
            }
            Ok(_) => Ok(line.trim().to_string()),
            Err(e) => Err(format!(
                "Could not read the answer, so the agent stopped: {e}"
            )),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
