use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_addresses", |table| {
            table.id();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.string("kind").length(16);
            table.string("label").length(120).nullable();
            table.string("street").length(200);
            table.string("extended").length(200).nullable();
            table.string("postal_code").length(16).nullable();
            table.string("locality").length(120);
            table.string("region").length(120).nullable();
            table.char("country").length(2);
            // The contact's addresses in the order they prefer them; the first of a kind is the one used for it.
            table.small_integer("position");

            table.check(
                "contact_addresses_kind_check",
                col("kind").is_in(["main", "billing", "delivery", "other"]),
            );
            table.check("contact_addresses_position_check", col("position").ge(0));

            table.unique(["contact_id", "position"]);
        })
        .await
}
