use laravel::db::{self, AssertSqlSafe, Transaction};

/// The days a month doesn't have, as `MM-DD`. The 29th of February of a year that isn't a leap year is left to the
/// type: without the year it is a birthday.
const DAYS_NO_MONTH_HAS: [&str; 6] = ["02-30", "02-31", "04-31", "06-31", "09-31", "11-31"];

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("contacts", |table| {
            // A person's birthday as vCard's BDAY holds it (RFC 6350, section 6.2.5), in the extended form of ISO 8601:
            // `1985-04-12`, or `--04-12` when the year isn't known.
            table.string("birthday").length(10).nullable();
            // A person's job title, vCard's TITLE (RFC 6350, section 6.6.1); the function at an organization is the
            // place's.
            table.string("job_title").length(120).nullable();

            table.check("contacts_birthday_check", db::raw!(AssertSqlSafe(birthday_check())));
            table.check(
                "contacts_personal_details_check",
                db::raw!("kind = 'individual' or (birthday is null and job_title is null)"),
            );
        })
        .await
}

/// The birthday is one of its two forms, of ASCII digits, in a month that is one, on a day the month has.
///
/// The length in bytes keeps the digits to ASCII: MySQL's and MariaDB's default collations compare a full width `１`
/// equal to `1`.
fn birthday_check() -> String {
    let quoted = |items: &mut dyn Iterator<Item = String>| items.map(|item| format!("'{item}'")).collect::<Vec<_>>().join(", ");
    let digits = quoted(&mut (0..=9).map(|digit| digit.to_string()));
    let months = quoted(&mut (1..=12).map(|month| format!("{month:02}")));
    let days = quoted(&mut (1..=31).map(|day| format!("{day:02}")));
    let wrong_days = quoted(&mut DAYS_NO_MONTH_HAS.iter().map(ToString::to_string));
    // Months and days are compared as text, character for character, so the check needs neither a cast nor a date
    // function, which the four databases write differently.
    let month_and_day = |at: usize| {
        format!(
            "substr(birthday, {at}, 2) in ({months}) and substr(birthday, {}, 2) in ({days}) \
             and substr(birthday, {at}, 5) not in ({wrong_days})",
            at + 3
        )
    };
    let year = (1..=4)
        .map(|at| format!("substr(birthday, {at}, 1) in ({digits})"))
        .collect::<Vec<_>>()
        .join(" and ");
    format!(
        "birthday is null or (\
            (octet_length(birthday) = 7 and birthday like '--__-__' and {without_year}) \
            or (octet_length(birthday) = 10 and birthday like '____-__-__' and {year} \
                and substr(birthday, 1, 4) <> '0000' and {with_year})\
        )",
        without_year = month_and_day(3),
        with_year = month_and_day(6),
    )
}
