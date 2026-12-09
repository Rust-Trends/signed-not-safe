//! Webhook receiver for a real Svix delivery.
//!
//!   SVIX_WEBHOOK_SECRET=whsec_... cargo run --bin receive
//!
//! Listens on 127.0.0.1:$PORT (default 8080), verifies every POST with the
//! endpoint's signing secret, then prints what the acting agent and a
//! tool-less reader model would each get. Fails closed: no secret, no server.

use signed_not_safe::{parse, AgentEvent};
use tiny_http::{Response, Server};

fn main() {
    let Ok(secret) = std::env::var("SVIX_WEBHOOK_SECRET") else {
        eprintln!("SVIX_WEBHOOK_SECRET is not set. Refusing to accept unverified webhooks.");
        std::process::exit(1);
    };
    let wh = svix::webhooks::Webhook::new(&secret).expect("SVIX_WEBHOOK_SECRET must be a whsec_... secret");
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let addr = format!("127.0.0.1:{port}");
    let server = Server::http(&addr).expect("bind");
    println!("listening on http://{addr}/webhook");

    for mut req in server.incoming_requests() {
        let mut body = Vec::new();
        if req.as_reader().read_to_end(&mut body).is_err() {
            let _ = req.respond(Response::empty(400));
            continue;
        }
        let mut headers = http::HeaderMap::new();
        for h in req.headers() {
            if let (Ok(name), Ok(value)) = (
                http::HeaderName::from_bytes(h.field.as_str().as_str().as_bytes()),
                http::HeaderValue::from_str(h.value.as_str()),
            ) {
                headers.append(name, value);
            }
        }

        // 1. Who sent this? Verify against the raw body, before parsing anything.
        if let Err(e) = wh.verify(&body, &headers) {
            println!("\nrejected: signature check failed ({e})");
            let _ = req.respond(Response::empty(401));
            continue;
        }
        let id = headers.get("svix-id").and_then(|v| v.to_str().ok()).unwrap_or("?");
        println!("\nsignature: verified ({id})");

        // 2. Who wrote the text? Split typed facts from untrusted text.
        match parse(&body) {
            Ok(parsed) => {
                println!("agent sees: {:?}", parsed.event);
                if parsed.event != AgentEvent::Ignored && parsed.text.is_empty() {
                    println!("quarantine sees: nothing, the free text was dropped before it got here");
                }
                for t in &parsed.text {
                    println!("quarantine sees:\n{}", t.fenced());
                }
            }
            Err(e) => println!("ignored: not a GitHub issues event ({e})"),
        }
        // Acknowledge any verified delivery so Svix doesn't retry it.
        let _ = req.respond(Response::empty(204));
    }
}
