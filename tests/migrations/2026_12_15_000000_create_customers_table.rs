use laravel::db::Transaction;

/// An application's own table that points at contacts and keeps them from being deleted under it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customers", |table| {
            table.id();
            table.foreign_id("contact_id").constrained().restrict_on_delete();
        })
        .await
}
