// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What's filling a drive (`space`, `treemap`) and what can go (`cleanup`).

pub mod cleanup;
pub mod space;
pub mod treemap;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
