# Diesel Builders

[![CI](https://github.com/connetto-rs/diesel-builders/workflows/Rust%20CI/badge.svg)](https://github.com/connetto-rs/diesel-builders/actions)
[![Security Audit](https://github.com/connetto-rs/diesel-builders/workflows/Security%20Audit/badge.svg)](https://github.com/connetto-rs/diesel-builders/actions)
[![Codecov](https://codecov.io/gh/connetto-rs/diesel-builders/branch/main/graph/badge.svg)](https://codecov.io/gh/connetto-rs/diesel-builders)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Crates.io](https://img.shields.io/crates/v/diesel-builders.svg)](https://crates.io/crates/diesel-builders)
[![Docs](https://docs.rs/diesel-builders/badge.svg)](https://docs.rs/diesel-builders)

A type-safe builder pattern library for [Diesel](https://diesel.rs) handling complex table relationships (inheritance chains, DAGs, triangular dependencies) with compile-time guarantees for insertion order and referential integrity. It provides fluent APIs for getting/setting column values and associated builders and models, executing foreign key queries, and [`serde`](https://github.com/serde-rs/serde) support.

Requires Rust `1.88`.

Tuple-size features select the maximum tuple arity. `size-32` is enabled by default, and disabling all size features limits tuples to eight elements.

Builders insert through the `sqlite` or `postgres` feature, whichever matches the connection's backend. On SQLite a builder reads the inserted row back by its primary key, so a view written through `INSTEAD OF` triggers returns the row as stored, [generated and defaulted columns included](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_view_insert.rs).

[Custom Diesel types](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_custom_type.rs) and [tables with multi-column primary keys](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_composite_primary_key.rs) are supported, as are custom SQL and Rust types [that implement the required Diesel traits](https://github.com/diesel-rs/diesel/blob/main/guide_drafts/custom_types.md).

[Composite-key inheritance](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_composite_inheritance.rs) propagates the complete ancestor key and joins every component. Set key components through the ancestor-column setters.

Columns the database computes, such as `GENERATED ALWAYS AS (...) STORED`, are marked [`#[table_model(generated)]`](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_generated_columns.rs). Builders have no setter for them, inserts and upserts never write them, and the returned model holds the computed values. A primary key column may be generated only as a constant, marked [`#[table_model(generated = <value>)]`](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_constant_generated_key.rs), so the builder knows the whole key before the insert. A descendant whose constant differs from its ancestor's fails with `GeneratedValueMismatch` before its row is written.

Columns the database fills from their SQL `DEFAULT` are marked [`#[table_model(database_default)]`](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_database_default_columns.rs). The builder holds no value for such a column until a setter, a `same_as` propagation or an ancestor default fills it, and the `INSERT` leaves the column out until then, so a role without `INSERT` privilege on it can still insert the row. The returned model holds the stored value.

The `TableModel` derive macro generates Diesel's [`table!`](https://docs.rs/diesel/latest/diesel/macro.table.html) macro, eliminating manual schema definitions. Query groups are declared explicitly with [`diesel::allow_tables_to_appear_in_same_query!`](https://docs.rs/diesel/latest/diesel/macro.allow_tables_to_appear_in_same_query.html) after the related `TableModel` definitions, covering every pair of tables that appears together in a Diesel query. A table living in a database schema is declared with [`#[table_model(schema = "connetto")]`](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_schema_qualified_table.rs), so its queries name the table `connetto.writers` and its `TABLE_NAME` is `connetto.writers`.

## Supported Patterns

### Simple Table (Base Case)

[A single table with no relationships](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_base_case.rs), built through type-safe column setters.

```rust
use diesel_builders::prelude::*;

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = animals)]
#[table_model(surrogate_key)]
pub struct Animal {
    id: i32,
    name: String,
    description: Option<String>,
}

let mut conn = SqliteConnection::establish(":memory:")?;
diesel::sql_query("CREATE TABLE animals (id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT);").execute(&mut conn)?;

let animal = animals::table::builder()
    .name("Buddy")
    .description("A friendly dog".to_owned())
    .insert(&mut conn)?;

// You can load the table with `find`:
let loaded_animal: Animal = Animal::find(animal.id(), &mut conn)?;
assert_eq!(loaded_animal.name(), "Buddy");
// Delete the record
loaded_animal.delete(&mut conn)?;
// Check existence
assert!(!Animal::exists(loaded_animal.id(), &mut conn)?);

Ok::<(), Box<dyn std::error::Error>>(())
```

### Table Inheritance

[A linear inheritance chain](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_inheritance_chain.rs). Here, `dog_notes` in `Dog` uses `#[same_as(animals::description)]` to propagate its value up to `Animal`.

```rust
use diesel_builders::prelude::*;

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = animals)]
#[table_model(surrogate_key)]
pub struct Animal {
    id: i32,
    name: String,
    #[table_model(default = "A really good boy")]
    description: Option<String>,
}

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = dogs)]
#[table_model(ancestors(animals))]
pub struct Dog {
    id: i32,
    breed: String,
    #[same_as(animals::description)]
    dog_notes: Option<String>,
}

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = puppies)]
#[table_model(ancestors(animals, dogs))]
// Descendants can override ancestor defaults
#[table_model(default(dogs::dog_notes, "A cute little puppy"))]
pub struct Puppy {
    id: i32,
    #[table_model(default = 6)]
    age_months: i32,
}

diesel::allow_tables_to_appear_in_same_query!(animals, dogs, puppies);

let mut conn = SqliteConnection::establish(":memory:")?;

diesel::sql_query("PRAGMA foreign_keys = ON").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE animals (id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT DEFAULT 'A really good boy');").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE dogs (id INTEGER PRIMARY KEY REFERENCES animals(id) ON DELETE CASCADE, breed TEXT NOT NULL, dog_notes TEXT);").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE puppies (id INTEGER PRIMARY KEY REFERENCES dogs(id) ON DELETE CASCADE, age_months INTEGER NOT NULL DEFAULT 6);").execute(&mut conn)?;

let puppy = puppies::table::builder()
    .name("Buddy")
    .breed("Labrador")
    .age_months(3)
    .insert(&mut conn)?;

// You can load the table with `find`:
let loaded_puppy: Puppy = Puppy::find(puppy.id(), &mut conn)?;

// Access ancestor records
let animal: Animal = puppy.ancestor(&mut conn)?;
assert_eq!(animal.name(), "Buddy");
assert_eq!(
    animal.description().as_deref(),
    Some("A cute little puppy"),
    "Description should be propagated from Puppy to Animal"
);
let dog: Dog = puppy.ancestor(&mut conn)?;
assert_eq!(dog.breed(), "Labrador");
assert_eq!(
    dog.dog_notes().as_deref(),
    Some("A cute little puppy"),
    "dog_notes should be propagated from Puppy to Dog"
);
assert_eq!(*puppy.age_months(), 3);

puppy.delete(&mut conn)?;
assert!(!Puppy::exists(puppy.id(), &mut conn)?);
assert!(!Dog::exists(puppy.id(), &mut conn)?);
assert!(!Animal::exists(puppy.id(), &mut conn)?);

Ok::<(), Box<dyn std::error::Error>>(())
```

### Directed Acyclic Graph (DAG)

[Multiple inheritance](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_dag.rs) where a child extends multiple parents. Pets extends Dogs and Cats, which both extend Animals.

```rust
use diesel_builders::prelude::*;
use diesel_builders::DynColumn;

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = animals)]
#[table_model(surrogate_key)]
pub struct Animal {
    id: i32,
    name: String,
    #[table_model(default = "No description")]
    description: String,
}

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = dogs)]
#[table_model(ancestors(animals))]
pub struct Dog {
    id: i32,
    breed: String,
}

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = cats)]
#[table_model(ancestors(animals))]
pub struct Cat {
    id: i32,
    #[table_model(default = "All cats are orange")]
    color: String,
}

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = pets)]
#[table_model(ancestors(animals, dogs, cats))]
pub struct Pet {
    id: i32,
    owner_name: String,
}

diesel::allow_tables_to_appear_in_same_query!(animals, dogs, cats, pets);

let mut conn = SqliteConnection::establish(":memory:")?;

diesel::sql_query("PRAGMA foreign_keys = ON").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE animals (id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT 'No description');").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE dogs (id INTEGER PRIMARY KEY REFERENCES animals(id) ON DELETE CASCADE, breed TEXT NOT NULL);").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE cats (id INTEGER PRIMARY KEY REFERENCES animals(id) ON DELETE CASCADE, color TEXT NOT NULL DEFAULT 'All cats are orange');").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE pets (id INTEGER PRIMARY KEY, owner_name TEXT NOT NULL, FOREIGN KEY (id) REFERENCES dogs(id) ON DELETE CASCADE, FOREIGN KEY (id) REFERENCES cats(id) ON DELETE CASCADE);").execute(&mut conn)?;

// --- Standard Usage ---
let pet_graph = pets::table::builder()
    .name("Bellerophon")
    .breed("Hybrid Orange-Labrador")
    .color("Orange")
    .owner_name("Alice Smith")
    // insert_nested returns a nested structure containing all created/referenced models
    .insert_nested(&mut conn)?;

// Directly access fields from any ancestor in the hierarchy
assert_eq!(pet_graph.name(), "Bellerophon");            // From Animal
assert_eq!(pet_graph.breed(), "Hybrid Orange-Labrador"); // From Dog
assert_eq!(pet_graph.color(), "Orange");                 // From Cat
assert_eq!(pet_graph.owner_name(), "Alice Smith");       // From Pet

// --- Dynamic Column Access ---
// You can set and get columns dynamically, which is valuable when column identities are known only at runtime.

let nested_models = pets::table::builder()
    .name("Buddy")
    .breed("Labrador")
    .owner_name("Alice")
    .try_set_dynamic_column(cats::color.into(), &"Black".to_string())?
    .insert_nested(&mut conn)?;

// Dynamic Getter on Nested Result works on the returned nested tuple structure
let color_val = nested_models.try_get_dynamic_column_ref(cats::color.into())?;
assert_eq!(color_val, Some(&"Black".to_string()));

let dyn_breed: DynColumn<String> = dogs::breed.into();
let breed_val = nested_models.try_get_dynamic_column_ref(dyn_breed)?;
assert_eq!(breed_val, Some(&"Labrador".to_string()));

// We can get the model for a specific table from the nested result
let cat_model: &Cat = nested_models.get_model_ref::<cats::table>();

assert_eq!(cat_model.color(), "Black");

Ok::<(), Box<dyn std::error::Error>>(())
```

### Mandatory Triangular Relation

[Child extends Parent and references Mandatory](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_mandatory_triangular_relation.rs), and Mandatory also references Parent. The `#[mandatory]` attribute ensures atomic creation. Insertion order: Parent → Mandatory → Child.

Horizontal same-as propagates values from referenced tables through foreign keys, where the inheritance example propagated them up the chain. Here, `remote_mandatory_field` mirrors `mandatory_table::mandatory_field` via `HorizontalKey`.

Use `#[same_as(table::column, key_field)]` to choose an explicit relation key, including [mandatory relations to distinct target tables](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_explicit_mandatory_keys.rs).

A same-as column `host` mirroring `table::column` forms the foreign key `(key_field, host) -> (table::id, table::column)`, which needs `unique_index!(table::id, table::column)`. When the key and several same-as columns share one wider foreign key, declare it with `#[table_model(foreign_key((key_field, host_a, host_b), (table::id, table::a, table::b)))]`, which then needs only `unique_index!(table::id, table::a, table::b)`, as in [this four-column slot key](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_wide_horizontal_same_as.rs).

```rust
use diesel_builders::prelude::*;

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = parent_table)]
#[table_model(surrogate_key)]
pub struct Parent {
    id: i32,
    parent_field: String,
}

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = mandatory_table)]
#[table_model(surrogate_key)]
#[table_model(foreign_key(parent_id, (parent_table::id)))]
pub struct Mandatory {
    id: i32,
    parent_id: i32,
    #[table_model(default = "Default mandatory")]
    mandatory_field: String,
}

unique_index!(mandatory_table::id, mandatory_table::mandatory_field);
unique_index!(mandatory_table::id, mandatory_table::parent_id);

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = child_table)]
#[table_model(ancestors(parent_table))]
pub struct Child {
    #[same_as(mandatory_table::parent_id)]
    id: i32,
    #[mandatory(mandatory_table)]
    mandatory_id: i32,
    child_field: String,
    #[same_as(mandatory_table::mandatory_field)]
    remote_mandatory_field: Option<String>,
}

diesel::allow_tables_to_appear_in_same_query!(parent_table, mandatory_table, child_table);

let mut conn = SqliteConnection::establish(":memory:")?;

diesel::sql_query("CREATE TABLE parent_table (id INTEGER PRIMARY KEY NOT NULL, parent_field TEXT NOT NULL);").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE mandatory_table (id INTEGER PRIMARY KEY NOT NULL, parent_id INTEGER NOT NULL REFERENCES parent_table(id), mandatory_field TEXT NOT NULL DEFAULT 'Default mandatory', UNIQUE(id, mandatory_field), UNIQUE(id, parent_id));").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE child_table (id INTEGER PRIMARY KEY NOT NULL REFERENCES parent_table(id), mandatory_id INTEGER NOT NULL REFERENCES mandatory_table(id), child_field TEXT NOT NULL, remote_mandatory_field TEXT, FOREIGN KEY (mandatory_id, id) REFERENCES mandatory_table(id, parent_id), FOREIGN KEY (mandatory_id, remote_mandatory_field) REFERENCES mandatory_table(id, mandatory_field));").execute(&mut conn)?;

// Create Child with associated Mandatory (which automatically creates Parent)
let child = child_table::table::builder()
    .parent_field("Parent value")
    .child_field("Child value")
    .mandatory(mandatory_table::table::builder().mandatory_field("Mandatory value"))
    .insert(&mut conn)?;

// Access the associated Mandatory record
let mandatory: Mandatory = child.mandatory(&mut conn)?;
assert_eq!(mandatory.mandatory_field, "Mandatory value");
let mandatory_parent: Parent = mandatory.parent(&mut conn)?;
// Access the associated Parent record
let parent: Parent = child.ancestor(&mut conn)?;
assert_eq!(parent.parent_field(), "Parent value");
assert_eq!(parent, mandatory_parent);

Ok::<(), Box<dyn std::error::Error>>(())
```

### Discretionary Triangular Relation

[Similar to mandatory](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_discretionary_triangular_relation.rs), but Child can reference *any* Discretionary record. Use `try_discretionary()` (new record) or `try_discretionary_model()` (existing).

Here, horizontal same-as makes `remote_discretionary_field` mirror `discretionary_table::discretionary_field`.

```rust
use diesel_builders::prelude::*;

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = parent_table)]
#[table_model(surrogate_key)]
pub struct Parent {
    id: i32,
    parent_field: String,
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = discretionary_table)]
#[table_model(surrogate_key)]
#[table_model(foreign_key(parent_id, (parent_table::id)))]
pub struct Discretionary {
    id: i32,
    parent_id: i32,
    discretionary_field: String,
}

unique_index!(discretionary_table::id, discretionary_table::discretionary_field);
unique_index!(discretionary_table::id, discretionary_table::parent_id);

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = child_with_discretionary_table)]
#[table_model(ancestors(parent_table))]
pub struct Child {
    #[same_as(discretionary_table::parent_id)]
    id: i32,
    #[discretionary(discretionary_table)]
    discretionary_id: i32,
    child_field: String,
    #[same_as(discretionary_table::discretionary_field)]
    remote_discretionary_field: Option<String>,
}

diesel::allow_tables_to_appear_in_same_query!(parent_table, discretionary_table, child_with_discretionary_table);

let mut conn = SqliteConnection::establish(":memory:")?;

diesel::sql_query("CREATE TABLE parent_table (id INTEGER PRIMARY KEY NOT NULL, parent_field TEXT NOT NULL);").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE discretionary_table (id INTEGER PRIMARY KEY NOT NULL, parent_id INTEGER NOT NULL REFERENCES parent_table(id), discretionary_field TEXT, UNIQUE(id, discretionary_field));").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE child_with_discretionary_table (id INTEGER PRIMARY KEY NOT NULL REFERENCES parent_table(id), discretionary_id INTEGER NOT NULL REFERENCES discretionary_table(id), child_field TEXT NOT NULL, remote_discretionary_field TEXT, FOREIGN KEY (discretionary_id, remote_discretionary_field) REFERENCES discretionary_table(id, discretionary_field));").execute(&mut conn)?;

// Example 1: Using a builder to create a new Discretionary record
let child = child_with_discretionary_table::table::builder()
    .parent_field("Parent value")
    .child_field("Child value")
    .discretionary(discretionary_table::table::builder().discretionary_field("New discretionary"))
    .insert(&mut conn)?;

let discretionary = child.discretionary(&mut conn)?;
let parent: Parent = child.ancestor(&mut conn)?;
let discretionary_parent: Parent = discretionary.parent(&mut conn)?;
assert_eq!(parent, discretionary_parent);

// Example 2: Using an existing Discretionary model
let child2 = child_with_discretionary_table::table::builder()
    .parent_field("Different parent")
    .child_field("Child 2 value")
    .discretionary_model(&discretionary)
    .insert(&mut conn)?;

let discretionary2: Discretionary = child2.discretionary(&mut conn)?;
assert_eq!(discretionary2, discretionary);

Ok::<(), Box<dyn std::error::Error>>(())
```

### Iterating Foreign Keys

[Iterating over foreign keys](https://github.com/connetto-rs/diesel-builders/blob/main/diesel-builders/tests/test_iter_foreign_key.rs) grouping by referred index.

```rust
use diesel_builders::prelude::*;
use diesel_builders::DynColumn;
use diesel::{prelude::*, Column};
use diesel::sqlite::SqliteConnection;

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = nodes)]
#[table_model(surrogate_key)]
pub struct Node {
    id: i32,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, Identifiable, TableModel)]
#[diesel(table_name = edges)]
#[table_model(foreign_key(source_id, (nodes::id)))]
#[table_model(foreign_key(target_id, (nodes::id)))]
pub struct Edge {
    id: i32,
    source_id: i32,
    target_id: i32,
}

diesel::allow_tables_to_appear_in_same_query!(nodes, edges);

let mut conn = SqliteConnection::establish(":memory:")?;

diesel::sql_query("CREATE TABLE nodes (id INTEGER PRIMARY KEY, name TEXT NOT NULL);").execute(&mut conn)?;
diesel::sql_query("CREATE TABLE edges (id INTEGER PRIMARY KEY, source_id INTEGER NOT NULL REFERENCES nodes(id), target_id INTEGER NOT NULL REFERENCES nodes(id));").execute(&mut conn)?;

let node1 = nodes::table::builder().name("Node 1").insert(&mut conn)?;
let node2 = nodes::table::builder().name("Node 2").insert(&mut conn)?;
let node3 = nodes::table::builder().name("Node 3").insert(&mut conn)?;

let edge = edges::table::builder()
    .id(1)
    .source_id(*node1.id())
    .target_id(*node2.id())
    .insert(&mut conn)?;

// Iterate over foreign key values pointing to nodes::id
// The result is a list of references to the foreign key values (nested tuples)
let refs: Vec<_> = edge.iter_match_full::<(nodes::id,)>().collect();

assert_eq!(refs.len(), 2);
assert!(refs.contains(&(&node1.id(),)));
assert!(refs.contains(&(&node2.id(),)));

// Iterate over foreign key columns.
// The result is a list of boxed host table columns with value types from the referenced index
let keys: Vec<_> = 
    Edge::iter_foreign_key_columns::<(nodes::id,)>().collect();

assert_eq!(keys.len(), 2);
assert_eq!(keys[0].0.column_name(), <edges::source_id as Column>::NAME);
assert_eq!(keys[1].0.column_name(), <edges::target_id as Column>::NAME);

// We can dynamically set the values of the columns using `TrySetDynamicColumn::try_set_dynamic_column`
let mut edge_builder = edges::table::builder().id(2);
for ((column,), (value_ref,)) in keys.iter().zip(refs.iter()) {
    edge_builder.try_set_dynamic_column_ref(*column, *value_ref)?;
}
let edge2 = edge_builder.insert(&mut conn)?;

assert_eq!(edge2.source_id(), edge.source_id());
assert_eq!(edge2.target_id(), edge.target_id());

Ok::<(), Box<dyn std::error::Error>>(())
```

### Validation with Check Constraints

[`ValidateColumn::validate_column`] checks a single value, including values supplied by defaults. [`ValidateRecord::validate_record`] checks relationships between final record values before insertion.

Use [`BuildableTable::try_builder`] for fallible defaults or [`BuildableTable::empty_builder`] to supply explicit values without evaluating defaults.

Deserialization validates stored values before exposing builders. [`TableBuilderBundle::try_from_values`] returns rejected raw values with their typed intrinsic error, while deserialization reports validation failures through the decoder's error type.

Fallible setters and [`TrySetDiscretionaryModel::try_set_discretionary_model`] prepare the complete propagation group before changing fields or associated builders. [`TrySetValues::try_set_values`] and [`TryMaySetValues::try_may_set_values`] return rejected batch inputs without partially applying the batch.

```rust
use diesel_builders::prelude::*;

#[derive(Queryable, Clone, Selectable, Identifiable, TableModel)]
#[diesel(table_name = users)]
#[table_model(error = UserError, surrogate_key)]
pub struct User {
    id: i32,
    #[infallible]
    username: String,
    #[table_model(default = 18)]
    age: i32,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum UserError {
    #[error("Age must be at least 18")]
    AgeTooYoung,
}

impl ValidateColumn<users::age> for <users::table as TableExt>::NewValues {
    type Error = UserError;
    
    fn validate_column(value: &i32) -> Result<(), Self::Error> {
        if *value < 18 { return Err(UserError::AgeTooYoung); }
        Ok(())
    }
}

let mut conn = SqliteConnection::establish(":memory:")?;

diesel::sql_query("CREATE TABLE users (id INTEGER PRIMARY KEY, username TEXT NOT NULL, age INTEGER NOT NULL DEFAULT 18 CHECK (age >= 18));").execute(&mut conn)?;

// Valid insertion using default age
let user = users::table::try_builder()?
    .username("alice")
    .insert(&mut conn)?;

assert_eq!(user.username(), "alice");
assert_eq!(*user.age(), 18);

// Valid insertion with explicit age
let user2 = users::table::try_builder()?
    .username("bob")
    .try_age(25)?
    .insert(&mut conn)?;

assert_eq!(*user2.age(), 25);

// Runtime validation errors
let result = users::table::try_builder()?.try_age(7);
assert_eq!(result.err(), Some(UserError::AgeTooYoung));

Ok::<(), Box<dyn std::error::Error>>(())
```

## License

MIT
