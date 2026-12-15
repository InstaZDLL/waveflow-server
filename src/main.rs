use anyhow::Context;
use clap::Parser;
use tracing_subscriber::EnvFilter;
use waveflow_server::{cli, laptop, Config};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    // After `.env`, so neither file overrides what the environment or the
    // working directory's `.env` already says.
    let laptop_env = waveflow_server::config::load_laptop_env()?;
    init_tracing()?;

    let cli = cli::Cli::parse();
    let config = Config::from_env()?;
    match cli.command {
        Some(cli::Command::Database {
            command: cli::DatabaseCommand::Restore(args),
        }) => cli::restore(&config, args).await,
        // Both of these run on a database the boot would refuse, so they run
        // instead of the boot rather than after it.
        Some(cli::Command::Key { command }) => cli::key(&config, command).await,
        // Instead of the boot as well: the database it asks about is the
        // running server's, and a probe must not open or migrate it.
        Some(cli::Command::Health) => cli::health(&config).await,
        command => {
            let serving = matches!(command, Some(cli::Command::Serve) | None);
            // Only when serving: a command's standard output is not the place
            // for it, for the reason the warnings in `serve` give.
            if let (true, Some(path)) = (serving, &laptop_env) {
                tracing::info!(path = %path.display(), "settings read from laptop.env");
            }
            // Before `initialize`: a second double-click must not open,
            // migrate or redraw the setup token of the database the first copy
            // is serving. An installed server binds where it always has, after
            // the boot.
            let listener = if serving && config.laptop {
                match laptop::bind(&config, laptop_env.as_deref()).await? {
                    laptop::Startup::Listening(listener) => Some(listener),
                    laptop::Startup::AlreadyRunning(url) => {
                        println!("WaveFlow Server is already running at {url}");
                        // Bring it forward: a second double-click is someone
                        // who closed the tab, or never saw it open. Without
                        // the setup token: what answered is known only by a
                        // `/health` body anything can imitate
                        // (`laptop::browser`).
                        if config.laptop_open_browser {
                            laptop::browser::open(url.clone(), &url).await;
                        }
                        return Ok(());
                    }
                }
            } else {
                None
            };
            let state = waveflow_server::initialize(&config).await?;
            match command {
                Some(cli::Command::Serve) | None => serve(config, state, listener).await,
                Some(command) => cli::execute(command, &state).await,
            }
        }
    }
}

/// Start the background work, bind (unless laptop mode bound already, before
/// the boot), say what an operator or a laptop's user needs to know, open the
/// browser in laptop mode, and serve until the shutdown signal.
async fn serve(
    config: Config,
    state: waveflow_server::AppState,
    listener: Option<tokio::net::TcpListener>,
) -> anyhow::Result<()> {
    let bind_addr = config.bind_addr;
    // A laptop is told what its network can use instead, once the address is
    // known (`laptop::network_hint`).
    if config.public_url.is_none() && !config.laptop {
        tracing::warn!(
            "WAVEFLOW_PUBLIC_URL is not configured; browser origin validation falls back to the request Host header and cookies cannot be marked Secure"
        );
    }
    // Here rather than in `initialize`, with the other thing an operator is
    // told at startup. `initialize` runs for every CLI command too, and one of
    // those promises that a minted secret is alone on standard output — a
    // promise `a_minted_secret_leaves_on_standard_output_by_itself` holds, and
    // which this warning broke when it lived there.
    //
    // The listing already carries the reason for a client to show; this is for
    // the operator who never opens one.
    for destination in config.lastfm_destinations_without_application() {
        tracing::warn!(
            destination = %destination.name,
            "a last.fm destination is declared with no application; nothing will be sent to it"
        );
    }
    // Here for the same reason as the warning above: a CLI command's standard
    // output is not the place for it. Where to find the token, never the token
    // (RFC-019 decision 1).
    let setup_source = state.setup.source();
    match &setup_source {
        Some(waveflow_server::auth::setup_token::TokenSource::File(path)) => tracing::warn!(
            path = %path.display(),
            "no account exists yet: the first administrator is created with the setup token stored in this file"
        ),
        Some(waveflow_server::auth::setup_token::TokenSource::Operator) => tracing::warn!(
            "no account exists yet: the first administrator is created with the value of WAVEFLOW_SETUP_TOKEN"
        ),
        None => {}
    }
    // Listened for once, before any background task, and shared by everything
    // that stops on it. A listener of its own per task would take the signal's
    // default action away from the process as soon as the first one waits: a
    // stop asked for before the last is listening would end that task alone,
    // and the server would go on.
    let stopping = Stopping::listen();
    state.scanner.spawn_background(config.scan_interval);
    // A change scanned once it settles, on top of the interval (RFC-021).
    if config.watch {
        waveflow_server::library::watcher::spawn(
            state.scanner.clone(),
            state.db.clone(),
            config.watch_delay,
        );
    }
    // Off unless WAVEFLOW_UNAVAILABLE_RETENTION_DAYS says otherwise.
    state.services.spawn_unavailable_purge();
    // At boot, then whenever a scan finishes or a library is asked to be
    // analysed again; one core at most by default, and off at zero (RFC-016).
    state.services.spawn_quality_analyzer();
    // Off unless WAVEFLOW_MUSICBRAINZ says otherwise, and then it asks only
    // about the libraries their owners enrolled (RFC-032), and nothing once
    // the server is shutting down.
    state.services.spawn_album_enrichment(stopping.asked());
    // Abandoned transfers hold the operator's disk, and nothing else would
    // reclaim it until somebody offered another file.
    state.services.spawn_upload_sweeper();
    state.services.spawn_canvas_sweeper();
    // A worker that stops calling leaves its attempt held until its lease
    // runs out; this puts the job back, or ends it (RFC-033 decision 5).
    state.services.spawn_worker_job_sweeper().await;
    state.services.spawn_artwork_sweeper();
    state.services.spawn_library_event_purge();
    // The ID tokens kept for signing out of the provider, once their session
    // has expired: hourly, beside the boot's own sweep (RFC-031 decision 13).
    waveflow_server::auth::oidc::end_session::spawn_id_token_sweep(state.db.clone());
    // Nothing to drain until an account links a destination, and no adapter is
    // registered yet — a server that was merely upgraded makes no outbound
    // request. RFC-010.
    state.services.spawn_scrobble_drain();
    // The eighth. A queue that never forgets grows by a row per listen and per
    // destination, for ever — RFC-010's retention section.
    state.services.spawn_scrobble_purge();
    // Off unless WAVEFLOW_PODCASTS says otherwise, and then the first pass
    // waits one interval: a boot fetches nothing (RFC-025 decision 9).
    state.services.spawn_podcast_refresher();
    // Sends nothing unless WAVEFLOW_UPDATE_CHECK=on, or an administrator said
    // yes under the default `ask` (RFC-028 decision 2).
    state.services.spawn_update_checker();
    state.db.spawn_authorization_pruning();
    // Refused sign-ins, counted and logged once a minute (RFC-017).
    state.auth.sign_in_guard().spawn_summary();
    let router = waveflow_server::app(&config, state);
    let listener = match listener {
        Some(listener) => listener,
        None => tokio::net::TcpListener::bind(bind_addr)
            .await
            .with_context(|| format!("bind failed on {bind_addr}"))?,
    };
    let local_addr = listener.local_addr()?;
    tracing::info!(address = %local_addr, data_dir = %config.data_dir.display(), "WaveFlow Server v2 ready");
    // The web client inside Home Assistant (RFC-030), on a listener of its own
    // that only the Supervisor may reach, and only when the app asks for it.
    let ingress = match config.ingress.bind {
        Some(address) => Some(
            serve_ingress(
                address,
                config.ingress.peers.clone(),
                router.clone(),
                stopping.asked(),
            )
            .await?,
        ),
        None => None,
    };
    if config.laptop {
        if config.public_url.is_none() {
            tracing::info!("{}", laptop::network_hint(local_addr));
        }
        println!("{}", laptop::banner(local_addr, &config.data_dir));
    }
    // Off outside laptop mode whatever the environment says
    // (`Config::laptop_open_browser`). Spawned, so a slow opener never holds
    // up serving: the listener is bound, and the browser's first request
    // waits in its queue until `axum::serve` reads it.
    if config.laptop_open_browser {
        let address = laptop::browser_url(local_addr);
        // The token only where no other account reads it off the command
        // line and the address opened is the listener's own.
        let token =
            laptop::browser::may_hand_over(local_addr, laptop::browser::COMMAND_LINES_ARE_PRIVATE)
                .then(|| {
                    laptop::browser::handover_token(
                        setup_source.as_ref(),
                        config.setup_token.as_deref(),
                    )
                })
                .flatten();
        let target = laptop::browser::handover_url(&address, token.as_deref());
        tokio::spawn(async move { laptop::browser::open(target, &address).await });
    }
    // With the peer's address on every request: the sign-in limiter counts
    // failures per client (RFC-017 decision 2).
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(stopping.asked())
    .await
    .context("HTTP server failed")?;
    if let Some(ingress) = ingress {
        ingress
            .await
            .context("ingress listener task failed")?
            .context("ingress listener failed")?;
    }
    Ok(())
}

/// The one wait for the signal that takes the server down.
struct Stopping(tokio::sync::watch::Receiver<bool>);

impl Stopping {
    fn listen() -> Self {
        let (asked, stopping) = tokio::sync::watch::channel(false);
        tokio::spawn(async move {
            waveflow_server::shutdown_signal().await;
            asked.send_replace(true);
        });
        Self(stopping)
    }

    /// Resolves once the signal has come, whenever this was first waited on.
    fn asked(&self) -> impl std::future::Future<Output = ()> + Send + 'static {
        let mut stopping = self.0.clone();
        async move {
            let _ = stopping.wait_for(|asked| *asked).await;
        }
    }
}

/// Binds the ingress listener and serves it in the background until the same
/// shutdown signal as the main one.
async fn serve_ingress(
    address: std::net::SocketAddr,
    peers: Vec<ipnet::IpNet>,
    router: axum::Router,
    stopping: impl std::future::Future<Output = ()> + Send + 'static,
) -> anyhow::Result<tokio::task::JoinHandle<std::io::Result<()>>> {
    use axum::serve::ListenerExt;
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("bind failed on {address} (WAVEFLOW_INGRESS_BIND)"))?;
    tracing::info!(address = %listener.local_addr()?, "Home Assistant ingress ready");
    // `tap_io` does nothing to the connection: it is what lets axum read the
    // peer's address from a listener of our own, for the sign-in limiter.
    let listener =
        waveflow_server::http::ingress::IngressListener::new(listener, peers).tap_io(|_| {});
    let router = waveflow_server::ingress_app(router);
    Ok(tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(stopping)
        .await
    }))
}

fn init_tracing() -> anyhow::Result<()> {
    // Some real-world MP4 libraries contain empty optional `data` atoms. Lofty
    // safely skips them but emits one warning per atom, which can bury the scan
    // summary under thousands of harmless lines. Operators can still opt back
    // into that target explicitly through RUST_LOG when diagnosing tag files.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,lofty::mp4::ilst::read=error"));
    if std::env::var("WAVEFLOW_LOG_FORMAT").as_deref() == Ok("json") {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .try_init()
            .map_err(|error| anyhow::anyhow!("tracing init failed: {error}"))?;
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .try_init()
            .map_err(|error| anyhow::anyhow!("tracing init failed: {error}"))?;
    }
    Ok(())
}
