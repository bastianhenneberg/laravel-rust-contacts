use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_urls", |table| {
            table.id();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            // An http or https URL in the form WHATWG's URL standard writes it, its host in ASCII (RFC 6350, section
            // 6.7.8), at most as long as browsers and servers take one.
            table.string("url").length(2048);
            // The contact's web addresses in the order they prefer them; the first is its website.
            table.small_integer("position");

            table.check("contact_urls_position_check", col("position").ge(0));

            table.unique(["contact_id", "position"]);
        })
        .await
}
