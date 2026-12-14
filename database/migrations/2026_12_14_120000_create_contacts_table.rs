use laravel::db::{Driver, Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contacts", |table| {
            table.id();
            // The contact's UID of vCard (RFC 6350, section 6.7.6), for the world outside: an export carries it, and
            // an import finds the contact by it.
            table.uuid("uid").unique();
            table.string("kind").length(16);
            table.string("given_name").length(120).nullable();
            table.string("family_name").length(120).nullable();
            table.string("name").length(200).nullable();
            table.string("display_name").length(254);
            // The name folded, family name first, which every list is sorted by: the same letters sort alike, whatever
            // their case and accents.
            table.string("sort_key").length(254);
            // Names, email addresses and phone numbers folded into words, which a search looks in: one column, so a
            // search is one condition per word on every database.
            table.text("search_text");
            table.text("note").nullable();
            table.big_integer("version").default(1);
            table.timestamps();

            table.check(
                "contacts_kind_check",
                (col("kind").eq("individual") & col("name").is_null())
                    | (col("kind").eq("org")
                        & col("name").is_not_null()
                        & col("given_name").is_null()
                        & col("family_name").is_null()),
            );

            table.index(["sort_key", "id"]);
            table.index(["kind", "sort_key", "id"]);
        })
        .await?;

    // A trigram index lets PostgreSQL find a word anywhere in the text. pg_trgm is a trusted extension, which the
    // owner of the database may create without being a superuser. MySQL, MariaDB and SQLite have no index for a
    // search inside words and read the table.
    if tx.driver() == Driver::Postgres {
        tx.query("CREATE EXTENSION IF NOT EXISTS pg_trgm").statement().await?;
        tx.query("CREATE INDEX contacts_search_text_trigram_index ON contacts USING gin (search_text gin_trgm_ops)")
            .statement()
            .await?;
    }

    Ok(())
}
