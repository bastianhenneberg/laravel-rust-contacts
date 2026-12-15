use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_email_blocks", |table| {
            table.id();
            // The SHA-256 of the address in lowercase with its domain in ASCII, in hex: the list answers whether an
            // address is blocked without holding the address itself.
            table.string("address_hash").length(64);
            table.string("reason").length(16);
            table.timestamp("blocked_at");
            table.timestamps();

            table.check(
                "contact_email_blocks_reason_check",
                col("reason").is_in(["bounce", "complaint", "sending_failure", "other"]),
            );

            table.unique(["address_hash"]);
        })
        .await
}
