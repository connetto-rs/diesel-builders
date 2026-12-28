//! An ancestor table that the `diesel-builders` tests extend from another
//! crate.

use diesel_builders::prelude::*;

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = resources, primary_key(namespace_id, id))]
/// A composite-key ancestor.
pub struct Resource {
    /// Namespace of the resource.
    namespace_id: i32,
    /// Identifier of the resource within its namespace.
    id: i32,
    /// Resource label.
    name: String,
}
