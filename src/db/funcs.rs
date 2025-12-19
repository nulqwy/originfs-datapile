use diesel::declare_sql_function;
use diesel::sql_types::*;

#[declare_sql_function]
extern "SQL" {
    fn unixepoch(time: Text, format: Text) -> Double;
}
