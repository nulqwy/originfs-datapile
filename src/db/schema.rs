diesel::table! {
    users (username) {
        username -> Text,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::super::sql_types::*;

    folders (id) {
        id -> Uuid,
        owner -> Text,
        parent -> Nullable<Uuid>,
        name -> Text,
        meta_id -> BigInt,
        items -> UuidArray,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::super::sql_types::*;

    files (id) {
        id -> Uuid,
        owner -> Text,
        parent -> Nullable<Uuid>,
        name -> Text,
        #[sql_name = "type"]
        type_ -> Text,
        meta_id -> BigInt,
        data -> Text,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::super::sql_types::*;

    metas (id) {
        id -> BigInt,
        path -> Path,
        icon -> Text,
        created -> Double,
        edited -> Double,
        permissions -> Text,
        desktop_pos_x -> BigInt,
        desktop_pos_y -> BigInt,
    }
}

diesel::joinable!(files -> folders (parent));
diesel::joinable!(files -> metas (meta_id));
diesel::joinable!(files -> users (owner));
diesel::joinable!(folders -> metas (meta_id));
diesel::joinable!(folders -> users (owner));

diesel::allow_tables_to_appear_in_same_query!(files, folders, metas, users,);
