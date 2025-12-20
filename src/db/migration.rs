use diesel::sqlite::Sqlite;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use tracing::debug;

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

#[tracing::instrument(skip(connection))]
pub fn run_migrations(connection: &mut impl MigrationHarness<Sqlite>) {
    debug!("running DB migrations if any");

    connection
        .run_pending_migrations(MIGRATIONS)
        .unwrap_or_else(|err| panic!("failed to run migrations: {err}"));
}
