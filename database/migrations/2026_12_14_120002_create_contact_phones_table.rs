use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_phones", |table| {
            table.id();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            // The number as a `tel:` URI of RFC 3966, with its extension...
            table.string("number").length(64);
            // Without the extension, how two numbers are compared...
            table.string("e164").length(16);
            table.string("kind").length(16);
            table.small_integer("position");

            table.check(
                "contact_phones_kind_check",
                col("kind").is_in(["work", "mobile", "home", "fax", "other"]),
            );
            table.check("contact_phones_position_check", col("position").ge(0));

            table.unique(["contact_id", "position"]);
            table.unique(["contact_id", "number"]);
            table.index("e164");
        })
        .await
}
