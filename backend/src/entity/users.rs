//! `users` table entity.
//!
//! Users are only created by the startup seeding (see `auth::seed_admin`);
//! there is no user management API. `password_hash` holds an Argon2id PHC
//! string, never the password itself.

use sea_orm::entity::prelude::*;

/// An API user.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "users")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(unique)]
    pub login: String,
    pub password_hash: String,
    #[sea_orm(default_expr = "Expr::current_timestamp()")]
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
