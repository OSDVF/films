//! `records` table entity.

use sea_orm::entity::prelude::*;

/// A single film watch record.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "records")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub name: String,
    pub date: DateTimeUtc,
    pub rating: i32,
    #[sea_orm(default_value = "")]
    pub description: String,
    /// Optimistic-concurrency counter, incremented on every update.
    #[sea_orm(default_value = 1)]
    pub version: i64,
    #[sea_orm(default_expr = "Expr::current_timestamp()")]
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
