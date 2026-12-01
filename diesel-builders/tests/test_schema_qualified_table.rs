//! A model declared with `#[table_model(schema = "...")]` reads and writes the
//! schema-qualified table, even when another schema holds a table of the same
//! name that an unqualified statement would resolve to.

use diesel_builders::{DynColumn, prelude::*};

#[derive(Debug, PartialEq, Clone, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = users)]
#[table_model(surrogate_key)]
/// A user stored in the default schema.
pub struct User {
    /// The user identifier.
    id: i32,
    /// The user name.
    name: String,
}

#[derive(Debug, PartialEq, Clone, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = writers)]
#[table_model(schema = "connetto", ancestors(users))]
/// A writer stored in the `connetto` schema, extending a user.
pub struct Writer {
    /// The writer identifier, shared with its user.
    id: i32,
    /// The writer frontier.
    frontier: i64,
}

diesel::allow_tables_to_appear_in_same_query!(users, writers);

/// The unqualified `writers` table an unqualified statement resolves to.
mod decoy {
    diesel::table! {
        writers (id) {
            id -> Integer,
            frontier -> BigInt,
        }
    }
}

#[test]
fn test_schema_qualified_table_reads_and_writes_its_schema()
-> Result<(), Box<dyn std::error::Error>> {
    let mut conn = SqliteConnection::establish(":memory:")?;
    // DDL for both schemas, which the typed DSL cannot express.
    for statement in [
        "ATTACH DATABASE ':memory:' AS connetto",
        "CREATE TABLE users (id INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL)",
        "CREATE TABLE writers (id INTEGER PRIMARY KEY NOT NULL, frontier BIGINT NOT NULL)",
        "CREATE TABLE connetto.writers (id INTEGER PRIMARY KEY NOT NULL, frontier BIGINT NOT NULL)",
    ] {
        diesel::sql_query(statement).execute(&mut conn)?;
    }

    let writer = writers::table::builder().name("Ada").frontier(7).insert(&mut conn)?;
    assert_eq!(writer.frontier(), &7);
    assert_eq!(writer.ancestor::<User>(&mut conn)?.name(), "Ada");

    assert_eq!(writers::table.count().get_result::<i64>(&mut conn)?, 1);
    assert_eq!(decoy::writers::table.count().get_result::<i64>(&mut conn)?, 0);

    let joined: Vec<(Writer, User)> = writers::table
        .inner_join(users::table)
        .select((Writer::as_select(), User::as_select()))
        .load(&mut conn)?;
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].0, writer);
    assert_eq!(joined[0].1.name(), "Ada");

    let sql = diesel::debug_query::<diesel::sqlite::Sqlite, _>(
        &writers::table.inner_join(users::table).select(writers::id),
    )
    .to_string();
    assert!(
        sql.contains("FROM (`connetto`.`writers` INNER JOIN `users`"),
        "unexpected query: {sql}"
    );
    Ok(())
}

#[test]
fn test_schema_qualified_table_name_includes_schema() {
    assert_eq!(<writers::table as TableExt>::TABLE_NAME, "connetto.writers");
    assert_eq!(<users::table as TableExt>::TABLE_NAME, "users");
    let column: DynColumn<i64> = writers::frontier.into();
    assert_eq!(column.to_string(), "connetto.writers.frontier");
}
