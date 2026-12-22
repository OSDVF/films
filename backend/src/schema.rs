//! Bootstrap database schema.
//!
//! The architecture is still under development, so there is no versioned
//! migration history: the database is assumed to be clean on startup and the
//! tables are created from the entities with SeaORM's [`Schema`] API.
//! [`HARDENING`] then adds the indexes and CHECK constraints that an entity
//! cannot express. Once the data model stabilizes this can be replaced by
//! real migrations.

use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, Schema};

use crate::entity::{records, users};

pub async fn ensure(db: &DatabaseConnection, max_rating: i32) -> Result<(), DbErr> {
    let schema = Schema::new(db.get_database_backend());

    for mut statement in [
        schema.create_table_from_entity(records::Entity),
        schema.create_table_from_entity(users::Entity),
    ] {
        statement.if_not_exists();
        db.execute(&statement).await?;
    }

    for statement in HARDENING {
        db.execute_unprepared(statement).await?;
    }

    // The rating ceiling comes from MAX_RATING, so the constraint is
    // recreated whenever it changes. NOT VALID keeps pre-existing rows
    // untouched while enforcing the limit for every new row. `max_rating` is
    // a validated integer, never user input.
    db.execute_unprepared("ALTER TABLE records DROP CONSTRAINT IF EXISTS records_rating_check")
        .await?;
    db.execute_unprepared(&format!(
        "ALTER TABLE records ADD CONSTRAINT records_rating_check \
         CHECK (rating >= 0 AND rating <= {max_rating}) NOT VALID"
    ))
    .await?;

    Ok(())
}

/// Constraints and indexes the entity definitions do not carry.
///
/// Defaults and uniqueness live on the entities (`default_expr`,
/// `default_value`, `unique`); SeaORM has no attribute for CHECK constraints
/// or for a descending composite index, so those stay here.
///
/// The `DO` blocks make constraint creation idempotent (Postgres has no
/// `ADD CONSTRAINT IF NOT EXISTS`); the constraints are `NOT VALID` so they
/// are enforced for every new row without failing on pre-existing data.
const HARDENING: &[&str] = &[
    r#"DO $$
       BEGIN
         ALTER TABLE records ADD CONSTRAINT records_name_length_check
           CHECK (char_length(name) BETWEEN 1 AND 200) NOT VALID;
       EXCEPTION WHEN duplicate_object THEN NULL;
       END $$"#,
    r#"DO $$
       BEGIN
         ALTER TABLE records ADD CONSTRAINT records_description_length_check
           CHECK (char_length(description) <= 10000) NOT VALID;
       EXCEPTION WHEN duplicate_object THEN NULL;
       END $$"#,
    // Optimistic concurrency counter (added after the first schema version,
    // hence the explicit column for already-existing tables).
    "ALTER TABLE records ADD COLUMN IF NOT EXISTS version BIGINT NOT NULL DEFAULT 1",
    r#"DO $$
       BEGIN
         ALTER TABLE records ADD CONSTRAINT records_version_check
           CHECK (version >= 1) NOT VALID;
       EXCEPTION WHEN duplicate_object THEN NULL;
       END $$"#,
    // Deterministic pagination: `date` alone is not unique.
    "CREATE INDEX IF NOT EXISTS idx_records_date_id ON records (date DESC, id DESC)",
    // Covering index for the statistics query (date range, rating only):
    // lets Postgres answer it from the index without heap fetches.
    "CREATE INDEX IF NOT EXISTS idx_records_date_rating ON records (date) INCLUDE (rating)",
];
