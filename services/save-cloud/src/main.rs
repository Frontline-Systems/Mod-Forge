use save_cloud::{router, AppState, Config};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let cfg = Config::from_env().unwrap_or_else(|e| { eprintln!("configuration error: {e}"); std::process::exit(2) });
    let bind: SocketAddr = std::env::var("SAVECLOUD_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into()).parse().unwrap_or_else(|e| { eprintln!("bad SAVECLOUD_BIND: {e}"); std::process::exit(2) });
    let st = AppState::new(cfg).unwrap_or_else(|e| { eprintln!("startup error: {e}"); std::process::exit(2) });

    let sweeper = st.clone();
    tokio::spawn(async move {
        let mut t = tokio::time::interval(std::time::Duration::from_secs(30));
        loop { t.tick().await; save_cloud::routes::sweep(&sweeper); }
    });

    let app = router(st).into_make_service_with_connect_info::<SocketAddr>();
    let listener = tokio::net::TcpListener::bind(bind).await.unwrap_or_else(|e| { eprintln!("cannot bind {bind}: {e}"); std::process::exit(2) });
    tracing::info!("ModForge Save Cloud listening on {bind}");
    axum::serve(listener, app).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await.ok();
}
