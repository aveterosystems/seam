// SPDX-License-Identifier: AGPL-3.0-only
//! Each feature's rules, one module per feature, named as its `protocol/seam/v1/<feature>.proto`.
//! A feature uses only the shared core, never another feature.

pub mod clipboard;
pub mod files;
pub mod messages;
