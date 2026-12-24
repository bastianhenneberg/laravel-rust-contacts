//! The address book as an application uses it: adding, changing and deleting contacts, and finding them again.

mod affiliating;
mod blocking;
mod commands;
mod common;
#[cfg(feature = "mcp")]
mod concurrency;
mod details;
mod exporting;
#[cfg(feature = "mcp")]
mod languages;
#[cfg(feature = "mcp")]
mod mcp;
mod merging;
#[cfg(feature = "ui")]
mod pages;
mod queries;
mod reading;
mod regressions;
mod routes;
mod schema;
mod searching;
mod without_view;
mod writing;
