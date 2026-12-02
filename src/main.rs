//! Hello Melody — Rust OPOv1 RFCOMM control studio.
//!
//! Credit: XYRDO started OneMinus + Buds (https://github.com/XYRDO/oneminus-buds).
//! This binary is a Rust rewrite with additional bridge/API work.

use std::env;
use std::path::PathBuf;

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("hello_melody=info".parse()?))
        .init();

    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--test") {
        // cargo test covers protocol; keep CLI flag for parity with upstream.
        println!("Hello Melody protocol tests: run `cargo test`");
        println!("Credit: started by XYRDO/oneminus-buds — Rust rewrite with additional work.");
        return Ok(());
    }

    let port: u16 = args
        .windows(2)
        .find(|w| w[0] == "--port")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(5188);

    let wwwroot = locate_wwwroot();
    tracing::info!("wwwroot = {}", wwwroot.display());
    tracing::info!(
        "Hello Melody v{} — credit to XYRDO for starting OneMinus + Buds; this is a Rust rewrite with additional work",
        env!("CARGO_PKG_VERSION")
    );

    let session = hello_melody::session::SessionHandle::new();
    session.clone().spawn_background();
    hello_melody::server::serve(session, wwwroot, port).await
}

fn locate_wwwroot() -> PathBuf {
    let candidates = [
        PathBuf::from("wwwroot"),
        env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("wwwroot")))
            .unwrap_or_else(|| PathBuf::from("wwwroot")),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("wwwroot"),
    ];
    candidates
        .into_iter()
        .find(|p| p.join("index.html").exists())
        .unwrap_or_else(|| PathBuf::from("wwwroot"))
}
