use diesel::sqlite::Sqlite;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

pub fn run_migrations(connection: &mut impl MigrationHarness<Sqlite>) {
    connection
        .run_pending_migrations(MIGRATIONS)
        .unwrap_or_else(|err| panic!("failed to run migrations: {err}"));
}
