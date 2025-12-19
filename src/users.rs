use diesel::dsl::{exists, insert_into, select};
use diesel::prelude::*;

use crate::db::DbRes;
use crate::db::models::NewUser;
use crate::db::schema::users::dsl::*;

pub fn exists_user(conn: &mut SqliteConnection, username_: &str) -> DbRes<bool> {
    select(exists(users.filter(username.eq(username_)))).get_result(conn)
}

pub fn create_user(conn: &mut SqliteConnection, username_: &str) -> DbRes<()> {
    insert_into(users)
        .values(NewUser {
            username: username_,
        })
        .execute(conn)?;

    Ok(())
}

pub fn ensure_user(conn: &mut SqliteConnection, username_: &str) -> DbRes<bool> {
    if !exists_user(conn, username_)? {
        create_user(conn, username_)?;
        Ok(false)
    } else {
        Ok(true)
    }
}
