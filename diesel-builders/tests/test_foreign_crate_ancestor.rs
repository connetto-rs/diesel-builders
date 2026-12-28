//! A descendant of a table in another crate keeps its other foreign keys.

use diesel_builders::{GetColumn, IterForeignKeyExt, prelude::*};
use foreign_ancestor::{
    GetResourceName, Resource, SetResourceId, SetResourceName, SetResourceNamespaceId, resources,
};

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = states)]
/// A table referenced next to the ancestor.
pub struct State {
    /// Identifier of the state.
    id: i32,
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = templates, primary_key(namespace_id, id))]
#[table_model(ancestors(resources))]
#[table_model(foreign_key(state_id, (states::id)))]
#[table_model(foreign_key((namespace_id, source_id), (resources::namespace_id, resources::id)))]
/// A descendant keyed like its ancestor, also referencing another resource.
pub struct Template {
    /// Namespace of the extended resource.
    namespace_id: i32,
    /// Identifier of the extended resource.
    id: i32,
    /// State of the template.
    state_id: i32,
    /// Resource the template derives from.
    source_id: i32,
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = devices, primary_key(resource_namespace_id, resource_id))]
#[table_model(ancestors(foreign_ancestor::resources))]
#[table_model(foreign_key(state_id, (states::id)))]
/// A descendant keyed by columns named apart from its ancestor's.
pub struct Device {
    /// Namespace of the extended resource.
    resource_namespace_id: i32,
    /// Identifier of the extended resource.
    resource_id: i32,
    /// State of the device.
    state_id: i32,
    /// Device note.
    note: String,
}

impl GetColumn<resources::namespace_id> for Device {
    fn get_column_ref(&self) -> &i32 {
        &self.resource_namespace_id
    }
}

impl GetColumn<resources::id> for Device {
    fn get_column_ref(&self) -> &i32 {
        &self.resource_id
    }
}

diesel::allow_tables_to_appear_in_same_query!(templates, devices, resources, states);

#[test]
fn test_foreign_ancestor_key_shares_explicit_foreign_key_group() {
    assert_eq!(
        Template::iter_foreign_key_columns::<(resources::namespace_id, resources::id)>()
            .collect::<Vec<_>>(),
        vec![
            (templates::namespace_id.into(), (templates::id.into(),)),
            (templates::namespace_id.into(), (templates::source_id.into(),)),
        ]
    );
    assert_eq!(
        Template::iter_foreign_key_columns::<(states::id,)>().collect::<Vec<_>>(),
        vec![(templates::state_id.into(),)]
    );
}

#[test]
fn test_renamed_foreign_ancestor_key() -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = SqliteConnection::establish(":memory:")?;
    for statement in [
        "PRAGMA foreign_keys=ON",
        "CREATE TABLE resources(namespace_id INTEGER NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY(namespace_id, id))",
        "CREATE TABLE states(id INTEGER PRIMARY KEY NOT NULL)",
        "CREATE TABLE devices(resource_namespace_id INTEGER NOT NULL, resource_id INTEGER NOT NULL, state_id INTEGER NOT NULL REFERENCES states(id), note TEXT NOT NULL, PRIMARY KEY(resource_namespace_id, resource_id), FOREIGN KEY(resource_namespace_id, resource_id) REFERENCES resources(namespace_id, id))",
    ] {
        diesel::sql_query(statement).execute(&mut conn)?;
    }
    diesel::insert_into(states::table).values(states::id.eq(3)).execute(&mut conn)?;
    resources::table::builder().namespace_id(7).id(12).name("Unrelated").insert(&mut conn)?;

    let device =
        SetResourceId::id(SetResourceNamespaceId::namespace_id(devices::table::builder(), 7), 11)
            .name("Scale")
            .state_id(3)
            .note("Bench")
            .insert(&mut conn)?;
    let resource: Resource = device.ancestor(&mut conn)?;
    assert_eq!((resource.id(), resource.name().as_str()), ((&7, &11), "Scale"));
    assert!(
        device
            .iter_match_full::<(resources::namespace_id, resources::id)>()
            .eq(std::iter::once((&7, (&11,))))
    );
    assert_eq!(
        Device::iter_foreign_key_columns::<(resources::namespace_id, resources::id)>()
            .collect::<Vec<_>>(),
        vec![(devices::resource_namespace_id.into(), (devices::resource_id.into(),))]
    );
    assert_eq!(
        Device::iter_foreign_key_columns::<(states::id,)>().collect::<Vec<_>>(),
        vec![(devices::state_id.into(),)]
    );
    Ok(())
}
