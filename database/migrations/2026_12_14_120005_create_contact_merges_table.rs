use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_merges", |table| {
            // The key of a contact merged into another, which no longer exists: an application may still hold it.
            table.big_integer("from_id").primary();
            table.uuid("from_uid").unique();
            // Always the contact that exists now: merging that one again moves the older rows along.
            table.foreign_id("into_id").references("contacts").cascade_on_delete();
            table.timestamp("merged_at");

            // Each deletion of a contact and each merge looks for the rows that lead to it.
            table.index("into_id");
        })
        .await
}
