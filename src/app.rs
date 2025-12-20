mod retrieve;
mod schema;
mod update;

use std::sync::Arc;

use axum::{
    Router,
    http::{Method, header},
    routing::{IntoMakeService, get},
};
use diesel::SqliteConnection;

use parking_lot::Mutex;
use retrieve::retrieve_fs;
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer, compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer,
};
use update::update_fs;

#[derive(Clone)]
pub struct AppState {
    db_conn: Arc<Mutex<SqliteConnection>>,
}

pub fn create_app(db_conn: SqliteConnection) -> IntoMakeService<Router<()>> {
    let app_state = AppState {
        db_conn: Arc::new(Mutex::new(db_conn)),
    };

    let middleware = ServiceBuilder::new()
        .layer(TraceLayer::new_for_http())
        .layer(CatchPanicLayer::new())
        .layer(CompressionLayer::new())
        .layer(
            CorsLayer::new()
                .allow_headers([header::CONTENT_TYPE])
                .allow_methods([Method::GET, Method::POST])
                .allow_origin(tower_http::cors::Any),
        );

    axum::Router::new()
        .route("/{user}", get(retrieve_fs).post(update_fs))
        .layer(middleware)
        .with_state(app_state)
        .into_make_service()
}
