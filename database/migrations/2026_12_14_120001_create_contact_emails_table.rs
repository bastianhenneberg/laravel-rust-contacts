use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_emails", |table| {
            table.id();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.string("address").length(254);
            // How two addresses are compared: nearly every server treats `Taylor@` and `taylor@` as one mailbox, so a
            // contact lists them once and a duplicate is found in any case.
            table.string("address_lower").length(254);
            table.string("kind").length(16);
            // The contact's addresses in the order they prefer them; the first is the one to write to, so no flag can
            // name two first ones.
            table.small_integer("position");

            table.check(
                "contact_emails_kind_check",
                col("kind").is_in(["work", "home", "other"]),
            );
            table.check("contact_emails_position_check", col("position").ge(0));

            table.unique(["contact_id", "position"]);
            table.unique(["contact_id", "address_lower"]);
            // Who writes from this address, and which other contact has it already, are found by it.
            table.index("address_lower");
        })
        .await
}
