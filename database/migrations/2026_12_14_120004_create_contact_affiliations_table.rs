use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_affiliations", |table| {
            table.id();
            table.foreign_id("person_id").references("contacts").cascade_on_delete();
            table.foreign_id("organization_id").references("contacts").cascade_on_delete();
            // What the person does there, such as "Purchasing".
            table.string("function").length(120).nullable();
            // The person's place among the organization's people; the first is the one to turn to. A deletion may
            // leave a gap, which only the order counts, not the number.
            table.integer("position");

            table.check("contact_affiliations_position_check", col("position").ge(0));
            table.check(
                "contact_affiliations_not_itself_check",
                col("person_id").ne(col("organization_id")),
            );

            table.unique(["person_id", "organization_id"]);
            table.index(["organization_id", "position"]);
        })
        .await
}
