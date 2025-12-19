use std::net::{Ipv4Addr, SocketAddr};

use tracing::info;

mod app;
mod db;
mod fs;
mod json;
mod users;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().unwrap_or_else(|err| panic!("failed to load .env: {err}"));

    tracing_subscriber::fmt::init();

    info!("establishing DB connection");

    let db_path = std::env::var("DATABASE_URL")
        .unwrap_or_else(|err| panic!("couldn't load database path: {err}"));
    let mut db_conn = db::establish_connection(&db_path);

    info!("running DB migrations if any");

    db::migration::run_migrations(&mut db_conn);

    let app = app::app(db_conn);

    info!("binding to socket");

    let address = SocketAddr::from((Ipv4Addr::UNSPECIFIED, 8081));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .unwrap_or_else(|err| panic!("failed to start listening: {err}"));

    info!("launching the server!");

    axum::serve(listener, app)
        .await
        .unwrap_or_else(|err| panic!("the server has failed: {err}"));
}
