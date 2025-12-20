use std::{io::ErrorKind, net::SocketAddr, path::Path};

use diesel::SqliteConnection;
use tokio::net::TcpListener;

use crate::{
    config::{Config, DEFAULT_CONFIG},
    options::Options,
};

mod app;
mod config;
mod db;
mod fs;
mod json;
mod options;
mod users;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let opts = Options::parse_or_exit();

    let config = load_or_create_config(opts.config(), opts.create_default_config());

    let db_conn = establish_db_conn_and_migrate(&config.db.path);

    let app = app::create_app(db_conn);

    let listener = bind_to_socket(config.server.into()).await;

    axum::serve(listener, app)
        .await
        .expect("serve should never return err")
}

fn load_or_create_config(path: &Path, create: bool) -> Config {
    let config_data = match std::fs::read(path) {
        Ok(data) => data,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            if create {
                std::fs::write(path, DEFAULT_CONFIG)
                    .unwrap_or_else(|err| panic!("failed to write the default config: {err}"));
                return Config::default();
            } else {
                panic!("config file doesn't exist");
            }
        }
        Err(err) => panic!("failed to read the config file: {err}"),
    };

    let config_raw = str::from_utf8(&config_data)
        .unwrap_or_else(|err| panic!("config file is not UTF-8: {err}"));

    toml::from_str(config_raw).unwrap_or_else(|err| panic!("config file is malformed: {err}"))
}

fn establish_db_conn_and_migrate(db_path: &Path) -> SqliteConnection {
    let mut db_conn = db::establish_connection(db_path);

    db::migration::run_migrations(&mut db_conn);

    db_conn
}

async fn bind_to_socket(addr: SocketAddr) -> TcpListener {
    TcpListener::bind(addr)
        .await
        .unwrap_or_else(|err| panic!("failed to bind to the socket: {err}"))
}
