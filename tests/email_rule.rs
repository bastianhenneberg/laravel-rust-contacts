//! `EmailAddress` accepts what the framework's `email` rule accepts: the package never stores an address the rule
//! would refuse, and refuses only one with a character that can't be seen or turns the text around, which its own
//! tests cover.

use laravel::validation::Validate;
use laravel_rust_contacts::EmailAddress;

#[derive(Validate)]
struct Form {
    #[validate(email)]
    email: String,
}

async fn the_rule_accepts(email: &str) -> bool {
    Form {
        email: email.to_owned(),
    }
    .validate()
    .await
    .is_ok()
}

#[tokio::test]
async fn agrees_with_the_framework_rule() {
    let long_local = format!("{}@laravel.com", "a".repeat(64));
    let too_long_local = format!("{}@laravel.com", "a".repeat(65));
    let umlaut_local = format!("{}@laravel.com", "ü".repeat(32));
    let too_long_umlaut_local = format!("{}@laravel.com", "ü".repeat(33));
    let long_domain = format!("t@{}.com", vec!["a".repeat(61); 4].join("."));
    let too_long_domain = format!("ta@{}.com", vec!["a".repeat(61); 4].join("."));
    let addresses = [
        "taylor@laravel.com",
        "Taylor.Otwell+news@Laravel.COM",
        "info@bücher.de",
        "info@xn--bcher-kva.de",
        "info@straße.de",
        "Jürgen@müller.de",
        "\"taylor otwell\"@laravel.com",
        "taylor@localhost",
        "taylor@[127.0.0.1]",
        "user@ＥＸＡＭＰＬＥ.com",
        "o'brien@example.ie",
        "taylor",
        "taylor@",
        "@laravel.com",
        "taylor otwell@laravel.com",
        "taylor(at)@laravel.com",
        "taylor..otwell@laravel.com",
        ".taylor@laravel.com",
        "taylor.@laravel.com",
        "taylor@laravel.com.",
        "taylor@-laravel.com",
        "taylor@lara_vel.com",
        "taylor@laravel..com",
        "taylor@laravel com",
        "taylor@laravel.com\nBcc: x@y.z",
        "a@b@laravel.com",
        &long_local,
        &too_long_local,
        &umlaut_local,
        &too_long_umlaut_local,
        &long_domain,
        &too_long_domain,
    ];

    for address in addresses {
        assert_eq!(
            EmailAddress::parse(address).is_ok(),
            the_rule_accepts(address).await,
            "{address:?}"
        );
    }
}
