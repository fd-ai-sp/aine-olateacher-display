use anyhow::Context;
use gtk4::glib::{self, LogLevel};
use std::{
    backtrace::Backtrace,
    fs::{self, File, OpenOptions},
    panic,
};
use tracing_subscriber::{
    EnvFilter, Layer, filter::LevelFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt,
};

/// Install the file writer before GTK starts. Each process owns its log, and
/// writes go straight to the file so they survive an abrupt process exit.
pub(crate) fn init() -> anyhow::Result<()> {
    let file_layer = match open_log() {
        Ok(file) => Some(
            fmt::layer()
                .compact()
                .with_ansi(false)
                .with_writer(file)
                .with_filter(LevelFilter::INFO),
        ),
        Err(error) => {
            eprintln!("Unable to open whiteboard log: {error:#}");
            None
        }
    };
    let console = fmt::layer()
        .compact()
        .with_timer(fmt::time::Uptime::default())
        .with_filter(EnvFilter::from_default_env());
    tracing_subscriber::registry()
        .with(console)
        .with(file_layer)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error))?;

    let previous_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        tracing::error!(
            panic = %info,
            backtrace = %Backtrace::force_capture(),
            "Rust panic"
        );
        previous_hook(info);
    }));

    // GTK and GLib libraries can report through either GLib logging API.
    glib::log_set_default_handler(|domain, level, message| {
        record_gtk(level, domain.unwrap_or("GLib"), message);
        glib::log_default_handler(domain, level, Some(message));
    });
    glib::log_set_writer_func(|level, fields| {
        let get = |key| fields.iter().find(|field| field.key() == key)?.value_str();
        if let Some(message) = get("MESSAGE") {
            record_gtk(level, get("GLIB_DOMAIN").unwrap_or("GLib"), message);
        }
        glib::log_writer_default(level, fields)
    });
    Ok(())
}

fn open_log() -> anyhow::Result<File> {
    let dir = crate::env::whiteboard_dir()?.join("logs");
    fs::create_dir_all(&dir).context("Unable to create the whiteboard log directory")?;
    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S-%3f");
    let name = format!("whiteboard-{timestamp}-{}.log", std::process::id());
    OpenOptions::new()
        .append(true)
        .create_new(true)
        .open(dir.join(name))
        .context("Unable to create the whiteboard log file")
}

fn record_gtk(level: LogLevel, domain: &str, message: &str) {
    match level {
        LogLevel::Error | LogLevel::Critical => tracing::error!(domain, "{message}"),
        LogLevel::Warning => tracing::warn!(domain, "{message}"),
        _ => (),
    }
}
