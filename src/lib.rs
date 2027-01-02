//! Offline Rust core and source-reviewed static reader preview. No live source fetching or legal-status claims.
pub mod audience;
pub mod corpus;
pub mod document_view;
pub mod history;
pub mod legal_relations;
pub mod model;
pub mod persistence;
pub mod reader_view;
pub mod real_reader;
pub mod reviewed_summary;
pub mod search;
pub mod search_view;
pub mod snapshot;
pub mod snapshot_model;
pub mod summary;
pub mod summary_worker;
pub mod validity;
pub mod vbpl;

pub mod source_queue;

pub mod additive_relations;

pub mod source_bundle;

pub mod bundle_relations;

pub mod source_status_events;

pub mod hue_source_relations;

pub mod source_bundle_queue;

pub mod source_discovery;

pub mod combined_classification;

pub mod acquired_source;

pub mod moj_search_candidate;

pub mod gazette_cross_reference;
pub mod gazette_rss_candidate;
pub mod gazette_rss_discovery;
pub mod ocr_evidence;
