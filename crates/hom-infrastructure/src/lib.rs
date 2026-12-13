//! Infrastructure layer (Driven Adapters) for the Hall of Monuments tracker.
//!
//! Implements outbound ports defined in `hom-domain`:
//! - [`gw2_api::Gw2ApiAdapter`] (HTTP v2 client with `rustls`)
//! - [`mumble_link::MumbleLinkAdapter`] (official GW2 real-time shared memory)
//! - [`persistence::JsonUserPreferencesRepository`] (atomic JSON storage)
//! - [`persistence::EmbeddedCuratedCatalogRepository`] (embedded + overridable catalog)

pub mod gw2_api;
pub mod mumble_link;
pub mod persistence;

pub use gw2_api::Gw2ApiAdapter;
pub use mumble_link::MumbleLinkAdapter;
pub use persistence::{EmbeddedCuratedCatalogRepository, JsonUserPreferencesRepository};
