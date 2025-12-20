use diesel::dsl::{exists, insert_into, select};
use diesel::prelude::*;
use tracing::{debug, info};

use crate::db::DbRes;
use crate::db::models::NewUser;
use crate::db::schema::users::dsl::*;

#[tracing::instrument(skip(conn))]
pub fn exists_user(conn: &mut SqliteConnection, username_: &str) -> DbRes<bool> {
    info!("checking if user exists");

    select(exists(users.filter(username.eq(username_)))).get_result(conn)
}

#[tracing::instrument(skip(conn))]
pub fn create_user(conn: &mut SqliteConnection, username_: &str) -> DbRes<()> {
    info!("creating user");

    insert_into(users)
        .values(NewUser {
            username: username_,
        })
        .execute(conn)?;

    Ok(())
}

#[tracing::instrument(level = "debug", skip(conn))]
pub fn ensure_user(conn: &mut SqliteConnection, username_: &str) -> DbRes<bool> {
    debug!("ensuring user exists");

    if !exists_user(conn, username_)? {
        debug!("user doesn't exist, creating");

        create_user(conn, username_)?;
        Ok(false)
    } else {
        debug!("user exists");

        Ok(true)
    }
}
