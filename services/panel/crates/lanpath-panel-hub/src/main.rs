//! Lanpath Panel Hub — Central management panel.

use axum::http::header;
use clap::Parser;
use std::future::Future;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use tower::Service;
use tower_http::cors::CorsLayer;

mod config;
mod grpc;
mod logging;
mod middleware;
mod rate_limiter;
mod response;
mod router;
mod routes;
mod service;
mod state;

use config::{ConfigOverrides, HubConfig};
use grpc::HubAgentService;
use lanpath_panel_db::entities::api_key as api_key_entity;
use rate_limiter::RateLimiter;

use router::build_app;
use routes::metrics_export;
use state::AppState;

#[derive(Parser, Debug)]
#[command(
    name = "lanpath-panel-hub",
    version,
    about = "Lanpath Panel Hub server"
)]
struct Args {
    #[arg(short, long, default_value = "config/hub.toml")]
    config: String,

    #[arg(long, env = "PROXYPANEL_HUB_LISTEN", default_value = "0.0.0.0:8081")]
    listen: String,

    #[arg(long, env = "PROXYPANEL_GRPC_LISTEN", default_value = "0.0.0.0:50052")]
    grpc_listen: String,

    #[arg(long, env = "PROXYPANEL_DATABASE_URL")]
    database_url: Option<String>,

    #[arg(long, env = "PROXYPANEL_STATIC_DIR", default_value = "apps/panel/dist")]
    static_dir: PathBuf,

    #[arg(long, env = "PROXYPANEL_GRPC_TLS_CERT")]
    grpc_tls_cert: Option<PathBuf>,

    #[arg(long, env = "PROXYPANEL_GRPC_TLS_KEY")]
    grpc_tls_key: Option<PathBuf>,

    #[arg(long, env = "PROXYPANEL_HTTP_TLS_CERT")]
    http_tls_cert: Option<PathBuf>,

    #[arg(long, env = "PROXYPANEL_HTTP_TLS_KEY")]
    http_tls_key: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let pending_logs = logging::init();

    let args = Args::parse();

    let overrides = ConfigOverrides {
        listen: Some(args.listen.clone()),
        grpc_listen: Some(args.grpc_listen.clone()),
        database_url: args.database_url,
        static_dir: Some(args.static_dir.clone()),
    };

    let mut hub_config = HubConfig::load(PathBuf::from(&args.config).as_path(), overrides)?;

    // CLI args override TLS paths (higher priority than config file)
    if args.http_tls_cert.is_some() {
        hub_config.http_tls_cert = args.http_tls_cert;
    }
    if args.http_tls_key.is_some() {
        hub_config.http_tls_key = args.http_tls_key;
    }

    if hub_config.database_url.is_empty() {
        anyhow::bail!(
            "database_url is required. Set PROXYPANEL_DATABASE_URL or add database_url to {}.",
            args.config
        );
    }

    tracing::info!("starting Lanpath Panel Hub with config: {}", args.config);

    let db = lanpath_panel_db::init_db(&hub_config.database_url).await?;
    lanpath_panel_db::run_migrations(&db).await?;
    lanpath_panel_db::upgrade::run_versioned_upgrades(&db, env!("CARGO_PKG_VERSION")).await?;

    let log_writer = pending_logs.start(db.clone());

    if let Err(e) = ensure_bootstrap_api_key(&db).await {
        tracing::warn!("failed to ensure bootstrap api key: {}", e);
    }

    let state = AppState::new(
        db,
        hub_config.clone(),
        RateLimiter::default(),
        Some(Arc::new(metrics_export::MetricsHandle::new())),
    );

    // Start periodic background scheduler
    let scheduler_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        loop {
            interval.tick().await;
            if let Err(e) = crate::service::scheduler::run_periodic_checks(&scheduler_state).await {
                tracing::error!("periodic check failed: {}", e);
            }
        }
    });

    let app = build_app(state.clone(), &hub_config);

    let http_addr: SocketAddr = hub_config.listen.parse()?;
    let grpc_addr: SocketAddr = hub_config.grpc_listen.parse()?;

    let grpc_tls = grpc_tls_config(&args.grpc_tls_cert, &args.grpc_tls_key).await?;

    if grpc_tls.is_some() {
        tracing::info!("gRPC listening on https://{} (TLS enabled)", grpc_addr);
    } else {
        tracing::warn!(
            "gRPC listening on http://{} (TLS disabled - not recommended in production)",
            grpc_addr
        );
    }

    // Build HTTP server (plain or TLS)
    let http_server: Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> =
        if let (Some(cert_path), Some(key_path)) =
            (&hub_config.http_tls_cert, &hub_config.http_tls_key)
        {
            tracing::info!("HTTP API listening on https://{} (TLS enabled)", http_addr);
            let cert = tokio::fs::read(cert_path).await?;
            let key = tokio::fs::read(key_path).await?;

            let cert_chain = rustls_pemfile::certs(&mut cert.as_slice())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| anyhow::anyhow!("failed to parse HTTP TLS cert: {}", e))?;
            let mut keys = rustls_pemfile::pkcs8_private_keys(&mut key.as_slice())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| anyhow::anyhow!("failed to parse HTTP TLS key: {}", e))?;

            if keys.is_empty() {
                anyhow::bail!("no private keys found in HTTP TLS key file");
            }

            let server_config = rustls::ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(
                    cert_chain.into_iter().collect(),
                    rustls::pki_types::PrivateKeyDer::from(keys.remove(0)),
                )
                .map_err(|e| anyhow::anyhow!("failed to build HTTP TLS config: {}", e))?;

            let acceptor = std::sync::Arc::new(server_config);
            let listener = tokio::net::TcpListener::bind(http_addr).await?;

            Box::pin(async move {
                let shutdown = shutdown_signal();
                futures_util::pin_mut!(shutdown);
                loop {
                    tokio::select! {
                        _ = &mut shutdown => {
                            tracing::info!("HTTP server stopped by shutdown signal");
                            return Ok(());
                        }
                        result = listener.accept() => {
                            let (stream, _) = result?;
                            let app = app.clone();
                            let acceptor = acceptor.clone();
                            tokio::spawn(async move {
                                let tls_acceptor = tokio_rustls::TlsAcceptor::from(acceptor);
                                let tls_stream = match tls_acceptor.accept(stream).await {
                                    Ok(s) => s,
                                    Err(e) => {
                                        tracing::warn!("TLS handshake error: {}", e);
                                        return;
                                    }
                                };
                                let io = hyper_util::rt::TokioIo::new(tls_stream);
                                let svc = hyper::service::service_fn(move |req| {
                                    let mut app = app.clone();
                                    async move { app.call(req).await }
                                });
                                if let Err(e) = hyper::server::conn::http1::Builder::new()
                                    .serve_connection(io, svc)
                                    .await
                                {
                                    tracing::warn!("HTTPS connection error: {}", e);
                                }
                            });
                        }
                    }
                }
            })
        } else {
            tracing::info!("HTTP API listening on http://{}", http_addr);
            let http_listener = tokio::net::TcpListener::bind(http_addr).await?;
            Box::pin(async move {
                axum::serve(http_listener, app)
                    .with_graceful_shutdown(shutdown_signal())
                    .await?;
                Ok(())
            })
        };

    // Build gRPC server
    let grpc_state = state.clone();
    let grpc_server: Pin<Box<dyn Future<Output = Result<(), tonic::transport::Error>> + Send>> =
        if let Some(config) = grpc_tls {
            Box::pin(
                tonic::transport::Server::builder()
                    .tls_config(config)?
                    .add_service(lanpath_panel_proto::hub_agent_server::HubAgentServer::new(
                        HubAgentService::new(grpc_state),
                    ))
                    .serve(grpc_addr),
            )
        } else {
            Box::pin(
                tonic::transport::Server::builder()
                    .add_service(lanpath_panel_proto::hub_agent_server::HubAgentServer::new(
                        HubAgentService::new(grpc_state),
                    ))
                    .serve(grpc_addr),
            )
        };

    tokio::select! {
        res = http_server => {
            if let Err(e) = res {
                tracing::error!("HTTP server error: {}", e);
            }
        }
        res = grpc_server => {
            if let Err(e) = res {
                tracing::error!("gRPC server error: {}", e);
            }
        }
        _ = shutdown_signal() => {
            tracing::info!("shutdown signal received, stopping servers");
        }
    }

    tracing::info!("Lanpath Panel Hub shutdown complete");
    log_writer.shutdown().await;
    Ok(())
}

fn build_cors_layer(config: &HubConfig) -> CorsLayer {
    match config.cors_allowed_origins() {
        Some(origins) if !origins.is_empty() => {
            let mut layer = CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([
                    axum::http::Method::GET,
                    axum::http::Method::POST,
                    axum::http::Method::PUT,
                    axum::http::Method::DELETE,
                    axum::http::Method::OPTIONS,
                ])
                .allow_headers([
                    header::AUTHORIZATION,
                    header::CONTENT_TYPE,
                    header::ACCEPT,
                    header::HeaderName::from_static("x-api-key"),
                ]);
            layer = layer.allow_credentials(true);
            layer
        }
        _ => {
            if cfg!(debug_assertions) {
                CorsLayer::permissive()
            } else {
                tracing::warn!("No CORS origins configured. Allowing same-origin requests only.");
                CorsLayer::new()
            }
        }
    }
}

async fn grpc_tls_config(
    cert_path: &Option<PathBuf>,
    key_path: &Option<PathBuf>,
) -> anyhow::Result<Option<tonic::transport::ServerTlsConfig>> {
    match (cert_path, key_path) {
        (Some(cert), Some(key)) => {
            let cert = tokio::fs::read(cert).await?;
            let key = tokio::fs::read(key).await?;
            let identity = tonic::transport::Identity::from_pem(&cert, &key);
            Ok(Some(
                tonic::transport::ServerTlsConfig::new().identity(identity),
            ))
        }
        (None, None) => Ok(None),
        _ => anyhow::bail!("both --grpc-tls-cert and --grpc-tls-key must be provided together"),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        let mut sigterm =
            signal(SignalKind::terminate()).expect("failed to install SIGTERM handler");
        sigterm.recv().await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("shutdown signal received");
}

/// Ensure at least one API key exists on a fresh database.
/// - Honors `PROXYPANEL_BOOTSTRAP_API_KEY` or `PROXYPANEL_BOOTSTRAP_API_KEY_FILE` if set.
/// - Otherwise generates a one-time key and prints it to stderr (not logs).
async fn ensure_bootstrap_api_key(db: &sea_orm::DatabaseConnection) -> anyhow::Result<()> {
    use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};

    let existing = api_key_entity::Entity::find()
        .filter(api_key_entity::Column::IsActive.eq(true))
        .one(db)
        .await?;

    if existing.is_some() {
        return Ok(());
    }

    let raw_key = if let Ok(path) = std::env::var("PROXYPANEL_BOOTSTRAP_API_KEY_FILE") {
        tokio::fs::read_to_string(path).await?.trim().to_string()
    } else {
        std::env::var("PROXYPANEL_BOOTSTRAP_API_KEY")
            .unwrap_or_else(|_| lanpath_panel_common::generate_secure_token())
    };

    if raw_key.is_empty() {
        anyhow::bail!("bootstrap API key is empty");
    }

    let key_hash = lanpath_panel_common::hash_secret_async(raw_key.clone())
        .await
        .map_err(|e| anyhow::anyhow!("failed to hash bootstrap key: {}", e))?;

    let active = api_key_entity::ActiveModel {
        id: Set(uuid::Uuid::new_v4()),
        name: Set("bootstrap".to_string()),
        key_hash: Set(key_hash),
        scopes: Set(serde_json::json!(["*"])),
        ip_allowlist: Set(None),
        rate_limit: Set(None),
        expires_at: Set(None),
        is_active: Set(true),
        created_at: Set(chrono::Utc::now().into()),
        updated_at: Set(chrono::Utc::now().into()),
    };
    active.insert(db).await?;

    eprintln!("=================================================================");
    eprintln!("BOOTSTRAP API KEY created (one-time, not logged):");
    eprintln!("  {}", raw_key);
    eprintln!("Store it securely and rotate via /api/v1/api-keys.");
    eprintln!("=================================================================");

    Ok(())
}

#[cfg(test)]
#[path = "integration_tests.rs"]
mod integration_tests;
