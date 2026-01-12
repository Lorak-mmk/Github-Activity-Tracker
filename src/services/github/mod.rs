mod graphql;
pub mod graphql_queries;
pub mod graphql_types;
mod rest;
pub mod search;
pub mod types;

pub use graphql::post_graphql;
pub use rest::Github;
